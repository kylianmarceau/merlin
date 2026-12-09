//! The address field's suggestions (`state/omnibox.ts`): which rows answer
//! which query, and what choosing one opens.

use merlin_protocol::Suggestion;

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

#[cfg(test)]
mod tests {
    use super::*;
    use merlin_protocol::SuggestionKind;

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
}
