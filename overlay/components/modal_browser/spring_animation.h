// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef COMPONENTS_MODAL_BROWSER_SPRING_ANIMATION_H_
#define COMPONENTS_MODAL_BROWSER_SPRING_ANIMATION_H_

#include <algorithm>
#include <cmath>
#include <numbers>

#include "base/time/time.h"
#include "ui/gfx/animation/animation.h"
#include "ui/gfx/animation/animation_delegate.h"

namespace modal_browser {

// A value on a spring, like those of Merlin's own shell (Spring::response in
// merlin-theme), for the few things that Chromium draws in Merlin's windows.
// One swing takes about `response` seconds, and a `damping` below 1 lets it
// swing past. With Reduce Motion, the Mac's or Merlin's, it is there at once.
class SpringAnimation final : public gfx::Animation {
 public:
  SpringAnimation(gfx::AnimationDelegate* delegate,
                  double response,
                  double damping,
                  double value)
      : gfx::Animation(base::Hertz(60)),
        rate_(2 * std::numbers::pi / response),
        damping_(std::min(damping, 0.999)),
        value_(value),
        target_(value) {
    set_delegate(delegate);
  }

  // Merlin's own setting; the Mac's counts as well.
  static void SetReduced(bool reduced) { reduced_ = reduced; }

  // Sends it to `target`, from where it is and with the speed it has.
  void Aim(double target) {
    if (reduced_ || gfx::Animation::PrefersReducedMotion()) {
      Jump(target);
      return;
    }
    target_ = target;
    if (value_ != target_) Start();
  }

  // There and gone, as gfx::SlideAnimation has them.
  void Show() { Aim(1); }
  void Hide() { Aim(0); }

  // Puts it at `value`, at rest.
  void Jump(double value) {
    value_ = target_ = value;
    speed_ = 0;
    Stop();
    if (delegate()) delegate()->AnimationProgressed(this);
  }

  // gfx::Animation:
  double GetCurrentValue() const override;

 private:
  void AnimationStarted() override;
  void Step(base::TimeTicks now) override;

  static inline bool reduced_ = false;

  const double rate_;
  const double damping_;
  double value_;
  double target_;
  double speed_ = 0;
  base::TimeTicks last_;
};

inline double SpringAnimation::GetCurrentValue() const {
  return value_;
}

inline void SpringAnimation::AnimationStarted() {
  last_ = base::TimeTicks();
}

inline void SpringAnimation::Step(base::TimeTicks now) {
  // Its first step is a frame long, and none is longer than four.
  const double time =
      last_.is_null() ? 1.0 / 60 : std::clamp((now - last_).InSecondsF(), 0.0, 4.0 / 60);
  last_ = now;
  const double away = value_ - target_;
  const double turn = rate_ * std::sqrt(1 - damping_ * damping_);
  const double push = (speed_ + damping_ * rate_ * away) / turn;
  const double fade = std::exp(-damping_ * rate_ * time);
  const double sine = std::sin(turn * time);
  const double cosine = std::cos(turn * time);
  value_ = target_ + fade * (away * cosine + push * sine);
  speed_ = fade * (speed_ * cosine - (damping_ * rate_ * push + turn * away) * sine);
  const bool rests = std::abs(value_ - target_) < 0.001 && std::abs(speed_) < 0.01;
  if (rests) {
    value_ = target_;
    speed_ = 0;
  }
  if (delegate()) delegate()->AnimationProgressed(this);
  if (rests) Stop();
}

}  // namespace modal_browser

#endif  // COMPONENTS_MODAL_BROWSER_SPRING_ANIMATION_H_
