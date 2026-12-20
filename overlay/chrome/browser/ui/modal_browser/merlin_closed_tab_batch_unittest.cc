// Copyright 2026 The modal_browser Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "chrome/browser/ui/modal_browser/merlin_closed_tab_batch.h"

#include "base/test/bind.h"
#include "base/test/task_environment.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace modal_browser {
namespace {

class ClosedTabBatchTest : public testing::Test {
 protected:
  base::test::TaskEnvironment time_{
      base::test::TaskEnvironment::TimeSource::MOCK_TIME};
  int calls_ = 0;
  ClosedTabBatch batch_{base::BindLambdaForTesting([&] { ++calls_; })};
};

TEST_F(ClosedTabBatchTest, SmallOrWidelySpacedClosesDoNothing) {
  batch_.Closed(11);
  time_.FastForwardBy(base::Seconds(11));
  batch_.Closed(1);
  time_.FastForwardBy(base::Minutes(5));
  EXPECT_EQ(calls_, 0);
}

TEST_F(ClosedTabBatchTest, WaitsForTheLastCloseAndLimitsRepeatWork) {
  batch_.Closed(10);
  batch_.Closed(2);
  time_.FastForwardBy(base::Seconds(1));
  batch_.Closed(37);
  time_.FastForwardBy(base::Seconds(1));
  EXPECT_EQ(calls_, 0);
  time_.FastForwardBy(base::Seconds(1));
  EXPECT_EQ(calls_, 1);
  batch_.Closed(50);
  time_.FastForwardBy(base::Seconds(31));
  EXPECT_EQ(calls_, 1);
  batch_.Closed(50);
  time_.FastForwardBy(base::Seconds(2));
  EXPECT_EQ(calls_, 2);
}

TEST_F(ClosedTabBatchTest, ReopeningOrShuttingDownCancelsTheBatch) {
  batch_.Closed(40);
  batch_.Cancel();
  batch_.Closed(1);
  time_.FastForwardBy(base::Seconds(40));
  EXPECT_EQ(calls_, 0);
}

}  // namespace
}  // namespace modal_browser
