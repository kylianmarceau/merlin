//! The address field's suggestions (`state/omnibox.ts`): which rows answer
//! which query, and what choosing one opens.

use merlin_protocol::{Suggestion, SuggestionKind};

use crate::prefs::OpenPageReturn;

/// The field that asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOwner {
    /// The toolbar's address field shows its list under itself.
    Address,
    /// The start page and the new-tab pop-up show theirs in place.
    Search,
}

/// `query_id` and `text` are the latest query; `items` are the rows of
/// query `items_query_id`. Until the latest query's rows arrive the older
/// ones stay, greyed, and can't be chosen. `selected` -1 means what was typed.
#[derive(Clone, Debug, PartialEq)]
pub struct Omnibox {
    pub query_id: String,
    pub text: String,
    pub items: Vec<Suggestion>,
    pub items_query_id: Option<String>,
    pub selected: isize,
    pub owner: SearchOwner,
    pub address_dark: Option<bool>,
}

/// The rows that answer the latest query: the only ones that can be chosen.
pub fn current_suggestions(omnibox: Option<&Omnibox>) -> &[Suggestion] {
    match omnibox {
        Some(o) if o.items_query_id.as_deref() == Some(o.query_id.as_str()) => &o.items,
        _ => &[],
    }
}

/// Whether the latest query's rows have arrived, none of them included.
pub fn answered(omnibox: Option<&Omnibox>) -> bool {
    omnibox.is_none_or(|o| o.items_query_id.as_deref() == Some(o.query_id.as_str()))
}

/// A new query; the field's last rows stay, greyed, until its own arrive.
pub fn start_query(
    current: Option<&Omnibox>,
    query_id: &str,
    text: &str,
    owner: SearchOwner,
    address_dark: Option<bool>,
) -> Omnibox {
    let kept = current.filter(|c| c.owner == owner);
    Omnibox {
        query_id: query_id.into(),
        text: text.into(),
        items: kept.map(|k| k.items.clone()).unwrap_or_default(),
        items_query_id: kept.and_then(|k| k.items_query_id.clone()),
        selected: -1,
        owner,
        address_dark,
    }
}

/// Rows from Chromium. An older query's never replace newer ones (`None`: unchanged).
pub fn accept_results(current: Option<&Omnibox>, query_id: &str, items: Vec<Suggestion>) -> Option<Omnibox> {
    let current = current.filter(|c| c.query_id == query_id)?;
    let selected = current.selected.min(items.len() as isize - 1);
    Some(Omnibox { items, items_query_id: Some(query_id.into()), selected, ..current.clone() })
}

/// Moves the highlight among the current rows (`None`: unchanged).
pub fn move_selection(omnibox: Option<&Omnibox>, delta: isize) -> Option<Omnibox> {
    let items = current_suggestions(omnibox);
    let omnibox = omnibox?;
    if items.is_empty() {
        return None;
    }
    // A default top suggestion already shows highlighted while nothing is
    // chosen, so moving starts from it and never goes above it.
    let top = if items[0].default { 0 } else { -1 };
    let from = top.max(omnibox.selected);
    Some(Omnibox { selected: top.max((items.len() as isize - 1).min(from + delta)), ..omnibox.clone() })
}

/// What `omnibox.open` is sent for a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuggestionChoice {
    pub query_id: String,
    pub index: usize,
    pub url: String,
}

/// The query, index and address of row `index`; `None` for a greyed row.
pub fn suggestion_choice(omnibox: Option<&Omnibox>, index: usize) -> Option<SuggestionChoice> {
    let item = current_suggestions(omnibox).get(index)?;
    Some(SuggestionChoice { query_id: omnibox?.query_id.clone(), index, url: item.url.clone() })
}

/// The rest of the top suggestion's address, shown after what was typed
/// (`AddressField.tsx`): only for the text that query was for, never while
/// deleting, and only when that row is Chromium's default.
pub fn inline_completion<'a>(omnibox: Option<&'a Omnibox>, text: &str, deleting: bool) -> &'a str {
    let Some(o) = omnibox.filter(|o| o.text == text && !deleting) else {
        return "";
    };
    match current_suggestions(Some(o)).first() {
        Some(top) if top.default => &top.completion,
        _ => "",
    }
}

/// What Return in the address field opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddressEnter {
    /// A row, as Chromium's list has it.
    Open(SuggestionChoice),
    /// Chromium's own Enter for the text, naming the query it answers.
    Enter { query_id: Option<String> },
}

/// Return takes the default suggestion, as Chromium does, except that
/// with Settings › General › "When input looks like a website: Prefer
/// Search Engine" a site-looking default ("example.com") gives way to
/// the search row. A typed scheme ("https://…") still opens.
pub fn address_enter(omnibox: Option<&Omnibox>, text: &str, prefer_search: bool) -> AddressEnter {
    let items = current_suggestions(omnibox);
    if let Some(top) = items.first()
        && prefer_search
        && top.default
        && top.kind == SuggestionKind::Url
        && !typed_scheme(text.trim())
        && let Some(choice) =
            items.iter().position(|item| item.kind == SuggestionKind::Search).and_then(|index| suggestion_choice(omnibox, index))
    {
        return AddressEnter::Open(choice);
    }
    AddressEnter::Enter { query_id: omnibox.map(|o| o.query_id.clone()) }
}

/// A typed address that is plainly a web address ("https://…"), else
/// `None`: only Chromium can tell what the rest means.
pub fn address_url(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    let lower = trimmed.get(..8).unwrap_or(trimmed).to_ascii_lowercase();
    let rest = if lower.starts_with("https://") {
        &trimmed[8..]
    } else if lower.starts_with("http://") {
        &trimmed[7..]
    } else {
        return None;
    };
    (!rest.is_empty() && !rest.chars().any(char::is_whitespace)).then_some(trimmed)
}

/// "scheme://" at the start, as `/^[a-z][a-z0-9+.-]*:\/\//i`.
fn typed_scheme(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once("://") else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// Whether row `index` shows highlighted. While a new query's rows are
/// on their way the old default stays lit, until the rows grey (`stale`).
pub fn row_highlighted(omnibox: Option<&Omnibox>, index: usize, default: bool, stale: bool) -> bool {
    let Some(o) = omnibox else {
        return false;
    };
    if current_suggestions(Some(o)).is_empty() {
        return !stale && index == 0 && default;
    }
    o.selected == index as isize || (o.selected == -1 && index == 0 && default)
}

/// The suggestions of a search field that shows them in place (the start
/// page's and the new-tab pop-up's, `useSearch.ts`): only for its own
/// query of exactly this text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchRows<'a> {
    pub items: &'a [Suggestion],
    /// Rows of an older query, kept until this text's arrive: they can't be chosen.
    pub pending: bool,
    /// The row Return opens; -1 for what was typed. A default top row is
    /// chosen until another is.
    pub chosen: isize,
}

pub fn search_rows<'a>(omnibox: Option<&'a Omnibox>, text: &str) -> SearchRows<'a> {
    let mine = omnibox.filter(|o| !text.trim().is_empty() && o.owner == SearchOwner::Search && o.text == text);
    let Some(mine) = mine else {
        return SearchRows { items: &[], pending: false, chosen: -1 };
    };
    let pending = current_suggestions(Some(mine)).is_empty();
    let top_default = mine.items.first().is_some_and(|i| i.default);
    let chosen = if pending {
        -1
    } else if mine.selected >= 0 {
        mine.selected
    } else if top_default {
        0
    } else {
        -1
    };
    SearchRows { items: &mine.items, pending, chosen }
}

impl SearchRows<'_> {
    /// The row shown highlighted: while older rows still look current
    /// (not yet `stale`), so does their highlight.
    pub fn selected(&self, stale: bool) -> isize {
        if self.pending && !stale { if self.items.first().is_some_and(|i| i.default) { 0 } else { -1 } } else { self.chosen }
    }
}

/// Whether an open page's row opens the page once more, rather than going to
/// its tab: Return does one of them, by the person's choice, and Command-Return
/// the other.
pub fn opens_again(on_return: OpenPageReturn, command: bool) -> bool {
    command != (on_return == OpenPageReturn::Open)
}

/// That, in words.
pub fn open_page_action(on_return: OpenPageReturn, command: bool) -> &'static str {
    if opens_again(on_return, command) { "Open again" } else { "Switch to tab" }
}

/// What marks an open page's row while it isn't the highlighted one.
pub fn open_page_mark(on_return: OpenPageReturn) -> &'static str {
    match on_return {
        OpenPageReturn::Switch => "Switch to tab",
        OpenPageReturn::Open => "Open in a tab",
    }
}

/// What choosing a suggestion does, under its title.
pub fn suggestion_detail(item: &Suggestion, host: &str, on_return: OpenPageReturn) -> Option<String> {
    match item.kind {
        SuggestionKind::Tab => Some(open_page_mark(on_return).into()),
        SuggestionKind::Search => Some("Search".into()),
        SuggestionKind::Url => [item.detail.as_str(), host].into_iter().find(|s| !s.is_empty()).map(str::to_owned),
    }
}

/// What a row leads to, which is how it is known from one answer to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeadsTo {
    /// Whatever is typed: a search for just that, or the address itself. One
    /// row, as more is typed.
    Typed(SuggestionKind),
    Search(String),
    Page(String),
}

/// Where `item` leads, in the answer to `typed`.
pub fn leads_to(item: &Suggestion, typed: &str) -> LeadsTo {
    let plain = |text: &str| text.trim().trim_end_matches('/').to_lowercase();
    if item.kind != SuggestionKind::Tab && plain(&item.title) == plain(typed) {
        return LeadsTo::Typed(item.kind);
    }
    match item.kind {
        SuggestionKind::Search => LeadsTo::Search(plain(&item.title)),
        SuggestionKind::Url | SuggestionKind::Tab => LeadsTo::Page(item.url.clone()),
    }
}

/// A row is a page open in a tab, which can be switched to or opened again.
pub fn offers_open_tab(omnibox: Option<&Omnibox>) -> bool {
    omnibox.is_some_and(|o| o.items.iter().any(|item| item.kind == SuggestionKind::Tab))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_plain_web_addresses_are_addresses() {
        use super::address_url;
        assert_eq!(address_url("  https://video.test/a?b  "), Some("https://video.test/a?b"));
        assert_eq!(address_url("HTTP://x.test"), Some("HTTP://x.test"));
        assert_eq!(address_url("https://"), None);
        assert_eq!(address_url("https://a b"), None);
        assert_eq!(address_url("video.test"), None);
        assert_eq!(address_url("ftp://x.test"), None);
    }

    use super::*;

    #[test]
    fn a_row_is_known_by_what_it_leads_to() {
        let row = |kind, title: &str, url: &str| Suggestion {
            kind,
            title: title.into(),
            detail: String::new(),
            url: url.into(),
            completion: String::new(),
            default: false,
        };
        let (search, page) = (SuggestionKind::Search, SuggestionKind::Url);
        // The search for what is typed is one row, whatever that is by now.
        let typed = leads_to(&row(search, "fel", "https://s.test/?q=fel"), "Fel ");
        assert_eq!(typed, leads_to(&row(search, "fells", "https://s.test/?q=fells"), "fells"));
        assert_ne!(typed, leads_to(&row(search, "fells walk", "https://s.test/?q=fells+walk"), "fells"));
        // So is the address itself, which isn't the search beside it.
        let address = leads_to(&row(page, "fells.test", "https://fells.test/"), "fells.test/");
        assert_eq!(address, LeadsTo::Typed(page));
        assert_ne!(address, leads_to(&row(search, "fells.test", "https://s.test/?q=fells.test"), "fells.test"));
        // A page is the same page once it is open in a tab.
        let open = leads_to(&row(SuggestionKind::Tab, "The fells", "https://fells.test/"), "fe");
        assert_eq!(open, leads_to(&row(page, "The fells", "https://fells.test/"), "fel"));
    }

    fn row(url: &str) -> Suggestion {
        Suggestion {
            kind: SuggestionKind::Url,
            title: url.into(),
            detail: String::new(),
            url: url.into(),
            completion: String::new(),
            default: false,
        }
    }
    fn youtube() -> Suggestion {
        Suggestion { default: true, completion: "tube.com".into(), ..row("https://youtube.com/") }
    }
    fn search() -> Suggestion {
        Suggestion { kind: SuggestionKind::Search, ..row("https://search.test/?q=you") }
    }
    fn your_dictionary() -> Suggestion {
        Suggestion { default: true, completion: "rdictionary.com".into(), ..row("https://yourdictionary.com/") }
    }

    enum Step {
        Text(&'static str, &'static str),
        Rows(&'static str, Vec<Suggestion>),
    }

    fn typed(steps: Vec<Step>) -> Option<Omnibox> {
        let mut omnibox: Option<Omnibox> = None;
        for step in steps {
            omnibox = match step {
                Step::Text(id, text) => Some(start_query(omnibox.as_ref(), id, text, SearchOwner::Address, None)),
                Step::Rows(id, rows) => accept_results(omnibox.as_ref(), id, rows).or(omnibox),
            };
        }
        omnibox
    }

    #[test]
    fn a_new_querys_rows_are_greyed_until_they_arrive_and_cant_be_opened() {
        let o = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube(), search()]), Step::Text("q2", "your")]);
        assert_eq!(o.as_ref().unwrap().items, [youtube(), search()]);
        assert!(current_suggestions(o.as_ref()).is_empty());
        assert_eq!(suggestion_choice(o.as_ref(), 0), None);
        assert_eq!(move_selection(o.as_ref(), 1), None);
    }

    #[test]
    fn replies_out_of_order_a_late_answer_to_an_older_query_never_takes_over() {
        let o = typed(vec![
            Step::Text("q1", "you"),
            Step::Text("q2", "your"),
            Step::Rows("q2", vec![your_dictionary()]),
            Step::Rows("q1", vec![youtube(), search()]),
        ]);
        assert_eq!(current_suggestions(o.as_ref()), [your_dictionary()]);
        assert_eq!(
            suggestion_choice(o.as_ref(), 0),
            Some(SuggestionChoice { query_id: "q2".into(), index: 0, url: "https://yourdictionary.com/".into() })
        );
    }

    #[test]
    fn opening_sends_the_query_index_and_address_of_the_row_that_was_shown() {
        let o = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube(), search()])]);
        let moved = move_selection(o.as_ref(), 1);
        assert_eq!(moved.as_ref().unwrap().selected, 1);
        assert_eq!(
            suggestion_choice(moved.as_ref(), 1),
            Some(SuggestionChoice { query_id: "q1".into(), index: 1, url: search().url })
        );
        assert_eq!(suggestion_choice(moved.as_ref(), 2), None);
    }

    #[test]
    fn once_the_new_rows_arrive_they_can_be_chosen_again_and_only_they() {
        let o = typed(vec![
            Step::Text("q1", "you"),
            Step::Rows("q1", vec![youtube(), search()]),
            Step::Text("q2", "your"),
            Step::Rows("q2", vec![your_dictionary()]),
        ]);
        assert_eq!(
            suggestion_choice(o.as_ref(), 0),
            Some(SuggestionChoice { query_id: "q2".into(), index: 0, url: your_dictionary().url })
        );
        assert_eq!(suggestion_choice(o.as_ref(), 1), None);
    }

    #[test]
    fn another_fields_query_starts_without_the_address_fields_rows() {
        let address = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube()])]);
        let search = start_query(address.as_ref(), "q2", "your", SearchOwner::Search, None);
        assert!(search.items.is_empty());
        assert_eq!(search.items_query_id, None);
    }

    #[test]
    fn the_completion_follows_only_the_text_its_query_was_for() {
        let o = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube(), search()])]);
        assert_eq!(inline_completion(o.as_ref(), "you", false), "tube.com");
        assert_eq!(inline_completion(o.as_ref(), "you", true), "");
        assert_eq!(inline_completion(o.as_ref(), "yo", false), "");
        let pending = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube()]), Step::Text("q2", "yout")]);
        assert_eq!(inline_completion(pending.as_ref(), "yout", false), "");
        let plain = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![search()])]);
        assert_eq!(inline_completion(plain.as_ref(), "you", false), "");
    }

    #[test]
    fn return_leaves_the_text_to_chromium_unless_search_is_preferred() {
        let o = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube(), search()])]);
        assert_eq!(address_enter(o.as_ref(), "you", false), AddressEnter::Enter { query_id: Some("q1".into()) });
        assert_eq!(
            address_enter(o.as_ref(), "you", true),
            AddressEnter::Open(SuggestionChoice { query_id: "q1".into(), index: 1, url: search().url })
        );
        assert_eq!(address_enter(o.as_ref(), "https://you", true), AddressEnter::Enter { query_id: Some("q1".into()) });
        assert_eq!(address_enter(None, "you", true), AddressEnter::Enter { query_id: None });
        let no_search = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube()])]);
        assert_eq!(address_enter(no_search.as_ref(), "you", true), AddressEnter::Enter { query_id: Some("q1".into()) });
    }

    #[test]
    fn a_scheme_is_letters_then_letters_digits_or_plus_dot_dash() {
        assert!(typed_scheme("https://a"));
        assert!(typed_scheme("chrome-extension://x"));
        assert!(!typed_scheme("1http://a"));
        assert!(!typed_scheme("example.com/a://b c"));
        assert!(!typed_scheme("example.com"));
    }

    #[test]
    fn the_default_row_shows_lit_until_another_is_chosen() {
        let o = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube(), search()])]);
        assert!(row_highlighted(o.as_ref(), 0, true, false));
        assert!(!row_highlighted(o.as_ref(), 1, false, false));
        let moved = move_selection(o.as_ref(), 1);
        assert!(!row_highlighted(moved.as_ref(), 0, true, false));
        assert!(row_highlighted(moved.as_ref(), 1, false, false));
        let pending = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube()]), Step::Text("q2", "yout")]);
        assert!(row_highlighted(pending.as_ref(), 0, true, false));
        assert!(!row_highlighted(pending.as_ref(), 0, true, true));
    }

    fn searched(steps: Vec<Step>) -> Option<Omnibox> {
        let mut omnibox: Option<Omnibox> = None;
        for step in steps {
            omnibox = match step {
                Step::Text(id, text) => Some(start_query(omnibox.as_ref(), id, text, SearchOwner::Search, None)),
                Step::Rows(id, rows) => accept_results(omnibox.as_ref(), id, rows).or(omnibox),
            };
        }
        omnibox
    }

    #[test]
    fn a_search_field_shows_only_its_own_query_for_this_text() {
        let o = searched(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube(), search()])]);
        let rows = search_rows(o.as_ref(), "you");
        assert_eq!(rows.items.len(), 2);
        assert_eq!((rows.pending, rows.chosen), (false, 0));
        assert!(search_rows(o.as_ref(), "yo").items.is_empty());
        let address = typed(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube()])]);
        assert!(search_rows(address.as_ref(), "you").items.is_empty());
    }

    #[test]
    fn older_rows_keep_their_highlight_until_they_grey() {
        let o = searched(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube(), search()]), Step::Text("q2", "yout")]);
        let rows = search_rows(o.as_ref(), "yout");
        assert!(rows.pending);
        assert_eq!(rows.chosen, -1);
        assert_eq!(rows.selected(false), 0);
        assert_eq!(rows.selected(true), -1);
        let moved =
            move_selection(searched(vec![Step::Text("q1", "you"), Step::Rows("q1", vec![youtube(), search()])]).as_ref(), 1);
        assert_eq!(search_rows(moved.as_ref(), "you").chosen, 1);
    }

    #[test]
    fn a_rows_detail_says_what_choosing_it_does() {
        let switch = OpenPageReturn::Switch;
        assert_eq!(suggestion_detail(&search(), "search.test", switch).as_deref(), Some("Search"));
        assert_eq!(suggestion_detail(&youtube(), "youtube.com", switch).as_deref(), Some("youtube.com"));
        let tab = Suggestion { kind: SuggestionKind::Tab, ..youtube() };
        assert_eq!(suggestion_detail(&tab, "", switch).as_deref(), Some("Switch to tab"));
        assert_eq!(suggestion_detail(&tab, "", OpenPageReturn::Open).as_deref(), Some("Open in a tab"));
        assert_eq!(suggestion_detail(&row(""), "", switch), None);
    }

    #[test]
    fn return_and_command_return_do_the_two_things_an_open_page_offers() {
        use OpenPageReturn::{Open, Switch};
        assert_eq!([open_page_action(Switch, false), open_page_action(Switch, true)], ["Switch to tab", "Open again"]);
        assert_eq!([open_page_action(Open, false), open_page_action(Open, true)], ["Open again", "Switch to tab"]);
    }
}
