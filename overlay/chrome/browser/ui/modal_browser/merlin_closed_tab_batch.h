// Copyright 2026 The modal_browser Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_CLOSED_TAB_BATCH_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_CLOSED_TAB_BATCH_H_

#include <cstddef>
#include <utility>

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "base/timer/timer.h"

namespace modal_browser {

// A large strip can be closed in one operation or one tab at a time.
// Wait for destruction callbacks and give a quick reopen a chance to reuse
// the freed pages. No timer or allocator call for ordinary individual closes.
class ClosedTabBatch {
 public:
  explicit ClosedTabBatch(base::RepeatingClosure reclaim)
      : reclaim_(std::move(reclaim)) {}

  void Closed(size_t count) {
    if (!count) {
      return;
    }
    const auto now = base::TimeTicks::Now();
    if (now < next_allowed_) {
      return;
    }
    if (!timer_.IsRunning() &&
        (!pending_ || now - first_ > base::Seconds(10))) {
      first_ = now;
      pending_ = 0;
    }
    pending_ += count;
    last_ = now;
    if (pending_ >= 12 && !timer_.IsRunning()) {
      timer_.Start(FROM_HERE, kQuiet, this, &ClosedTabBatch::Check);
    }
  }

  void Cancel() {
    pending_ = 0;
    timer_.Stop();
  }

 private:
  static constexpr auto kQuiet = base::Seconds(2);
  void Check() {
    const auto now = base::TimeTicks::Now();
    if (now - last_ < kQuiet) {
      timer_.Start(FROM_HERE, kQuiet - (now - last_), this,
                   &ClosedTabBatch::Check);
      return;
    }
    pending_ = 0;
    next_allowed_ = now + base::Seconds(30);
    reclaim_.Run();
  }

  size_t pending_ = 0;
  base::TimeTicks first_;
  base::TimeTicks last_;
  base::TimeTicks next_allowed_;
  base::RepeatingClosure reclaim_;
  base::OneShotTimer timer_;
};

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_CLOSED_TAB_BATCH_H_
