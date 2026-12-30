//! What the address field asks of the window (`state/actions.ts`'s
//! suggest, stopSuggesting, moveSuggestion, openSuggestion and
//! submitAddress): Chromium's address-bar engine suggests as the person
//! types, and opens what they choose.

use gpui::Context;
use merlin_protocol::{Call, SuggestionKind};
use merlin_state::omnibox::{
    AddressEnter, SearchOwner, address_enter, address_url, current_suggestions, move_selection, opens_again, start_query,
    suggestion_choice,
};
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

    /// Where typed text or a suggestion goes in the active tab when it shows
    /// WebKit: true when WebKit loaded it, false when Chromium should (the
    /// tab then leaves WebKit). `url` is `None` when only Chromium can tell.
    pub(crate) fn webkit_takes(&mut self, url: Option<&str>, new_tab: bool, cx: &mut Context<Self>) -> bool {
        let Some(tab_id) = self.active_tab().map(|t| t.id.clone()) else { return false };
        !new_tab && crate::webkit::navigate(self, &tab_id, url, cx)
    }

    /// Opens row `index` of the latest query's rows. A greyed row, from an
    /// older query, opens nothing. Chromium is sent the row's query, index
    /// and address, and opens it only if its list still has that match there.
    ///
    /// `command`: with Command held, which does the other thing with a page
    /// that is open in a tab (`opens_again`).
    pub fn open_suggestion(&mut self, index: usize, new_tab: bool, command: bool, cx: &mut Context<Self>) -> bool {
        let again = opens_again(crate::prefs::get(cx).open_page_return, command);
        let open_in_tab =
            current_suggestions(self.state().omnibox.as_ref()).get(index).is_some_and(|row| row.kind == SuggestionKind::Tab);
        let Some(choice) = suggestion_choice(self.state().omnibox.as_ref(), index) else {
            return false;
        };
        self.update_state(cx, |state| state.omnibox = None);
        let switches = open_in_tab && !again;
        if !switches && self.webkit_takes(Some(&choice.url), new_tab, cx) {
            return true;
        }
        self.run(Call::OmniboxOpen { query_id: choice.query_id, index: choice.index as i64, url: choice.url, new_tab, again }, cx)
    }

    /// Return in the address field, with the completion it showed. `command`
    /// as for `open_suggestion`.
    pub fn submit_address(&mut self, text: String, new_tab: bool, command: bool, cx: &mut Context<Self>) -> bool {
        let again = opens_again(crate::prefs::get(cx).open_page_return, command);
        let omnibox = self.state().omnibox.clone();
        self.update_state(cx, |state| state.omnibox = None);
        let prefer_search = crate::prefs::get(cx).search_preference == SearchPreference::Search;
        match address_enter(omnibox.as_ref(), &text, prefer_search) {
            AddressEnter::Open(choice) => self.run(
                Call::OmniboxOpen { query_id: choice.query_id, index: choice.index as i64, url: choice.url, new_tab, again },
                cx,
            ),
            AddressEnter::Enter { query_id } => {
                // Enter takes the default suggestion, as Chromium does;
                // without one only Chromium knows.
                let top = current_suggestions(omnibox.as_ref()).first().filter(|top| top.default);
                let switches = !again && top.is_some_and(|top| top.kind == SuggestionKind::Tab);
                let url = top.map(|top| top.url.clone()).or_else(|| address_url(&text).map(str::to_owned));
                if !switches && self.webkit_takes(url.as_deref(), new_tab, cx) {
                    return true;
                }
                self.run(Call::OmniboxEnter { query_id, text, new_tab, again }, cx)
            }
        }
    }
}
