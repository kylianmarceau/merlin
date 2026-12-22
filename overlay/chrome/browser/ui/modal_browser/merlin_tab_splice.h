// Copyright 2026 The Merlin Authors. BSD-style license, see LICENSE.

#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_TAB_SPLICE_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_TAB_SPLICE_H_

#include <cstddef>
#include <string>
#include <vector>

#include "base/values.h"

namespace modal_browser {

// Coalesce a single contiguous run within one delivery. The IDs are in
// strip order on the longer side of the edit, regardless of the order in
// which TabStripModel notified us. Never retain a tab being destroyed.
class PendingTabSplice {
 public:
  enum class Kind { kInsert, kRemove };

  PendingTabSplice();
  PendingTabSplice(PendingTabSplice&&);
  PendingTabSplice& operator=(PendingTabSplice&&);
  ~PendingTabSplice();

  // False means the caller must send a full snapshot.
  [[nodiscard]] bool Record(Kind kind,
                            int index,
                            std::string id,
                            bool allow_range);
  bool empty() const { return ids_.empty(); }
  size_t insertions() const { return kind_ == Kind::kInsert ? ids_.size() : 0; }

  base::DictValue ToValue() &&;

 private:
  // Bound both incremental index lookups and edits at the front of a run.
  static constexpr size_t kMaxEdits = 128;
  Kind kind_ = Kind::kInsert;
  int start_ = 0;
  std::vector<std::string> ids_;
};

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_TAB_SPLICE_H_
