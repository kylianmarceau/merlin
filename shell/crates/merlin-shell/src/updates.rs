//! Checking for and installing Merlin's releases (`state/updates.ts`),
//! shared by every window. Automatic checks are opt-in and run every eight
//! hours while Merlin is open; installing always starts from the button.

use std::time::Duration;

use gpui::{App, Global, Task};
use merlin_state::prefs::UpdateChannel;
use merlin_state::updates::{CHECK_EVERY_MS, Channel, UpdateState, effective_channel, first_start, read_releases};

/// Where the last check's time is kept between launches.
const LAST_CHECK: &str = "updateLastCheck";
/// And the version started last.
const LAST_VERSION: &str = "lastVersion";

struct Updates {
    state: UpdateState,
    /// The automatic checks, while the setting is on.
    timer: Option<Task<()>>,
    /// The settings last followed: automatic checks and the channel.
    followed: (bool, UpdateChannel),
    /// The version started before this one, until the first window has asked.
    before: Option<Option<String>>,
}

impl Global for Updates {}

fn now() -> u64 {
    crate::recovery::now_ms()
}

/// The updates' state, for Settings.
pub fn state(cx: &App) -> UpdateState {
    cx.try_global::<Updates>().map(|u| u.state.clone()).unwrap_or_default()
}

fn edit(cx: &mut App, change: impl FnOnce(&mut UpdateState)) {
    if !cx.has_global::<Updates>() {
        return;
    }
    change(&mut cx.global_mut::<Updates>().state);
    cx.refresh_windows();
}

/// The channel the setting means for this version.
pub fn channel(cx: &App) -> Channel {
    let version = state(cx).version;
    let choice = match crate::prefs::get(cx).update_channel {
        UpdateChannel::Auto => None,
        UpdateChannel::Stable => Some(Channel::Stable),
        UpdateChannel::Beta => Some(Channel::Beta),
    };
    effective_channel(choice, version.as_deref())
}

/// Asks GitHub once.
pub fn check(cx: &mut App) {
    let mut started = false;
    edit(cx, |state| started = state.begin_check());
    if !started {
        return;
    }
    let version = state(cx).version.unwrap_or_default();
    let channel = channel(cx);
    merlin_macos::update::releases(move |fetched| {
        let found = match fetched {
            merlin_macos::update::Fetched::Answered { status, body } => read_releases(status, &body, &version, channel),
            merlin_macos::update::Fetched::Failed(error) => Err(error),
        };
        crate::gpui_app::later(move |cx| {
            let at = now();
            edit(cx, |state| state.finish_check(found, at));
            merlin_macos::defaults::write(LAST_CHECK, Some(&at.to_string()));
        });
    });
}

/// Downloads and installs the update found; Merlin restarts into it.
pub fn install(cx: &mut App) {
    let mut target = None;
    edit(cx, |state| target = state.begin_install());
    let Some((tag, current)) = target else { return };
    let came = |share| {
        crate::gpui_app::later(move |cx| {
            let said = cx.has_global::<Updates>() && cx.global_mut::<Updates>().state.install_came(share);
            if said {
                cx.refresh_windows();
            }
        });
    };
    merlin_macos::update::install(&tag, &current, came, |error| {
        crate::gpui_app::later(move |cx| edit(cx, |state| state.install_failed(error)));
    });
}

/// The version running, when this is its first start after an update: for the
/// first window to say so. `used` is whether somebody had Merlin before.
pub fn take_news(used: bool, cx: &mut App) -> Option<String> {
    if !cx.has_global::<Updates>() {
        return None;
    }
    let updates = cx.global_mut::<Updates>();
    let before = updates.before.take()?;
    updates.state.version.clone().filter(|now| first_start(before.as_deref(), now, used))
}

/// Starts following the settings; call once at startup.
pub fn install_global(cx: &mut App) {
    let version = merlin_macos::system::release_version();
    let before = version.as_deref().map(|version| {
        let before = merlin_macos::defaults::read(LAST_VERSION);
        if before.as_deref() != Some(version) {
            merlin_macos::defaults::write(LAST_VERSION, Some(version));
        }
        before
    });
    let can_install = version.is_some() && merlin_macos::update::can_install();
    let mut state = UpdateState::new(version, can_install);
    state.last_check = merlin_macos::defaults::read(LAST_CHECK).and_then(|v| v.parse().ok()).unwrap_or(0);
    let prefs = crate::prefs::get(cx);
    cx.set_global(Updates { state, timer: None, followed: (!prefs.update_checks, prefs.update_channel), before });
    follow(cx);
    cx.observe_global::<crate::prefs::Prefs>(follow).detach();
}

/// Starts or stops the automatic checks as the setting says, and forgets
/// what an earlier channel found.
fn follow(cx: &mut App) {
    let prefs = crate::prefs::get(cx);
    let (checks, channel) = cx.global::<Updates>().followed;
    if channel != prefs.update_channel {
        edit(cx, UpdateState::channel_changed);
    }
    let changed = checks != prefs.update_checks;
    cx.global_mut::<Updates>().followed = (prefs.update_checks, prefs.update_channel);
    if !changed {
        return;
    }
    let on = prefs.update_checks && state(cx).version.is_some();
    let timer = on.then(|| {
        if state(cx).due(now()) {
            check(cx);
        }
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(CHECK_EVERY_MS)).await;
                cx.update(check);
            }
        })
    });
    cx.global_mut::<Updates>().timer = timer;
}
