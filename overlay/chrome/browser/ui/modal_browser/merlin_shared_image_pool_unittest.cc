// Copyright 2026 The Merlin Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include <optional>
#include <utility>

#include "base/command_line.h"
#include "base/logging.h"
#include "base/test/gtest_util.h"
#include "base/test/task_environment.h"
#include "base/time/time.h"
#include "gpu/command_buffer/client/shared_image_pool.h"
#include "gpu/command_buffer/client/test_shared_image_interface.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace gpu {
namespace {

ImageInfo CanvasImage() {
  return ImageInfo(
      gfx::Size(1280, 720), viz::SinglePlaneFormat::kRGBA_8888,
      SHARED_IMAGE_USAGE_RASTER_READ | SHARED_IMAGE_USAGE_RASTER_WRITE);
}

TEST(MerlinSharedImagePool, RejectsAnIdenticallyConfiguredForeignImage) {
  base::test::TaskEnvironment environment;
  auto sii = base::MakeRefCounted<TestSharedImageInterface>();
  auto first =
      SharedImagePool<ClientImage>::Create(CanvasImage(), sii, "first");
  auto second =
      SharedImagePool<ClientImage>::Create(CanvasImage(), sii, "second");
  auto image = first->GetImage();
  ASSERT_TRUE(image);
  EXPECT_CHECK_DEATH(second->ReleaseImage(std::move(image)));
}

TEST(MerlinSharedImagePool, ReusesOnlyReturnedImages) {
  base::test::TaskEnvironment environment;
  auto sii = base::MakeRefCounted<TestSharedImageInterface>();
  auto pool =
      SharedImagePool<ClientImage>::Create(CanvasImage(), sii, "drawing");
  auto live = pool->GetImage();
  auto spare = pool->GetImage();
  ASSERT_TRUE(live);
  ASSERT_TRUE(spare);
  const auto mailbox = spare->GetSharedImage()->mailbox();
  EXPECT_NE(live->GetSharedImage()->mailbox(), mailbox);
  for (int i = 0; i < 128; ++i) {
    pool->ReleaseImage(std::move(spare));
    spare = pool->GetImage();
    ASSERT_TRUE(spare);
    EXPECT_TRUE(spare->HasOneRef());
    EXPECT_EQ(mailbox, spare->GetSharedImage()->mailbox());
  }
}

// An opt-in CPU measurement with a fake backing. No GPU work or new images
// in the timed loop. This measures a single trip through the client pool.
TEST(MerlinSharedImagePool, MeasureRecycling) {
  if (!base::CommandLine::ForCurrentProcess()->HasSwitch("merlin-benchmark")) {
    GTEST_SKIP();
  }
  base::test::TaskEnvironment environment;
  auto sii = base::MakeRefCounted<TestSharedImageInterface>();
  for (bool expiry : {false, true}) {
    auto pool = SharedImagePool<ClientImage>::Create(
        CanvasImage(), sii, "bench", 3u,
        expiry ? std::make_optional(base::Seconds(4)) : std::nullopt);
    auto image = pool->GetImage();
    ASSERT_TRUE(image);
    const auto mailbox = image->GetSharedImage()->mailbox();
    constexpr int kReuseCount = 500000;
    for (int round = 0; round < 4; ++round) {
      auto begin = base::TimeTicks::Now();
      for (int i = 0; i < kReuseCount; ++i) {
        pool->ReleaseImage(std::move(image));
        image = pool->GetImage();
      }
      const auto elapsed = base::TimeTicks::Now() - begin;
      ASSERT_TRUE(image);
      EXPECT_EQ(mailbox, image->GetSharedImage()->mailbox());
      EXPECT_TRUE(image->HasOneRef());
      LOG(INFO) << "image_recycle expiration=" << expiry << " round=" << round
                << " ns=" << elapsed.InMicrosecondsF() * 1000 / kReuseCount;
    }
  }
}

}  // namespace
}  // namespace gpu
