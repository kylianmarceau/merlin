//! What the address field asks of the window (`state/actions.ts`'s
//! suggest, stopSuggesting, moveSuggestion, openSuggestion and
//! submitAddress): Chromium's address-bar engine suggests as the person
//! types, and opens what they choose.

use gpui::Context;
use merlin_protocol::Call;
use merlin_state::omnibox::{AddressEnter, SearchOwner, address_enter, move_selection, start_query, suggestion_choice};
use merlin_state::prefs::SearchPreference;

use crate::model::WindowModel;

impl WindowModel {
    /// Asks Chromium for suggestions for `text`; `prevent_inline` while
    /// deleting, so the completion doesn't fill back in what was removed.
    pub fn suggest(&mut self, text: &str, prevent_inline: bool, owner: SearchOwner, dark: Option<bool>, cx: &mut Context<Self>) {
        if text.trim().is_empty() {
            self.stop_suggesting(cx);
            return;
        }
        self.query_counter += 1;
        let query_id = format!("q{}", self.query_counter);
        let next = start_query(self.state().omnibox.as_ref(), &query_id, text, owner, dark);
        self.update_state(cx, |state| state.omnibox = Some(next));
        self.run(Call::OmniboxQuery { query_id, text: text.into(), prevent_inline }, cx);
    }

    pub fn stop_suggesting(&mut self, cx: &mut Context<Self>) {
        if self.state().omnibox.is_none() {
            return;
        }
        self.update_state(cx, |state| state.omnibox = None);
        // Nothing to tell anyone if Chromium had already stopped.
        let _ = self.engine().call(&Call::OmniboxStop {});
    }

    pub fn move_suggestion(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(next) = move_selection(self.state().omnibox.as_ref(), delta) {
            self.update_state(cx, |state| state.omnibox = Some(next));
        }
    }

    /// Opens row `index` of the latest query's rows. A greyed row, from an
    /// older query, opens nothing. Chromium is sent the row's query, index
    /// and address, and opens it only if its list still has that match there.
    pub fn open_suggestion(&mut self, index: usize, new_tab: bool, cx: &mut Context<Self>) -> bool {
        let Some(choice) = suggestion_choice(self.state().omnibox.as_ref(), index) else {
            return false;
        };
        self.update_state(cx, |state| state.omnibox = None);
        self.run(Call::OmniboxOpen { query_id: choice.query_id, index: choice.index as i64, url: choice.url, new_tab }, cx)
    }

    /// Return in the address field, with the completion it showed.
    pub fn submit_address(&mut self, text: String, new_tab: bool, cx: &mut Context<Self>) -> bool {
        let omnibox = self.state().omnibox.clone();
        self.update_state(cx, |state| state.omnibox = None);
        let prefer_search = crate::prefs::get(cx).search_preference == SearchPreference::Search;
        match address_enter(omnibox.as_ref(), &text, prefer_search) {
            AddressEnter::Open(choice) => self
                .run(Call::OmniboxOpen { query_id: choice.query_id, index: choice.index as i64, url: choice.url, new_tab }, cx),
            AddressEnter::Enter { query_id } => self.run(Call::OmniboxEnter { query_id, text, new_tab }, cx),
        }
    }
}
