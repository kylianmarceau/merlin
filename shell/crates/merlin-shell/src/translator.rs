//! The translator the whole app shares: it fetches the models a language
//! needs, unpacks and checks them, and has Translation.swift's hidden process
//! translate with them.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use futures::StreamExt;
use futures::channel::{mpsc, oneshot};
use gpui::{App, AsyncApp, Global, Task};
use merlin_macos::translation as host;
use merlin_state::translation::{ModelFile, Models, Pair, Trouble};
use merlin_theme::motion::duration;
use sha2::{Digest, Sha256};

use crate::gpui_app;

/// Mozilla's address for the files, and for the list of them.
const FILES: &str = "https://firefox-settings-attachments.cdn.mozilla.net/";
const LIST: &str = "https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models-v2/records";
/// Tests keep the models in a folder of their own, and serve them.
const FOLDER_VARIABLE: &str = "MERLIN_TRANSLATION_FOLDER";
const SOURCE_VARIABLE: &str = "MERLIN_TRANSLATION_SOURCE";

/// What a download said.
#[derive(Clone, Copy, Debug)]
enum Said {
    Got(u64),
    /// It ended, with HTTP's status, or 0 when it never got that far.
    Ended(u64),
}

type Answer = Result<Vec<String>, Trouble>;

#[derive(Default)]
struct Translator {
    models: Option<Rc<Models>>,
    next: u64,
    asked: HashMap<u64, oneshot::Sender<Answer>>,
    /// The downloads under way, by address, and who waits for each. One goes
    /// on by itself when its tab is left.
    fetching: HashMap<String, Vec<mpsc::UnboundedSender<Said>>>,
    /// The models its process has read.
    loaded: HashSet<Pair>,
    /// Ends the process once nothing has been asked for a while.
    rest: Option<Task<()>>,
}

impl Global for Translator {}

fn translator(cx: &mut App) -> &mut Translator {
    if !cx.has_global::<Translator>() {
        cx.set_global(Translator::default());
        host::listen(|json| {
            let json = json.to_owned();
            gpui_app::later(move |cx| heard(&json, cx));
        });
    }
    cx.global_mut()
}

fn heard(json: &str, cx: &mut App) {
    #[derive(serde::Deserialize)]
    struct Heard {
        id: Option<u64>,
        texts: Option<Vec<String>>,
        error: Option<String>,
        fetch: Option<String>,
        got: Option<u64>,
        status: Option<u64>,
    }
    let Ok(heard) = serde_json::from_str::<Heard>(json) else { return };
    let translator = translator(cx);
    if let Some(error) = &heard.error {
        log::warn!("translation: {error}");
    }
    if let Some(id) = heard.fetch {
        let said = heard.status.map(Said::Ended).or(heard.got.map(Said::Got));
        for to in translator.fetching.get(&id).into_iter().flatten() {
            if let Some(said) = said {
                let _ = to.unbounded_send(said);
            }
        }
        if heard.status.is_some() {
            translator.fetching.remove(&id);
        }
    } else if let Some(answer) = heard.id.and_then(|id| translator.asked.remove(&id)) {
        let _ = answer.send(heard.texts.ok_or(Trouble::Work));
    } else if heard.id.is_none() {
        // The process is gone, and what it was asked with it.
        translator.asked.clear();
        translator.loaded.clear();
    }
}

fn support() -> PathBuf {
    if let Some(folder) = std::env::var_os(FOLDER_VARIABLE).filter(|folder| !folder.is_empty()) {
        return folder.into();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    // With the rest of what Merlin keeps; a build under another bundle ID
    // keeps its own.
    let id = merlin_macos::system::bundle_id().filter(|id| id != "io.github.kylianmarceau.merlin");
    home.join("Library/Application Support").join(id.as_deref().unwrap_or("Merlin")).join("Translation")
}

fn resource(name: &str) -> Option<PathBuf> {
    let (stem, kind) = name.rsplit_once('.')?;
    merlin_macos::services::resource_path(&format!("Translation/{stem}"), kind).map(PathBuf::from)
}

/// Where a file is kept. Its name changes with what is in it, so a newer
/// model never passes for the one before.
fn kept(pair: &Pair, file: &ModelFile) -> PathBuf {
    let hash = file.unpacked_hash.get(..16).unwrap_or(&file.unpacked_hash);
    support().join(pair.folder()).join(format!("{}-{hash}.bin", file.kind))
}

fn is_there(path: &Path, size: u64) -> bool {
    std::fs::metadata(path).is_ok_and(|found| found.len() == size)
}

/// Mozilla's newer list, read when a file the app knew of was gone. It counts
/// until Merlin brings a list of its own that is different.
fn newer_list(shipped: &str) -> PathBuf {
    support().join(format!("models-{}.json", &hex(&Sha256::digest(shipped))[..16]))
}

pub fn models(cx: &mut App) -> Option<Rc<Models>> {
    if let Some(models) = &translator(cx).models {
        return Some(models.clone());
    }
    let shipped = std::fs::read_to_string(resource("models.json")?).ok()?;
    let newer = std::fs::read_to_string(newer_list(&shipped)).ok();
    let models = Rc::new(newer.as_deref().and_then(Models::parse).or_else(|| Models::parse(&shipped))?);
    translator(cx).models = Some(models.clone());
    Some(models)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Unpacks `packed` to `to` if both are what they should be.
fn unpack(packed: &Path, to: &Path, file: &ModelFile) -> std::io::Result<()> {
    let wrong = |what: &str| std::io::Error::other(format!("{} has the wrong {what}", file.kind));
    let data = std::fs::read(packed)?;
    if hex(&Sha256::digest(&data)) != file.hash {
        return Err(wrong("contents"));
    }
    let decoder = ruzstd::decoding::StreamingDecoder::new(data.as_slice()).map_err(std::io::Error::other)?;
    let mut unpacked = Vec::with_capacity(usize::try_from(file.unpacked_size).unwrap_or_default());
    decoder.take(file.unpacked_size + 1).read_to_end(&mut unpacked)?;
    if hex(&Sha256::digest(&unpacked)) != file.unpacked_hash {
        return Err(wrong("unpacked contents"));
    }
    let part = to.with_extension("part");
    std::fs::write(&part, unpacked)?;
    std::fs::rename(part, to)
}

/// Fetches `url` to `to`, telling `got` how far it is. The error is HTTP's
/// status, or 0.
async fn fetch(url: String, to: &Path, got: &impl Fn(u64, &mut App), cx: &mut AsyncApp) -> Result<(), u64> {
    let (say, mut said) = mpsc::unbounded();
    let path = to.to_string_lossy().into_owned();
    cx.update(|cx| {
        let waiting = translator(cx).fetching.entry(url.clone()).or_default();
        waiting.push(say);
        if waiting.len() == 1 {
            host::fetch(&url, &url, &path);
        }
    });
    while let Some(said) = said.next().await {
        match said {
            Said::Got(bytes) => cx.update(|cx| got(bytes, cx)),
            Said::Ended(200) => return Ok(()),
            Said::Ended(status) => return Err(status),
        }
    }
    Err(0)
}

fn source() -> Option<String> {
    std::env::var(SOURCE_VARIABLE).ok().filter(|source| !source.is_empty())
}

/// Reads Mozilla's list as it is now, and keeps it.
async fn renew(cx: &mut AsyncApp) -> Option<Rc<Models>> {
    let shipped = std::fs::read_to_string(resource("models.json")?).ok()?;
    let (to, part) = (newer_list(&shipped), support().join("models.part"));
    let list = source().map_or_else(|| LIST.to_owned(), |source| format!("{source}records"));
    fetch(list, &part, &|_, _| {}, cx).await.ok()?;
    let models = Rc::new(Models::parse(&std::fs::read_to_string(&part).ok()?)?);
    std::fs::rename(part, to).ok()?;
    cx.update(|cx| translator(cx).models = Some(models.clone()));
    Some(models)
}

/// Has every model of the way from `from` to `to` on this Mac. `progress`
/// hears how much of how much is here, and never when nothing is missing.
pub async fn ready(from: &str, to: &str, progress: impl Fn(u64, u64, &mut App), cx: &mut AsyncApp) -> Result<Vec<Pair>, Trouble> {
    let mut models = cx.update(models).ok_or(Trouble::Work)?;
    let mut renewed = false;
    'list: loop {
        let route = models.route(from, to).ok_or(Trouble::Work)?;
        let wanted = route.iter().flat_map(|pair| models.files(pair).iter().map(move |file| (pair.clone(), file.clone())));
        let missing: Vec<(Pair, ModelFile)> =
            wanted.filter(|(pair, file)| !is_there(&kept(pair, file), file.unpacked_size)).collect();
        let total = missing.iter().map(|(_, file)| file.size).sum();
        let mut before = 0;
        if total > 0 {
            cx.update(|cx| progress(0, total, cx));
        }
        for (pair, file) in missing {
            let to = kept(&pair, &file);
            let packed = to.with_extension("zst");
            let url = format!("{}{}", source().as_deref().unwrap_or(FILES), file.location);
            let size = file.size;
            let here = is_there(&packed, size);
            let fetched =
                if here { Ok(()) } else { fetch(url, &packed, &|got, cx| progress(before + got.min(size), total, cx), cx).await };
            match fetched {
                Ok(()) => {}
                // Mozilla has replaced it: its list says with what.
                Err(404 | 410) if !renewed => {
                    renewed = true;
                    models = renew(cx).await.ok_or(Trouble::Download)?;
                    continue 'list;
                }
                Err(status) => {
                    log::warn!("translation: {} gave {status}", file.location);
                    return Err(Trouble::Download);
                }
            }
            let unpacked = cx.background_executor().spawn(async move {
                let result = unpack(&packed, &to, &file);
                let _ = std::fs::remove_file(&packed);
                if result.is_ok() {
                    forget_older(&to, &file.kind);
                }
                result
            });
            if let Err(error) = unpacked.await {
                log::warn!("translation: {error}");
                return Err(Trouble::Download);
            }
            before += size;
        }
        return Ok(route);
    }
}

/// Removes a model's file that `newest` takes the place of.
fn forget_older(newest: &Path, kind: &str) {
    let Some(folder) = newest.parent().and_then(|folder| std::fs::read_dir(folder).ok()) else { return };
    for entry in folder.flatten() {
        let name = entry.file_name();
        if entry.path() != newest && name.to_string_lossy().starts_with(&format!("{kind}-")) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Stops fetching. What waits for it hears that it failed.
pub fn stop_fetching(cx: &mut App) {
    let translator = translator(cx);
    if !translator.fetching.is_empty() {
        translator.fetching.clear();
        host::stop_fetching();
    }
}

fn ask(mut message: serde_json::Value, cx: &mut App) -> oneshot::Receiver<Answer> {
    let (answer, answered) = oneshot::channel();
    let Some(resources) = resource("index.html").and_then(|page| page.parent().map(Path::to_owned)) else {
        return answered;
    };
    let rest = cx.spawn(async move |cx| {
        cx.background_executor().timer(duration::TRANSLATOR_REST).await;
        cx.update(|cx| {
            let translator = translator(cx);
            if translator.asked.is_empty() {
                translator.loaded.clear();
                host::close();
            }
        });
    });
    let translator = translator(cx);
    translator.rest = Some(rest);
    translator.next += 1;
    translator.asked.insert(translator.next, answer);
    message["id"] = translator.next.into();
    host::ask(&message.to_string(), &resources.to_string_lossy(), &support().to_string_lossy());
    answered
}

/// Translates marked up `texts` along `route`, which [`ready`] gave.
pub async fn translate(route: &[Pair], texts: Vec<String>, cx: &mut AsyncApp) -> Answer {
    let models = cx.update(models).ok_or(Trouble::Work)?;
    for pair in route {
        if cx.update(|cx| translator(cx).loaded.contains(pair)) {
            continue;
        }
        let files: serde_json::Map<String, serde_json::Value> = models
            .files(pair)
            .iter()
            .map(|file| {
                let name = kept(pair, file).file_name().unwrap_or_default().to_string_lossy().into_owned();
                (file.kind.clone(), format!("/models/{}/{name}", pair.folder()).into())
            })
            .collect();
        let load = serde_json::json!({ "load": { "pair": pair.key(), "files": files } });
        cx.update(|cx| ask(load, cx)).await.unwrap_or(Err(Trouble::Work))?;
        cx.update(|cx| translator(cx).loaded.insert(pair.clone()));
    }
    let count = texts.len();
    let chain: Vec<String> = route.iter().map(Pair::key).collect();
    let texts =
        cx.update(|cx| ask(serde_json::json!({ "chain": chain, "texts": texts }), cx)).await.unwrap_or(Err(Trouble::Work))?;
    if texts.len() == count { Ok(texts) } else { Err(Trouble::Work) }
}

/// The languages kept on this Mac, and the room they take.
pub fn kept_languages() -> (Vec<&'static str>, u64) {
    let (mut languages, mut bytes) = (Vec::new(), 0);
    for folder in std::fs::read_dir(support()).into_iter().flatten().flatten() {
        let name = folder.file_name();
        let Some((from, to)) = name.to_str().and_then(|name| name.split_once("-to-")) else { continue };
        let size: u64 = std::fs::read_dir(folder.path())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|file| file.metadata().ok())
            .map(|file| file.len())
            .sum();
        bytes += size;
        let other = if from == "en" { to } else { from };
        if let Some(code) = merlin_state::translation::language(other).filter(|code| size > 0 && !languages.contains(code)) {
            languages.push(code);
        }
    }
    languages.sort_by_key(|code| merlin_state::translation::language_name(code));
    (languages, bytes)
}

/// Removes them all; they come again when a page needs them.
pub fn forget_languages(cx: &mut App) {
    translator(cx).loaded.clear();
    host::close();
    for folder in std::fs::read_dir(support()).into_iter().flatten().flatten() {
        if folder.file_name().to_string_lossy().contains("-to-") {
            let _ = std::fs::remove_dir_all(folder.path());
        }
    }
}
