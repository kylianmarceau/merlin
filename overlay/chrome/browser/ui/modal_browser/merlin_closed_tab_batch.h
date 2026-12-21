// Copyright 2026 The modal_browser Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_CLOSED_TAB_BATCH_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_CLOSED_TAB_BATCH_H_

#include <cstddef>

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "base/timer/timer.h"

namespace modal_browser {

// A large strip can be closed in one operation or one tab at a time.
// Wait for destruction callbacks and give a quick reopen a chance to reuse
// the freed pages. No timer or allocator call for ordinary individual closes.
class ClosedTabBatch {
 public:
  explicit ClosedTabBatch(base::RepeatingClosure reclaim);
  ~ClosedTabBatch();

  void Closed(size_t count);
  void Cancel();

 private:
  static constexpr auto kQuiet = base::Seconds(2);
  void Check();

  size_t pending_ = 0;
  base::TimeTicks first_;
  base::TimeTicks last_;
  base::TimeTicks next_allowed_;
  base::RepeatingClosure reclaim_;
  base::OneShotTimer timer_;
};

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_CLOSED_TAB_BATCH_H_
