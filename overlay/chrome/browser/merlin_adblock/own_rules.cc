#include "chrome/browser/merlin_adblock/own_rules.h"

#include <algorithm>
#include <utility>

#include "base/command_line.h"
#include "base/files/file_util.h"
#include "base/files/important_file_writer.h"
#include "base/functional/bind.h"
#include "base/functional/callback_helpers.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_util.h"
#include "base/task/thread_pool.h"
#include "base/time/time.h"
#include "chrome/browser/merlin_adblock/cache.h"
#include "chrome/browser/merlin_adblock/service.h"
#include "chrome/browser/profiles/profile.h"
#include "components/merlin_adblock/ffi/src/lib.rs.h"
#include "components/pref_registry/pref_registry_syncable.h"
#include "components/prefs/pref_service.h"
#include "components/prefs/scoped_user_pref_update.h"
#include "content/public/browser/storage_partition.h"
#include "net/base/load_flags.h"
#include "net/base/net_errors.h"
#include "net/base/url_util.h"
#include "net/http/http_response_headers.h"
#include "net/traffic_annotation/network_traffic_annotation.h"
#include "net/url_request/redirect_info.h"
#include "services/network/public/cpp/resource_request.h"
#include "services/network/public/cpp/simple_url_loader.h"
#include "services/network/public/mojom/url_response_head.mojom.h"

namespace merlin_adblock {
namespace {

constexpr size_t kMaxRules = 5000;
constexpr size_t kMaxRuleBytes = 4096;
constexpr size_t kMaxLists = 20;
constexpr size_t kMaxListBytes =
    network::SimpleURLLoader::kMaxBoundedStringDownloadSize;
constexpr size_t kMaxHiddenPerSite = 200;
constexpr size_t kMaxSelectorBytes = 2048;
constexpr size_t kMaxLabelBytes = 200;
constexpr base::TimeDelta kFirstCheck = base::Minutes(2);
constexpr base::TimeDelta kFresh = base::Hours(24);

constexpr auto kTraffic =
    net::DefineNetworkTrafficAnnotation("merlin_adblock_own_lists", R"(
  semantics {
    sender: "Merlin native ad blocker"
    description: "Downloads a filter list the person added by its address."
    trigger: "Adding the list, once a day while lists update themselves, or a manual refresh."
    data: "HTTPS GET to the address the person typed. No visited page URLs, referrers, account identifiers or cookies."
    destination: OTHER
    destination_other: "The address the person typed"
  }
  policy {
    cookies_allowed: NO
    setting: "Merlin Settings > Blocking > Filter lists. A list is only downloaded after the person adds it, and never after they remove it. Private windows do not fetch lists."
    policy_exception_justification: "Standalone Merlin browser feature; local profile preferences control it."
  })");

base::FilePath Folder(const Profile* profile) {
  return profile->GetPath().AppendASCII("MerlinAdblock");
}
base::FilePath ListFile(const base::FilePath& folder, std::string_view address) {
  return folder.AppendASCII("own-" + TextDigest(address) + ".txt");
}

// End-to-end tests serve lists from this Mac.
bool AllowsAddress(const GURL& url) {
  if (!url.is_valid() || url.has_username() || url.has_password()) {
    return false;
  }
  if (url.SchemeIs("https")) {
    return true;
  }
  const base::CommandLine& line = *base::CommandLine::ForCurrentProcess();
  return url.SchemeIs("http") && net::IsLocalhost(url) &&
         line.HasSwitch("merlin-test-shell-api") &&
         line.HasSwitch("user-data-dir");
}

// The list's own name, from its first lines.
std::string ListTitle(std::string_view text) {
  text = text.substr(0, 8192);
  while (!text.empty()) {
    const auto end = text.find('\n');
    auto line = base::TrimWhitespaceASCII(text.substr(0, end), base::TRIM_ALL);
    text = end == std::string_view::npos ? std::string_view()
                                         : text.substr(end + 1);
    if (!line.starts_with('!')) {
      continue;
    }
    line = base::TrimWhitespaceASCII(line.substr(1), base::TRIM_ALL);
    if (base::StartsWith(line, "Title:", base::CompareCase::INSENSITIVE_ASCII)) {
      std::string title;
      base::TruncateUTF8ToByteSize(
          std::string(base::TrimWhitespaceASCII(line.substr(6), base::TRIM_ALL)),
          kMaxLabelBytes, &title);
      return title;
    }
  }
  return {};
}

// Off the UI thread: checks what was downloaded and keeps it on disk.
std::optional<base::DictValue> Keep(base::FilePath file,
                                    GURL url,
                                    std::string body) {
  const std::string start = base::ToLowerASCII(body.substr(0, 512));
  if (!base::IsStringUTF8(body) || start.find("<!doctype") != std::string::npos ||
      start.find("<html") != std::string::npos) {
    return std::nullopt;
  }
  // Without the replacements' names: only the count is needed here.
  const size_t rules =
      SourceRuleCount(std::string(ffi::usable_rules(rust::Str(body), "[]")));
  if (rules == 0 || !base::CreateDirectory(file.DirName()) ||
      !base::ImportantFileWriter::WriteFileAtomically(file, body)) {
    return std::nullopt;
  }
  std::string title = ListTitle(body);
  return base::DictValue()
      .Set("url", url.spec())
      .Set("title", title.empty() ? url.host() : title)
      .Set("rules", static_cast<int>(rules))
      .Set("updated", base::Time::Now().InSecondsFSinceUnixEpoch());
}

base::DictValue* FindList(base::ListValue& lists, std::string_view address) {
  for (auto& item : lists) {
    auto* entry = item.GetIfDict();
    const std::string* url = entry ? entry->FindString("url") : nullptr;
    if (url && *url == address) {
      return entry;
    }
  }
  return nullptr;
}

}  // namespace

void RegisterOwnRulePrefs(user_prefs::PrefRegistrySyncable* registry) {
  registry->RegisterListPref(kRulesPref);
  registry->RegisterListPref(kOwnListsPref);
  registry->RegisterDictionaryPref(kHiddenPref);
}

std::string RuleProblem(std::string_view rule) {
  if (!base::IsStringUTF8(rule)) {
    return "not text";
  }
  return std::string(ffi::rule_problem(rust::Str(rule.data(), rule.size())));
}

bool SetRules(PrefService* prefs, const base::ListValue& rules) {
  if (rules.size() > kMaxRules) {
    return false;
  }
  base::ListValue kept;
  for (const auto& item : rules) {
    if (!item.is_string() || item.GetString().size() > kMaxRuleBytes ||
        item.GetString().find_first_of("\r\n") != std::string::npos) {
      return false;
    }
    std::string rule(
        base::TrimWhitespaceASCII(item.GetString(), base::TRIM_ALL));
    if (!rule.empty()) {
      kept.Append(std::move(rule));
    }
  }
  prefs->SetList(kRulesPref, std::move(kept));
  return true;
}

std::string HiddenSite(const GURL& page) {
  if (!page.SchemeIsHTTPOrHTTPS()) {
    return {};
  }
  std::string_view host = page.host();
  if (host.starts_with("www.") && host.size() > 4) {
    host.remove_prefix(4);
  }
  return std::string(host);
}

std::vector<HiddenBlock> HiddenOn(const PrefService* prefs,
                                  std::string_view site) {
  std::vector<HiddenBlock> blocks;
  const auto* list =
      site.empty() ? nullptr : prefs->GetDict(kHiddenPref).FindList(site);
  if (!list) {
    return blocks;
  }
  for (const auto& item : *list) {
    const auto* entry = item.GetIfDict();
    const std::string* selector =
        entry ? entry->FindString("selector") : nullptr;
    const std::string* label = entry ? entry->FindString("label") : nullptr;
    if (selector && !selector->empty()) {
      blocks.push_back({*selector, label ? *label : std::string()});
    }
  }
  return blocks;
}

std::vector<std::string> HiddenSelectors(const PrefService* prefs,
                                         const GURL& page) {
  std::vector<std::string> selectors;
  for (auto& block : HiddenOn(prefs, HiddenSite(page))) {
    selectors.push_back(std::move(block.selector));
  }
  return selectors;
}

bool AddHidden(PrefService* prefs, std::string_view site, HiddenBlock block) {
  // Braces would end the rule the page gets and start another.
  if (site.empty() || block.selector.empty() ||
      block.selector.size() > kMaxSelectorBytes ||
      block.selector.find_first_of("{}") != std::string::npos ||
      !base::IsStringUTF8(block.selector) || !base::IsStringUTF8(block.label)) {
    return false;
  }
  std::string label;
  base::TruncateUTF8ToByteSize(block.label, kMaxLabelBytes, &label);
  ScopedDictPrefUpdate update(prefs, kHiddenPref);
  base::ListValue* list = update->EnsureList(site);
  if (list->size() >= kMaxHiddenPerSite) {
    return false;
  }
  list->EraseIf([&](const base::Value& item) {
    const auto* entry = item.GetIfDict();
    const std::string* selector =
        entry ? entry->FindString("selector") : nullptr;
    return selector && *selector == block.selector;
  });
  list->Append(base::DictValue()
                   .Set("selector", block.selector)
                   .Set("label", std::move(label)));
  return true;
}

bool SetHidden(PrefService* prefs,
               std::string_view site,
               std::vector<HiddenBlock> blocks) {
  {
    ScopedDictPrefUpdate update(prefs, kHiddenPref);
    update->Remove(site);
  }
  return std::ranges::all_of(blocks, [&](HiddenBlock& block) {
    return AddHidden(prefs, site, std::move(block));
  });
}

bool RemoveHidden(PrefService* prefs,
                  std::string_view site,
                  std::string_view selector) {
  ScopedDictPrefUpdate update(prefs, kHiddenPref);
  base::ListValue* list = update->FindList(site);
  if (!list) {
    return false;
  }
  const size_t removed = list->EraseIf([&](const base::Value& item) {
    const auto* entry = item.GetIfDict();
    const std::string* found = entry ? entry->FindString("selector") : nullptr;
    return found && *found == selector;
  });
  if (list->empty()) {
    update->Remove(site);
  }
  return removed > 0;
}

OwnRules OwnRules::Read(const PrefService* prefs, const base::FilePath& folder) {
  OwnRules own;
  for (const auto& rule : prefs->GetList(kRulesPref)) {
    if (rule.is_string()) {
      own.rules += rule.GetString();
      own.rules += '\n';
    }
  }
  for (const auto& item : prefs->GetList(kOwnListsPref)) {
    const auto* entry = item.GetIfDict();
    if (const std::string* url = entry ? entry->FindString("url") : nullptr) {
      own.files.push_back(ListFile(folder, *url));
    }
  }
  return own;
}

void OwnRules::AddTo(Bundle* bundle) const {
  bundle->own_key.clear();
  bundle->own_engine.clear();
  std::string text = rules;
  for (const auto& file : files) {
    std::string list;
    if (base::ReadFileToStringWithMaxSize(file, &list, kMaxListBytes) &&
        base::IsStringUTF8(list)) {
      text += list;
      text += '\n';
    }
  }
  if (!base::IsStringUTF8(text)) {
    return;
  }
  const std::string usable(ffi::usable_rules(rust::Str(text), bundle->resources));
  if (usable.empty()) {
    return;
  }
  // The resources a rule may name are part of what was built.
  std::string key = TextDigest(usable + TextDigest(bundle->resources));
  std::vector<uint8_t> identity;
  if (!base::HexStringToBytes(key, &identity)) {
    return;
  }
  const rust::Slice<const uint8_t> id(identity.data(), identity.size());
  rust::Vec<ffi::ListSource> sources;
  sources.push_back({"own", rust::Str(usable), 0});
  auto engine =
      ffi::build_generation(std::move(sources), bundle->resources, id);
  if (!engine->valid()) {
    LOG(WARNING) << "Your own block rules could not be used: "
                 << std::string(engine->error());
    return;
  }
  const auto bytes = engine->serialize();
  bundle->own_engine.assign(reinterpret_cast<const char*>(bytes.data()),
                            bytes.size());
  bundle->own_key = std::move(key);
}

struct OwnLists::Download {
  GURL url;
  bool adding = false;
  int redirects = 0;
  bool refused = false;
  std::unique_ptr<network::SimpleURLLoader> loader;
  base::OnceCallback<void(std::string)> done;
};

OwnLists::OwnLists(Profile* profile) : profile_(profile) {
  CHECK(!profile->IsOffTheRecord());
  timer_.Start(FROM_HERE, kFirstCheck,
               base::BindOnce(&OwnLists::Schedule, base::Unretained(this)));
}
OwnLists::~OwnLists() = default;

void OwnLists::Schedule() {
  if (profile_->GetPrefs()->GetBoolean(kEnabledPref) &&
      profile_->GetPrefs()->GetBoolean(kUpdatesPref)) {
    RefreshDue(/*all=*/false);
  }
  timer_.Start(FROM_HERE, base::Hours(6),
               base::BindOnce(&OwnLists::Schedule, base::Unretained(this)));
}

void OwnLists::Refresh() {
  RefreshDue(/*all=*/true);
}

void OwnLists::RefreshDue(bool all) {
  std::vector<GURL> due;
  for (const auto& item : profile_->GetPrefs()->GetList(kOwnListsPref)) {
    const auto* entry = item.GetIfDict();
    const std::string* url = entry ? entry->FindString("url") : nullptr;
    if (!url) {
      continue;
    }
    const auto age = base::Time::Now() -
                     base::Time::FromSecondsSinceUnixEpoch(
                         entry->FindDouble("updated").value_or(0));
    if (all || age < base::TimeDelta() || age >= kFresh) {
      due.emplace_back(*url);
    }
  }
  for (const auto& url : due) {
    Fetch(url, /*adding=*/false, base::DoNothing());
  }
}

void OwnLists::Add(const std::string& address,
                   base::OnceCallback<void(std::string)> done) {
  std::string text(base::TrimWhitespaceASCII(address, base::TRIM_ALL));
  if (!text.empty() && text.find("://") == std::string::npos) {
    text = "https://" + text;
  }
  const GURL url(text);
  if (!AllowsAddress(url)) {
    std::move(done).Run("Type the list’s full address, starting with https://");
    return;
  }
  const auto& lists = profile_->GetPrefs()->GetList(kOwnListsPref);
  if (std::ranges::any_of(lists, [&](const base::Value& item) {
        const auto* entry = item.GetIfDict();
        const std::string* found = entry ? entry->FindString("url") : nullptr;
        return found && *found == url.spec();
      })) {
    std::move(done).Run("You already have this list");
    return;
  }
  if (lists.size() >= kMaxLists) {
    std::move(done).Run("Merlin keeps up to 20 lists of your own");
    return;
  }
  Fetch(url, /*adding=*/true, std::move(done));
}

bool OwnLists::Remove(const std::string& address) {
  size_t removed = 0;
  {
    ScopedListPrefUpdate update(profile_->GetPrefs(), kOwnListsPref);
    removed = update->EraseIf([&](const base::Value& item) {
      const auto* entry = item.GetIfDict();
      const std::string* url = entry ? entry->FindString("url") : nullptr;
      return url && *url == address;
    });
  }
  if (!removed) {
    return false;
  }
  base::ThreadPool::PostTask(
      FROM_HERE, {base::MayBlock(), base::TaskPriority::BEST_EFFORT},
      base::GetDeleteFileCallback(ListFile(Folder(profile_), address)));
  return true;
}

void OwnLists::Fetch(const GURL& url,
                     bool adding,
                     base::OnceCallback<void(std::string)> done) {
  if (!AllowsAddress(url)) {
    std::move(done).Run("That address can’t be used");
    return;
  }
  auto request = std::make_unique<network::ResourceRequest>();
  request->url = url;
  request->credentials_mode = network::mojom::CredentialsMode::kOmit;
  request->load_flags = net::LOAD_BYPASS_CACHE | net::LOAD_DISABLE_CACHE;
  auto& download = *downloads_.emplace_back(std::make_unique<Download>());
  download.url = url;
  download.adding = adding;
  download.done = std::move(done);
  download.loader =
      network::SimpleURLLoader::Create(std::move(request), kTraffic);
  download.loader->SetTimeoutDuration(base::Seconds(30));
  download.loader->SetOnRedirectCallback(base::BindRepeating(
      [](Download* download, const GURL&, const net::RedirectInfo& redirect,
         const network::mojom::URLResponseHead&, std::vector<std::string>*) {
        // Lists often live behind a mirror's address.
        if (++download->redirects > 5 || !AllowsAddress(redirect.new_url)) {
          download->refused = true;
        }
      },
      // The loader is the download's own.
      base::Unretained(&download)));
  download.loader->DownloadToString(
      profile_->GetDefaultStoragePartition()
          ->GetURLLoaderFactoryForBrowserProcess()
          .get(),
      base::BindOnce(&OwnLists::Fetched, base::Unretained(this), &download),
      kMaxListBytes);
}

void OwnLists::Fetched(Download* download, std::optional<std::string> body) {
  const auto* info = download->loader->ResponseInfo();
  const bool ok = body && !download->refused &&
                  download->loader->NetError() == net::OK && info &&
                  info->headers && info->headers->response_code() == 200;
  GURL url = download->url;
  const bool adding = download->adding;
  auto done = std::move(download->done);
  std::erase_if(downloads_, [&](const auto& other) {
    return other.get() == download;
  });
  if (!ok) {
    std::move(done).Run("Merlin couldn’t download that list");
    return;
  }
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE, {base::MayBlock(), base::TaskPriority::USER_VISIBLE},
      base::BindOnce(&Keep, ListFile(Folder(profile_), url.spec()), url,
                     std::move(*body)),
      base::BindOnce(&OwnLists::Checked, weak_factory_.GetWeakPtr(), url,
                     adding, std::move(done)));
}

void OwnLists::Checked(GURL url,
                       bool adding,
                       base::OnceCallback<void(std::string)> done,
                       std::optional<base::DictValue> entry) {
  if (!entry) {
    std::move(done).Run("There are no block rules at that address");
    return;
  }
  {
    ScopedListPrefUpdate update(profile_->GetPrefs(), kOwnListsPref);
    if (base::DictValue* known = FindList(*update, url.spec())) {
      *known = std::move(*entry);
    } else if (adding) {
      update->Append(std::move(*entry));
    }  // Otherwise it was removed while it downloaded.
  }
  std::move(done).Run(std::string());
}

}  // namespace merlin_adblock
