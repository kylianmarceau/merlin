//! The keys that open a page's links, as they come and go: they pop in one
//! after another, fall away as other letters are typed, and the one chosen
//! swells into its link.

use std::time::{Duration, Instant};

use merlin_protocol::Hint;
use merlin_theme::motion::{curve, duration, hint, spring};

/// Long enough for the last of a pop to be still.
const POP: Duration = duration::PROMPT_DONE;

/// One hint: coming, there, or on its way out.
#[derive(Clone, Debug)]
pub struct Shown {
    pub hint: Hint,
    since: Instant,
    /// When it left, and whether it was the one chosen.
    gone: Option<(Instant, bool)>,
}

/// The hints a page shows.
#[derive(Debug, Default)]
pub struct Hints {
    tab: String,
    typed: String,
    pub shown: Vec<Shown>,
}

const fn leaves(chosen: bool) -> Duration {
    if chosen { duration::SLOW } else { duration::FAST }
}

impl Hints {
    /// The hints the engine has now, `typed` of them so far. `key` is the
    /// letter just typed: with it Chromium opens a link and says no more.
    pub fn step(&mut self, tab: &str, hints: &[Hint], typed: &str, key: Option<char>, now: Instant) {
        if self.tab != tab {
            *self = Self { tab: tab.to_owned(), ..Self::default() };
        }
        self.shown.retain(|s| s.gone.is_none_or(|(at, chosen)| now.duration_since(at) < leaves(chosen)));
        let left: Vec<&Hint> = hints.iter().filter(|hint| hint.label.starts_with(typed)).collect();
        let whole = key.map(|key| format!("{}{key}", self.typed));
        for shown in self.shown.iter_mut().filter(|s| s.gone.is_none()) {
            match left.iter().find(|hint| hint.label == shown.hint.label) {
                Some(hint) => shown.hint = (*hint).clone(),
                None => {
                    let chosen =
                        left.is_empty() && whole.as_ref().is_some_and(|whole| whole.eq_ignore_ascii_case(&shown.hint.label));
                    shown.gone = Some((now, chosen));
                }
            }
        }
        let fresh = !self.shown.iter().any(|s| s.gone.is_none());
        let step = hint::STAGGER.min(hint::SPREAD / left.len().max(1) as u32);
        for (index, hint) in left.into_iter().enumerate() {
            if !self.shown.iter().any(|s| s.gone.is_none() && s.hint.label == hint.label) {
                let since = if fresh { now + step * index as u32 } else { now };
                self.shown.push(Shown { hint: hint.clone(), since, gone: None });
            }
        }
        typed.clone_into(&mut self.typed);
    }
}

impl Shown {
    /// Still coming or going.
    pub fn moving(&self, now: Instant) -> bool {
        self.gone.is_some() || now.saturating_duration_since(self.since) < POP
    }

    /// On its way out.
    pub fn leaving(&self) -> bool {
        self.gone.is_some()
    }

    /// How strongly it shows, and how large.
    pub fn look(&self, now: Instant) -> (f64, f64) {
        if let Some((at, chosen)) = self.gone {
            let t = now.duration_since(at).as_secs_f64() / leaves(chosen).as_secs_f64();
            let t = if chosen { curve::GLIDE } else { curve::EXIT }.ease(t.min(1.0));
            let to = if chosen { hint::CHOSEN } else { hint::AWAY };
            return (1.0 - t, 1.0 + (to - 1.0) * t);
        }
        let since = now.saturating_duration_since(self.since);
        if since >= POP {
            return (1.0, 1.0);
        }
        let (t, _) = spring::hint().sample(0.0, 1.0, 0.0, since.as_secs_f64());
        (t.clamp(0.0, 1.0), hint::FROM + (1.0 - hint::FROM) * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Vec<Hint> {
        ["AS", "AD", "SD"].map(|label| Hint { label: label.to_owned(), x: 1.0, y: 2.0 }).to_vec()
    }

    fn state(hints: &Hints) -> Vec<(&str, Option<bool>)> {
        hints.shown.iter().map(|s| (s.hint.label.as_str(), s.gone.map(|(_, chosen)| chosen))).collect()
    }

    #[test]
    fn others_fall_away_and_the_chosen_one_is_known_by_its_last_letter() {
        let (mut hints, start) = (Hints::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        hints.step("tab", &page(), "", Some('f'), start);
        assert_eq!(state(&hints), [("AS", None), ("AD", None), ("SD", None)]);
        // One after another, from the top.
        assert!(hints.shown.windows(2).all(|two| two[0].since < two[1].since));
        hints.step("tab", &page(), "A", Some('a'), at(500));
        assert_eq!(state(&hints), [("AS", None), ("AD", None), ("SD", Some(false))]);
        hints.step("tab", &[], "", Some('d'), at(520));
        assert_eq!(state(&hints), [("AS", Some(false)), ("AD", Some(true)), ("SD", Some(false))]);
        hints.step("tab", &[], "", None, at(1000));
        assert!(hints.shown.is_empty());
    }

    #[test]
    fn escape_chooses_none_and_another_tab_starts_over() {
        let (mut hints, now) = (Hints::default(), Instant::now());
        hints.step("tab", &page(), "", None, now);
        hints.step("tab", &[], "", None, now);
        assert!(hints.shown.iter().all(|s| s.gone.is_some_and(|(_, chosen)| !chosen)));
        hints.step("other", &[], "", None, now);
        assert!(hints.shown.is_empty());
    }
}
