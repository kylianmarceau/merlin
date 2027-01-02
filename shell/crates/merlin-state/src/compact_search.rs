//! What is typed into the field that opens a compact window from any app,
//! and Chromium's suggestions for it. The same rules as a new tab's field.

use merlin_protocol::{Suggestion, SuggestionKind};

use crate::format::display_host;
use crate::omnibox::{
    Omnibox, SearchOwner, accept_results, answered, inline_completion, move_selection, search_rows, start_query,
};

#[derive(Clone, Debug, Default)]
pub struct CompactSearch {
    typed: String,
    /// The last edit deleted something, or turned a completion down.
    deleting: bool,
    omnibox: Option<Omnibox>,
    asked: u64,
}

/// What to ask Chromium for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub query_id: String,
    pub text: String,
    pub prevent_inline: bool,
}

impl CompactSearch {
    /// Takes in the field's text and says what to ask for. Empty text ends
    /// the suggestions.
    pub fn typed(&mut self, text: &str) -> Ask {
        // The same text again is a completion turned down.
        self.deleting = text.len() < self.typed.len() || text == self.typed;
        self.typed = text.to_owned();
        self.asked += 1;
        let query_id = format!("compact-{}", self.asked);
        let text = if text.trim().is_empty() { String::new() } else { text.to_owned() };
        self.omnibox =
            (!text.is_empty()).then(|| start_query(self.omnibox.as_ref(), &query_id, &text, SearchOwner::Search, None));
        Ask { query_id, text, prevent_inline: self.deleting }
    }

    /// Chromium's answer; an older question's changes nothing.
    pub fn answer(&mut self, query_id: &str, mut items: Vec<Suggestion>) -> bool {
        // A page that is open in a tab opens here all the same.
        for item in items.iter_mut().filter(|item| item.kind == SuggestionKind::Tab) {
            item.kind = SuggestionKind::Url;
            item.detail = display_host(&item.url);
        }
        let next = accept_results(self.omnibox.as_ref(), query_id, items);
        let changed = next.is_some();
        self.omnibox = next.or(self.omnibox.take());
        changed
    }

    /// Moves the highlight; false when there is nowhere to move it.
    pub fn step(&mut self, by: isize) -> bool {
        let next = move_selection(self.omnibox.as_ref(), by);
        let moved = next.is_some();
        self.omnibox = next.or(self.omnibox.take());
        moved
    }

    pub fn omnibox(&self) -> Option<&Omnibox> {
        self.omnibox.as_ref()
    }

    pub fn text(&self) -> &str {
        &self.typed
    }

    /// The rest of the address Return would open, once it is known.
    pub fn completion(&self) -> Option<&str> {
        let omnibox = self.omnibox.as_ref();
        answered(omnibox).then(|| inline_completion(omnibox.filter(|o| o.selected <= 0), &self.typed, self.deleting))
    }

    /// What Return opens: the row chosen, or what was typed with the
    /// `completion` the field shows after it.
    pub fn enter(&self, completion: &str) -> Option<String> {
        let rows = search_rows(self.omnibox.as_ref(), &self.typed);
        let chosen = usize::try_from(rows.chosen).ok().and_then(|index| rows.items.get(index));
        match chosen {
            Some(item) => Some(item.url.clone()),
            None => Some(format!("{}{completion}", self.typed)).filter(|text| !text.trim().is_empty()),
        }
    }

    /// What to call `address` until its page is there: its row's title, or
    /// what was typed.
    pub fn called(&self, address: &str) -> String {
        let rows = search_rows(self.omnibox.as_ref(), &self.typed);
        let row = rows.items.iter().find(|item| item.url == address && !item.title.is_empty());
        row.map_or_else(|| self.typed.trim().to_owned(), |item| item.title.clone())
    }

    /// The address of row `index`, unless it answers something older.
    pub fn row(&self, index: usize) -> Option<String> {
        let rows = search_rows(self.omnibox.as_ref(), &self.typed);
        rows.items.get(index).filter(|_| !rows.pending).map(|item| item.url.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(url: &str, completion: &str, default: bool) -> Suggestion {
        Suggestion {
            kind: SuggestionKind::Url,
            title: String::new(),
            detail: String::new(),
            url: url.into(),
            completion: completion.into(),
            default,
        }
    }

    #[test]
    fn return_opens_the_row_or_the_text() {
        let mut search = CompactSearch::default();
        assert_eq!(search.enter(""), None);
        let ask = search.typed("tid");
        assert_eq!(ask, Ask { query_id: "compact-1".into(), text: "tid".into(), prevent_inline: false });
        // Before Chromium has answered it is what was typed.
        assert_eq!(search.enter("").as_deref(), Some("tid"));
        assert!(search.answer(
            "compact-1",
            vec![page("https://tides.example/", "es.example", true), page("https://b.example/", "", false)]
        ));
        assert_eq!(search.completion(), Some("es.example"));
        assert_eq!(search.enter("es.example").as_deref(), Some("https://tides.example/"));
        assert!(search.step(1));
        assert_eq!(search.enter("").as_deref(), Some("https://b.example/"));
        assert_eq!(search.completion(), Some(""));
    }

    #[test]
    fn the_window_is_called_what_was_opened_until_its_page_says() {
        let mut search = CompactSearch::default();
        search.typed("tides ");
        let row = Suggestion { title: "Tide tables".into(), ..page("https://tides.example/", "", false) };
        search.answer("compact-1", vec![row, page("https://b.example/", "", false)]);
        assert_eq!(search.called("https://tides.example/"), "Tide tables");
        assert_eq!(search.called("https://b.example/"), "tides");
    }

    #[test]
    fn an_open_page_is_offered_as_any_other() {
        let mut search = CompactSearch::default();
        search.typed("b");
        let open = Suggestion { kind: SuggestionKind::Tab, detail: "Switch".into(), ..page("https://b.example/x", "", false) };
        search.answer("compact-1", vec![open]);
        let item = &search.omnibox().unwrap().items[0];
        assert_eq!((item.kind, item.detail.as_str()), (SuggestionKind::Url, "b.example"));
    }

    #[test]
    fn an_older_answer_is_left_out() {
        let mut search = CompactSearch::default();
        search.typed("t");
        search.typed("ti");
        assert!(!search.answer("compact-1", vec![page("https://t.example/", "", true)]));
        assert!(search.answer("compact-2", vec![page("https://ti.example/", "", true)]));
        // Its rows stay, but can't be chosen, until the next answer.
        search.typed("tid");
        assert_eq!(search.omnibox().map(|o| o.items.len()), Some(1));
        assert_eq!(search.row(0), None);
        assert_eq!(search.enter("").as_deref(), Some("tid"));
        assert_eq!(search.completion(), None);
    }

    #[test]
    fn deleting_never_completes_and_empty_text_ends_it() {
        let mut search = CompactSearch::default();
        search.typed("tid");
        assert!(search.typed("ti").prevent_inline);
        assert!(search.typed("ti").prevent_inline);
        let ask = search.typed("  ");
        assert_eq!(ask.text, "");
        assert!(search.omnibox().is_none());
        assert_eq!(search.enter(""), None);
    }
}
