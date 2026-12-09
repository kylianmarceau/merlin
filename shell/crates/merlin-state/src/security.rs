//! What the shell says about a page's connection (`lib/security.ts`). The
//! state always comes from Chromium (`Tab.security`, `merlin_urls.h`
//! `ShellSecurityState`), never from the URL's scheme: a page whose
//! certificate error the person proceeded past is https: and still dangerous.

use merlin_protocol::vocabulary::Security;

/// The colour role a badge is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    SiteSecure,
    SiteInsecure,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecurityBadge {
    /// An SF Symbol.
    pub icon: &'static str,
    pub tone: BadgeTone,
    /// What the badge says to VoiceOver, before what pressing it does.
    pub label: &'static str,
}

/// The site badge for a `Tab.security` or `Prompt.security` value. Anything
/// else (an older engine, a page still opening) claims nothing.
pub fn security_badge(state: Option<Security>) -> SecurityBadge {
    let badge = |icon, tone, label| SecurityBadge { icon, tone, label };
    match state {
        Some(Security::Secure) => badge("lock", BadgeTone::SiteSecure, "Connection is secure"),
        Some(Security::Insecure) => badge("exclamationmark.triangle", BadgeTone::SiteInsecure, "Connection is not secure"),
        Some(Security::Dangerous) => {
            badge("exclamationmark.octagon", BadgeTone::Danger, "Dangerous: this site is flagged or its certificate is not valid")
        }
        Some(Security::Internal) => badge("info.circle", BadgeTone::SiteSecure, "Merlin page"),
        Some(Security::Pending) | None => badge("info.circle", BadgeTone::SiteSecure, "Checking the connection"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_badge_follows_chromiums_security_state_not_the_scheme() {
        assert_eq!(
            security_badge(Some(Security::Secure)),
            SecurityBadge { icon: "lock", tone: BadgeTone::SiteSecure, label: "Connection is secure" }
        );
        assert_eq!(security_badge(Some(Security::Insecure)).icon, "exclamationmark.triangle");
        // A certificate error proceeded past: https:, and still no lock.
        assert_eq!(security_badge(Some(Security::Dangerous)).icon, "exclamationmark.octagon");
        assert_eq!(security_badge(Some(Security::Dangerous)).tone, BadgeTone::Danger);
        assert_eq!(security_badge(Some(Security::Internal)).icon, "info.circle");
        // Opening an address, or an engine too old to say: nothing is claimed.
        for state in [Some(Security::Pending), None] {
            assert_eq!(security_badge(state).icon, "info.circle");
            assert!(!security_badge(state).label.contains("secure"));
        }
    }
}
