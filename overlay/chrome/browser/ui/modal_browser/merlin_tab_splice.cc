// Copyright 2026 The Merlin Authors. BSD-style license, see LICENSE.

#include "chrome/browser/ui/modal_browser/merlin_tab_splice.h"

#include <utility>

#include "base/check.h"

namespace modal_browser {

PendingTabSplice::PendingTabSplice() = default;
PendingTabSplice::PendingTabSplice(PendingTabSplice&&) = default;
PendingTabSplice& PendingTabSplice::operator=(PendingTabSplice&&) = default;
PendingTabSplice::~PendingTabSplice() = default;

bool PendingTabSplice::Record(Kind kind,
                              int index,
                              std::string id,
                              bool allow_range) {
  if (index < 0 || id.empty()) {
    return false;
  }
  if (empty()) {
    kind_ = kind;
    start_ = index;
  } else if (!allow_range || kind != kind_ || ids_.size() == kMaxEdits) {
    return false;
  }

  if (kind == Kind::kInsert) {
    const int offset = index - start_;
    if (offset < 0 || static_cast<size_t>(offset) > ids_.size()) {
      return false;
    }
    ids_.insert(ids_.begin() + offset, std::move(id));
  } else if (index == start_) {
    // The next tab slid into the gap.
    ids_.push_back(std::move(id));
  } else if (index == start_ - 1) {
    // Closing right to left extends the gap towards the beginning.
    --start_;
    ids_.insert(ids_.begin(), std::move(id));
  } else {
    return false;
  }
  return true;
}

base::DictValue PendingTabSplice::ToValue() && {
  CHECK(!empty());
  base::DictValue edit;
  edit.Set("index", start_);
  edit.Set("id", std::move(ids_.front()));
  if (ids_.size() > 1) {
    base::ListValue following;
    following.reserve(ids_.size() - 1);
    for (size_t i = 1; i < ids_.size(); ++i) {
      following.Append(std::move(ids_[i]));
    }
    edit.Set("following", std::move(following));
  }
  return edit;
}

}  // namespace modal_browser
