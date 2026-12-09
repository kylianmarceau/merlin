//! How many unread items a page's title announces (`state/unread.ts`), for
//! the badge on a favourite tile: "(3) Inbox", "Inbox (12) - Gmail",
//! "5 unread", "• Slack".

use std::sync::LazyLock;

use regex::Regex;

/// A count, a dot for unread without a number, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    Count(u32),
    Dot,
}

static PATTERNS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    [
        Regex::new(r"^\s*[(\[](\d{1,5})\+?[)\]]\s").expect("valid"),
        Regex::new(r"(?i)\b(?:inbox|unread|messages|notifications)\s*\((\d{1,5})\+?\)").expect("valid"),
        Regex::new(r"(?i)\b(\d{1,5})\+?\s+(?:unread|new messages?|new notifications?)\b").expect("valid"),
    ]
});
static MARKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*[•*!]\s+\S").expect("valid"));

pub fn unread_in(title: Option<&str>) -> Option<Unread> {
    let title = title.filter(|t| !t.is_empty())?;
    for pattern in PATTERNS.iter() {
        if let Some(found) = pattern.captures(title) {
            let n: u32 = found[1].parse().unwrap_or(0);
            return (n > 0).then_some(Unread::Count(n));
        }
    }
    MARKED.is_match(title).then_some(Unread::Dot)
}

/// As the badge reads it: up to 99, then "99+".
pub fn unread_label(unread: u32) -> String {
    if unread > 99 { "99+".into() } else { unread.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leading_count_as_facebook_x_and_youtube_put_it() {
        assert_eq!(unread_in(Some("(3) Facebook")), Some(Unread::Count(3)));
        assert_eq!(unread_in(Some("(12+) Home / X")), Some(Unread::Count(12)));
        assert_eq!(unread_in(Some("[4] Matrix")), Some(Unread::Count(4)));
    }

    #[test]
    fn an_inboxs_count_wherever_it_sits() {
        assert_eq!(unread_in(Some("Inbox (12) - someone@example.com - Gmail")), Some(Unread::Count(12)));
        assert_eq!(unread_in(Some("Mail - Inbox (2)")), Some(Unread::Count(2)));
        assert_eq!(unread_in(Some("Notifications (7) | GitHub")), Some(Unread::Count(7)));
        assert_eq!(unread_in(Some("5 unread - Fastmail")), Some(Unread::Count(5)));
    }

    #[test]
    fn a_marked_title_without_a_number_is_a_dot() {
        assert_eq!(unread_in(Some("• Slack | general | Acme")), Some(Unread::Dot));
        assert_eq!(unread_in(Some("* Discord")), Some(Unread::Dot));
    }

    #[test]
    fn ordinary_titles_and_zero_show_nothing() {
        for title in [Some("Python 3 (2024) documentation"), Some("Inbox (0) - Gmail"), Some("Hacker News"), Some(""), None] {
            assert_eq!(unread_in(title), None, "{title:?}");
        }
    }

    #[test]
    fn a_large_count_reads_99_plus() {
        assert_eq!(unread_label(7), "7");
        assert_eq!(unread_label(120), "99+");
    }
}
