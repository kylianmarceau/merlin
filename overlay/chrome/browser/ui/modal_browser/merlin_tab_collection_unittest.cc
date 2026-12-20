// Copyright 2026 The Merlin Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>

#include "base/timer/elapsed_timer.h"
#include "components/tabs/public/fake_tab_interface.h"
#include "components/tabs/public/tab_collection.h"
#include "components/tabs/public/unpinned_tab_collection.h"
#include "testing/gmock/include/gmock/gmock.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace {

// Each run visits the same pointers via both paths. Print timings separately
// from correctness checks so scheduler noise can never make a test fail.
TEST(MerlinTabCollectionTest, FlatStripAccess) {
  for (const size_t count : {16u, 160u, 480u}) {
    tabs::UnpinnedTabCollection strip;
    for (size_t i = 0; i < count; ++i) {
      strip.AddTab(std::make_unique<testing::NiceMock<tabs::FakeTabInterface>>(),
                   i);
    }
    ASSERT_EQ(count, strip.TabCountRecursive());
    const size_t rounds = 240000 / count;
    uintptr_t indexed = 0;
    uintptr_t walked = 0;
    base::ElapsedTimer index_timer;
    for (size_t pass = 0; pass < rounds; ++pass) {
      for (size_t i = 0; i < count; ++i) {
        indexed += reinterpret_cast<uintptr_t>(strip.GetTabAtIndexRecursive(i));
      }
    }
    const auto index_time = index_timer.Elapsed();
    base::ElapsedTimer walk_timer;
    for (size_t pass = 0; pass < rounds; ++pass) {
      for (auto* tab : strip) {
        walked += reinterpret_cast<uintptr_t>(tab);
      }
    }
    const auto walk_time = walk_timer.Elapsed();
    EXPECT_EQ(indexed, walked);
    const double visits = static_cast<double>(count * rounds);

    // Measure both directions of the index mapping. Adjacent lookups occur
    // during strip updates, repeated ones while observing the selected tab.
    // Include a full permutation to catch regressions on unrelated lookups.
    const auto tabs = strip.GetTabsRecursive();
    auto measure = [&](size_t step) {
      size_t sum = 0;
      size_t index = count - 1;
      base::ElapsedTimer timer;
      for (size_t n = count * rounds; n > 0; --n) {
        sum += strip.GetIndexOfTabRecursive(tabs[index]).value();
        index = (index + step) % count;
      }
      const auto elapsed = timer.Elapsed();
      EXPECT_EQ(count * rounds * (count - 1) / (step ? 2 : 1), sum);
      return elapsed.InMillisecondsF() * 1e6 / visits;
    };
    const double adjacent = measure(1);
    const double selected = measure(0);
    const double scattered = measure(197);
    std::printf("Merlin tabs=%zu visits=%.0f indexed_ns=%.3f walk_ns=%.3f "
                "adjacent_ns=%.3f selected_ns=%.3f scattered_ns=%.3f\n",
                count, visits, index_time.InMillisecondsF() * 1e6 / visits,
                walk_time.InMillisecondsF() * 1e6 / visits, adjacent, selected,
                scattered);
  }
}

}  // namespace
