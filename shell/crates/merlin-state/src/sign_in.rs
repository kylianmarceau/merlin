//! Pages a site sends the person to and expects them back from: signing in,
//! or paying, on another site. A tab stays as it is for those. A tab shown in
//! WebKit would otherwise split the sign-in between two engines, each with
//! its own cookies, and a pinned tab would finish it in another tab.

use url::Url;

/// Words that name such a page, as a part of its host's first names or its path.
const WORDS: &[&str] = &[
    "signin",
    "login",
    "logon",
    "signon",
    "signup",
    "register",
    "oauth",
    "oauth2",
    "oidc",
    "openid",
    "authorize",
    "authorise",
    "authenticate",
    "authentication",
    "auth",
    "sso",
    "saml",
    "saml2",
    "idp",
    "passport",
    "checkpoint",
    "challenge",
    "mfa",
];
/// Words that do only as a host's first name: "accounts.example.com".
const HOSTS: &[&str] = &["account", "accounts", "id", "identity", "appleid", "myaccount"];
/// Where to send the person afterwards, as a part of a parameter's name.
const WAYS_BACK: &[&str] =
    &["return", "redirect", "continue", "callback", "goto", "next", "relaystate", "samlrequest", "backurl"];

/// The page looks like part of signing in: by its host, its path, or
/// because it was told where to send the person back to.
pub fn looks_like_sign_in(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else { return false };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let host = url.host_str().unwrap_or_default();
    // The site's own name says nothing: "login.example" is a site.
    let names: Vec<&str> = host.split('.').collect();
    let before = names.len().saturating_sub(site_labels(host));
    if names[..before].iter().any(|name| HOSTS.contains(name) || is_word(name)) {
        return true;
    }
    if url.path_segments().is_some_and(|mut parts| parts.any(is_word)) {
        return true;
    }
    url.query_pairs().any(|(name, value)| {
        let name = name.to_ascii_lowercase().replace(['_', '-', '.'], "");
        WAYS_BACK.iter().any(|way| name.contains(way)) && (name == "samlrequest" || value.contains("://"))
    })
}

/// "signin", "sign-in", "SignIn.aspx" and "login_v2", but not "signings".
fn is_word(part: &str) -> bool {
    let part = part.to_ascii_lowercase();
    let part = part.split(['.', ';', ':']).next().unwrap_or_default();
    let words: Vec<&str> = part.split(['-', '_']).filter(|word| !word.is_empty()).collect();
    words.iter().any(|word| WORDS.contains(word)) || words.windows(2).any(|pair| WORDS.contains(&pair.concat().as_str()))
}

/// How many of a host's names, from the end, make its site: "example.com",
/// "example.co.za". Close enough for staying where one is; what may share
/// cookies is Chromium's to say.
fn site_labels(host: &str) -> usize {
    let mut names = host.rsplit('.');
    let (last, second) = (names.next().unwrap_or_default(), names.next().unwrap_or_default());
    if last.len() == 2 && second.len() <= 3 { 3 } else { 2 }
}

/// The two pages are on one site, or one under the other's.
pub fn same_site(a: &str, b: &str) -> bool {
    let host = |url: &str| Url::parse(url).ok().and_then(|url| url.host_str().map(str::to_owned));
    let (Some(a), Some(b)) = (host(a), host(b)) else { return false };
    let site = |host: &str| {
        let names: Vec<&str> = host.split('.').collect();
        names[names.len().saturating_sub(site_labels(host))..].join(".")
    };
    // An address is no name: its numbers aren't sites under one another.
    let numbers = |host: &str| host.contains(':') || host.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    a == b || (!numbers(&a) && !numbers(&b) && site(&a) == site(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_in_is_known_by_its_host_its_path_or_its_way_back() {
        for url in [
            "https://www.amazon.co.za/ap/signin?openid.return_to=https%3A%2F%2Fwww.primevideo.com%2Fauth%2Freturn",
            "https://www.amazon.com/ap/register",
            "https://accounts.google.com/v3/anything",
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?client_id=1",
            "https://appleid.apple.com/auth/authorize",
            "https://www.facebook.com/v19.0/dialog/oauth",
            "https://example.com/sign-in",
            "https://example.com/account/SignIn.aspx",
            "https://pay.example/session/1?returnUrl=https://shop.example/done",
            "https://idp.example.edu/profile?SAMLRequest=abc",
        ] {
            assert!(looks_like_sign_in(url), "{url}");
        }
    }

    #[test]
    fn an_ordinary_page_is_not() {
        for url in [
            "https://twitter.com/netflix",
            "https://login.example/",
            "https://example.com/authors/7",
            "https://example.com/signings",
            "https://example.com/search?next=2",
            "https://www.facebook.com/sharer?u=https://www.netflix.com/",
            "mailto:login@example.com",
            "",
        ] {
            assert!(!looks_like_sign_in(url), "{url}");
        }
        // Its address can't tell an article about signing in from the thing
        // itself. Staying in the tab is the safe mistake.
        assert!(looks_like_sign_in("https://en.wikipedia.org/wiki/Login"));
    }

    #[test]
    fn a_site_is_its_name_and_what_is_under_it() {
        assert!(same_site("https://www.amazon.co.za/ap/signin", "https://amazon.co.za/"));
        assert!(same_site("http://a.example.com:8080/", "https://b.example.com/x"));
        assert!(!same_site("https://amazon.co.za/", "https://other.co.za/"));
        assert!(!same_site("https://amazon.com/", "https://primevideo.com/"));
        assert!(!same_site("http://10.0.0.1/", "http://10.1.0.1/"));
        assert!(!same_site("about:blank", "about:blank"));
    }
}
