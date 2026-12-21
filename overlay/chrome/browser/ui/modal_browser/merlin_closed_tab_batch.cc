// Copyright 2026 The modal_browser Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "chrome/browser/ui/modal_browser/merlin_closed_tab_batch.h"

#include <utility>

namespace modal_browser {

ClosedTabBatch::ClosedTabBatch(base::RepeatingClosure reclaim)
    : reclaim_(std::move(reclaim)) {}

ClosedTabBatch::~ClosedTabBatch() = default;

void ClosedTabBatch::Closed(size_t count) {
  if (!count) {
    return;
  }
  const auto now = base::TimeTicks::Now();
  if (now < next_allowed_) {
    return;
  }
  if (!timer_.IsRunning() && (!pending_ || now - first_ > base::Seconds(10))) {
    first_ = now;
    pending_ = 0;
  }
  pending_ += count;
  last_ = now;
  if (pending_ >= 12 && !timer_.IsRunning()) {
    timer_.Start(FROM_HERE, kQuiet, this, &ClosedTabBatch::Check);
  }
}

void ClosedTabBatch::Cancel() {
  pending_ = 0;
  timer_.Stop();
}

void ClosedTabBatch::Check() {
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

}  // namespace modal_browser
