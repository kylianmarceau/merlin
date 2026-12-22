// Copyright 2026 The Merlin Authors. BSD-style license, see LICENSE.

#include "chrome/browser/ui/modal_browser/merlin_tab_splice.h"

#include "base/test/values_test_util.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace modal_browser {
namespace {

using Kind = PendingTabSplice::Kind;

TEST(PendingTabSpliceTest, LegacyClientOnlyAcceptsOneEdit) {
  for (auto kind : {Kind::kInsert, Kind::kRemove}) {
    PendingTabSplice edit;
    EXPECT_TRUE(edit.empty());
    ASSERT_TRUE(edit.Record(kind, 4, "a", false));
    EXPECT_FALSE(edit.Record(kind, 4, "b", false));
    EXPECT_EQ(std::move(edit).ToValue(),
              base::test::ParseJsonDict(R"({"index":4,"id":"a"})"));
  }
}

TEST(PendingTabSpliceTest, InsertionsUseFinalIndices) {
  PendingTabSplice edit;
  ASSERT_TRUE(edit.Record(Kind::kInsert, 3, "b", true));
  ASSERT_TRUE(edit.Record(Kind::kInsert, 3, "a", true));
  ASSERT_TRUE(edit.Record(Kind::kInsert, 5, "d", true));
  ASSERT_TRUE(edit.Record(Kind::kInsert, 5, "c", true));
  EXPECT_EQ(edit.insertions(), 4u);
  EXPECT_FALSE(edit.Record(Kind::kRemove, 3, "a", true));
  EXPECT_FALSE(edit.Record(Kind::kInsert, 2, "x", true));
  EXPECT_FALSE(edit.Record(Kind::kInsert, 8, "x", true));
  EXPECT_EQ(std::move(edit).ToValue(),
            base::test::ParseJsonDict(
                R"({"index":3,"id":"a","following":["b","c","d"]})"));
}

TEST(PendingTabSpliceTest, ClosingFromEitherSidePreservesOriginalOrder) {
  PendingTabSplice edit;
  ASSERT_TRUE(edit.Record(Kind::kRemove, 5, "c", true));
  ASSERT_TRUE(edit.Record(Kind::kRemove, 4, "b", true));
  ASSERT_TRUE(edit.Record(Kind::kRemove, 4, "d", true));
  ASSERT_TRUE(edit.Record(Kind::kRemove, 3, "a", true));
  EXPECT_EQ(edit.insertions(), 0u);
  EXPECT_FALSE(edit.Record(Kind::kRemove, 4, "x", true));
  EXPECT_FALSE(edit.Record(Kind::kRemove, 1, "x", true));
  EXPECT_FALSE(edit.Record(Kind::kInsert, 3, "x", true));
  EXPECT_EQ(std::move(edit).ToValue(),
            base::test::ParseJsonDict(
                R"({"index":3,"id":"a","following":["b","c","d"]})"));
}

TEST(PendingTabSpliceTest, BoundTheWorkOfOneDelivery) {
  PendingTabSplice edit;
  EXPECT_FALSE(edit.Record(Kind::kInsert, -1, "x", true));
  EXPECT_FALSE(edit.Record(Kind::kInsert, 0, "", true));
  for (int i = 0; i < 128; ++i) {
    ASSERT_TRUE(edit.Record(Kind::kInsert, 0, std::to_string(i), true));
  }
  EXPECT_FALSE(edit.Record(Kind::kInsert, 0, "overflow", true));
  EXPECT_EQ(edit.insertions(), 128u);
}

}  // namespace
}  // namespace modal_browser
