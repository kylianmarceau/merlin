//! What the shell says about a page's connection (`lib/security.ts`). The
//! state always comes from Chromium (`Tab.security`, `merlin_urls.h`
//! `ShellSecurityState`), never from the URL's scheme: a page whose
//! certificate error the person proceeded past is https: and still dangerous.

use merlin_protocol::vocabulary::Security;
use url::{Host, Url};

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

/// A site on this Mac itself, as one being worked on is: what is sent to it
/// never leaves the Mac, encrypted or not.
pub fn on_this_mac(url: &str) -> bool {
    match Url::parse(url).ok().as_ref().and_then(Url::host) {
        Some(Host::Domain(name)) => name == "localhost" || name.ends_with(".localhost"),
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

/// What the address says before the site when its connection is not
/// private; nothing when it is, can't be told, or there is none to listen to.
pub fn security_warning(state: Security, url: &str) -> Option<&'static str> {
    match state {
        Security::Insecure if on_this_mac(url) => None,
        Security::Insecure => Some("Not secure"),
        Security::Dangerous => Some("Dangerous"),
        Security::Secure | Security::Internal | Security::Pending => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_warns_of_what_others_could_read() {
        for url in ["http://example.com/", "http://localhost.example.com/", "http://192.168.1.20/", "http://notlocalhost/"] {
            assert_eq!(security_warning(Security::Insecure, url), Some("Not secure"), "{url}");
        }
        for url in ["http://localhost:3000/", "http://app.localhost/", "http://127.0.0.1:8080/", "http://[::1]/"] {
            assert_eq!(security_warning(Security::Insecure, url), None, "{url}");
            assert_eq!(security_warning(Security::Dangerous, url), Some("Dangerous"), "{url}");
        }
        assert_eq!(security_warning(Security::Secure, "https://example.com/"), None);
    }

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
