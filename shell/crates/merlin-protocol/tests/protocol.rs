//! `packages/engine/src/protocol.test.ts` (at the `rn-shell-final` tag), case for case.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use merlin_protocol::calls::{Call, Request};
use merlin_protocol::client::{EngineClient, Transport};
use merlin_protocol::validate::{Answer, ProtocolError, parse_engine_event, parse_snapshot};
use merlin_protocol::{EngineEvent, Snapshot};
use serde_json::{Value, json};

fn snapshot(revision: u32) -> Value {
    json!({ "session": "session-one", "windowId": "window-one", "revision": revision, "private": false,
        "tabs": [], "activeTabId": null, "downloads": [], "prompt": null,
        "appearance": { "mode": "system", "accent": "ocean", "reduceMotion": false },
        "modal": { "mode": "Normal", "pending": "", "message": "" } })
}

fn with(mut base: Value, extra: Value) -> Value {
    for (key, value) in extra.as_object().unwrap() {
        base[key] = value.clone();
    }
    base
}

fn tab(id: &str) -> Value {
    json!({ "id": id, "title": id, "url": "https://example.com/", "loading": false, "pinned": false,
        "audible": false, "canGoBack": false, "canGoForward": false })
}

fn valid(value: Value) -> Result<Snapshot, ProtocolError> {
    parse_snapshot(value, "window-one")
}

#[test]
fn rejects_a_snapshot_for_another_window() {
    assert!(parse_snapshot(snapshot(1), "window-two").is_err());
}

#[test]
fn rejects_an_active_tab_absent_from_the_authoritative_tab_list() {
    assert!(valid(with(snapshot(1), json!({ "activeTabId": "stale" }))).is_err());
}

#[test]
fn a_page_in_fullscreen_is_a_flag_nothing_else() {
    assert_eq!(valid(with(snapshot(1), json!({ "fullscreen": true }))).unwrap().fullscreen, Some(true));
    assert!(valid(with(snapshot(1), json!({ "fullscreen": "yes" }))).is_err());
}

#[test]
fn a_tabs_security_is_one_of_the_shared_states_and_its_display_text_is_a_string() {
    let one = |extra: Value| valid(with(snapshot(1), json!({ "tabs": [with(tab("t"), extra)] })));
    let tab = one(json!({ "security": "dangerous", "displayUrl": "evil.test", "displayHost": "evil.test" })).unwrap();
    assert_eq!(tab.tabs[0].security.map(|s| s.as_str()), Some("dangerous"));
    assert_eq!(one(json!({})).unwrap().tabs[0].security, None);
    assert!(one(json!({ "security": "locked" })).is_err());
    assert!(one(json!({ "displayUrl": 7 })).is_err());
    // A null where a string belongs is no string.
    assert!(one(json!({ "displayHost": null })).unwrap().tabs[0].display_host.is_none());
}

#[test]
fn rejects_malformed_prompts_rather_than_rendering_unsafe_actions() {
    assert!(valid(with(snapshot(1), json!({ "prompt": { "id": "p", "actions": [] } }))).is_err());
}

#[derive(Default)]
struct Recorder {
    calls: RefCell<Vec<(String, String, String)>>,
    answer: RefCell<String>,
}

impl Transport for Recorder {
    fn call(&self, window: &str, method: &str, args: &str) -> Result<String, ProtocolError> {
        self.calls.borrow_mut().push((window.into(), method.into(), args.into()));
        Ok(self.answer.borrow().clone())
    }
}

fn client(answer: &str) -> (EngineClient<Rc<Recorder>>, Rc<Recorder>) {
    let recorder = Rc::new(Recorder { answer: RefCell::new(answer.into()), ..Default::default() });
    (EngineClient::new("window-one", recorder.clone()), recorder)
}

#[test]
fn routes_requests_to_the_owning_native_window_and_propagates_rejection() {
    let (client, recorder) = client(r#"{"ok":false,"error":"Tab closed"}"#);
    let error = client.call(&Call::TabsClose { tab_id: "gone".into() }).unwrap_err();
    assert_eq!(error.0, "Tab closed");
    assert_eq!(recorder.calls.borrow().as_slice(), [("window-one".into(), "tabs.close".into(), r#"{"tabId":"gone"}"#.into())]);
}

#[test]
fn direct_deliveries_match_tagged_events_including_partial_tab_updates() {
    let rows = vec![with(tab("t"), json!({"title": "Snow ☃ and \"rain\""}))];
    let full = with(snapshot(42), json!({"tabs":rows,"activeTabId":"t"}));
    let partial = with(
        full.clone(),
        json!({
            "tabUpdate":{"count":32,"indices":[7],"baseRevision":41}
        }),
    );
    for data in [full, partial] {
        for raw in [
            format!(r#"{{"snapshot":{data},"type":"snapshot"}}"#),
            format!(r#"{{"type":"snapshot","snapshot":{data}}}"#),
            format!(r#" {{ "type": "snapshot", "extra": 1, "snapshot": {data} }}"#),
        ] {
            assert_eq!(EngineEvent::from_browser_json(&raw).unwrap(), serde_json::from_str::<EngineEvent>(&raw).unwrap());
        }
    }
}

#[test]
fn a_snapshot_key_is_not_a_type_tag() {
    let data = snapshot(1);
    for raw in [
        format!(r#"{{"snapshot":{data}}}"#),
        format!(r#"{{"snapshot":{data},"type":"bogus"}}"#),
        format!(r#"{{"snapshot":{data},"type":"snapshot","type":"snapshot"}}"#),
        r#"{"type":"snapshot","snapshot":{"windowId":"window-one"}}"#.into(),
    ] {
        assert!(EngineEvent::from_browser_json(&raw).is_err());
    }
    let raw = format!(r#"{{"snapshot":{data},"type":"address.focus","windowId":"two"}}"#);
    assert_eq!(EngineEvent::from_browser_json(&raw).unwrap(), EngineEvent::AddressFocus { window_id: "two".into() });
}

#[test]
fn tab_ranges_are_negotiated_and_single_edits_keep_their_original_shape() {
    let request = Call::WindowSnapshot { tab_updates: true, tab_splices: true, tab_ranges: true };
    assert_eq!(
        serde_json::to_value(request).unwrap(),
        json!({"method":"window.snapshot","args":{"tabUpdates":true,"tabSplices":true,"tabRanges":true}})
    );
    for (wire, following) in
        [(json!({"index":2,"id":"b"}), vec![]), (json!({"index":2,"id":"b","following":["c","d"]}), vec!["c", "d"])]
    {
        let splice: merlin_protocol::TabSplice = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(splice.following, following);
        assert_eq!(serde_json::to_value(splice).unwrap(), wire);
    }
}

#[test]
fn direct_window_replies_keep_validation_and_engine_errors() {
    let read = |response: Value| {
        let (client, _) = client(&response.to_string());
        client.call(&Call::WindowSnapshot { tab_updates: true, tab_splices: true, tab_ranges: true })
    };
    let good = snapshot(1);
    assert_eq!(read(json!({"ok":true,"value":good})), Ok(Answer::Snapshot(Box::new(valid(good.clone()).unwrap()))));
    for bad in [
        json!({"windowId":"other"}),
        json!({"activeTabId":"missing"}),
        json!({"tabs":[tab("t"),tab("t")]}),
        json!({"tabUpdate":{"baseRevision":0,"count":3,"indices":[]}}),
    ] {
        let value = with(good.clone(), bad);
        assert_eq!(read(json!({"ok":true,"value":value})).unwrap_err(), valid(value).unwrap_err());
    }
    assert_eq!(read(json!({"ok":false,"error":"Closed","value":good})).unwrap_err().0, "Closed");
    assert_eq!(read(json!({"ok":true})).unwrap_err().0, "Missing engine response value");
    assert_eq!(merlin_protocol::validate::decode_reply(r#"{"ok":true,"value":null}"#).unwrap(), Value::Null);
}

#[test]
fn malformed_native_events_cannot_bypass_snapshot_validation() {
    assert!(parse_engine_event(r#"{"type":"snapshot","snapshot":{"windowId":"window-one"}}"#).is_err());
    assert!(parse_engine_event(r#"{"type":"tabs.delete","windowId":"window-one"}"#).is_err());
    assert_eq!(
        parse_engine_event(r#"{"type":"address.revert","windowId":"window-one"}"#).unwrap(),
        EngineEvent::AddressRevert { window_id: "window-one".into() }
    );
}

#[test]
fn command_results_and_hint_geometry_are_validated_before_rendering() {
    let modal = |extra: Value| {
        let s = snapshot(1);
        let modal = with(s["modal"].clone(), extra);
        valid(with(s, json!({ "modal": modal })))
    };
    // JSON has no Infinity; a number too large for a double is the nearest thing.
    assert!(parse_engine_event(r#"{"type":"snapshot","snapshot":{"session":"s","windowId":"w","revision":1,"private":false,"tabs":[],"activeTabId":null,"downloads":[],"prompt":null,"appearance":{"mode":"system","accent":"ocean","reduceMotion":false},"modal":{"mode":"","pending":"","message":"","hints":[{"label":"a","x":1e999,"y":0}]}}}"#).is_err());
    assert!(
        modal(json!({ "palette": { "visible": true, "prompt": "", "placeholder": "", "text": "",
        "selected": 4, "error": "", "status": "", "rows": [] } }))
        .is_err()
    );
}

fn reply(request_id: &str, ok: bool, value: Value, error: Option<&str>) -> EngineEvent {
    EngineEvent::Reply {
        window_id: "window-one".into(),
        request_id: request_id.into(),
        ok,
        value: Some(value),
        error: error.map(Into::into),
    }
}

type Outcome = Rc<RefCell<Option<Result<Answer, ProtocolError>>>>;

fn request(client: &EngineClient<Rc<Recorder>>, request: Request, timeout: Duration) -> (String, Outcome) {
    let outcome: Outcome = Rc::default();
    let sink = outcome.clone();
    let id = client.request(&request, timeout, Instant::now(), Box::new(move |result| *sink.borrow_mut() = Some(result)));
    (id, outcome)
}

#[test]
fn requests_resolve_from_the_matching_reply_and_release_their_subscription() {
    let (client, recorder) = client(r#"{"ok":true,"value":null}"#);
    let (id, outcome) =
        request(&client, Request::HistorySearch { text: "ex".into(), before: None, until: None }, Duration::from_secs(30));
    let args: Value = serde_json::from_str(&recorder.calls.borrow()[0].2).unwrap();
    assert_eq!(recorder.calls.borrow()[0].1, "history.search");
    assert_eq!(args["requestId"], json!(id));
    assert!(client.receive(&reply(
        &id,
        true,
        json!({ "items": [{ "url": "https://example.com/", "title": "Example",
        "domain": "example.com", "time": 1 }], "done": true }),
        None
    )));
    let Some(Ok(Answer::History(page))) = outcome.borrow_mut().take() else { panic!("no history") };
    assert_eq!(page.items[0].title, "Example");
    assert_eq!(client.pending(), 0);
}

#[test]
fn a_reply_for_another_request_or_window_does_not_settle_a_request() {
    let (client, _) = client(r#"{"ok":true,"value":null}"#);
    let (_, outcome) = request(&client, Request::BookmarksRemove { id: "1".into() }, Duration::from_millis(30));
    client.receive(&EngineEvent::Reply {
        window_id: "window-two".into(),
        request_id: "other".into(),
        ok: true,
        value: None,
        error: None,
    });
    client.receive(&reply("other", true, Value::Null, None));
    assert!(outcome.borrow().is_none());
    client.expire(Instant::now() + Duration::from_millis(31));
    let Some(Err(error)) = outcome.borrow_mut().take() else { panic!("not expired") };
    assert!(error.0.contains("did not answer"));
}

#[test]
fn request_failures_and_malformed_replies_reject() {
    let (failing, _) = client(r#"{"ok":true,"value":null}"#);
    let (id, outcome) = request(&failing, Request::BookmarksRemove { id: "1".into() }, Duration::from_secs(30));
    failing.receive(&reply(&id, false, Value::Null, Some("This bookmark cannot be removed")));
    let Some(Err(error)) = outcome.borrow_mut().take() else { panic!() };
    assert!(error.0.contains("cannot be removed"));

    let (malformed, _) = client(r#"{"ok":true,"value":null}"#);
    let (id, outcome) = request(&malformed, Request::ExtensionsList {}, Duration::from_secs(30));
    malformed.receive(&reply(&id, true, json!([{ "id": 3 }]), None));
    let Some(Err(error)) = outcome.borrow_mut().take() else { panic!() };
    assert!(error.0.contains("Invalid extensions"));

    let (refused, _) = client(r#"{"ok":false,"error":"Unsupported engine request"}"#);
    let (_, outcome) = request(&refused, Request::ExtensionsList {}, Duration::from_secs(30));
    let Some(Err(error)) = outcome.borrow_mut().take() else { panic!() };
    assert!(error.0.contains("Unsupported"));
}

#[test]
fn ordinary_subscribers_never_see_request_replies() {
    let (client, _) = client("");
    assert!(client.receive(&reply("r1", true, Value::Null, None)));
    assert!(!client.receive(&EngineEvent::PanelOpen {
        window_id: "window-one".into(),
        panel: merlin_protocol::vocabulary::Panel::parse("history").unwrap(),
    }));
}

#[test]
fn panel_events_name_only_known_panels() {
    let event = parse_engine_event(r#"{"type":"panel.open","windowId":"window-one","panel":"bookmarks"}"#).unwrap();
    assert!(matches!(event, EngineEvent::PanelOpen { panel, .. } if panel.as_str() == "bookmarks"));
    assert!(parse_engine_event(r#"{"type":"panel.open","windowId":"window-one","panel":"chrome-settings"}"#).is_err());
    // Merlin has one profile, so there is no profiles panel.
    assert!(parse_engine_event(r#"{"type":"panel.open","windowId":"window-one","panel":"profiles"}"#).is_err());
}

#[test]
fn split_views_must_name_open_tabs_including_the_active_one() {
    let s = with(snapshot(1), json!({ "tabs": [tab("a"), tab("b"), tab("c")], "activeTabId": "a" }));
    let split =
        |tabs: Value, layout: &str| valid(with(s.clone(), json!({ "split": { "tabs": tabs, "layout": layout, "ratio": 0.5 } })));
    assert!(split(json!(["a", "b"]), "sideBySide").is_ok());
    assert!(split(json!(["a", "gone"]), "sideBySide").is_err());
    assert!(split(json!(["b", "c"]), "stacked").is_err());
    assert!(split(json!(["a", "b"]), "diagonal").is_err());
}

#[test]
fn pop_up_windows_and_extension_popups_are_described_exactly() {
    assert!(valid(with(snapshot(1), json!({ "kind": "popup" }))).unwrap().is_popup());
    assert!(valid(with(snapshot(1), json!({ "kind": "devtools" }))).is_err());
    let popup = json!({ "extensionId": "abc", "name": "Notes", "width": 320, "height": 240, "ready": false });
    let parsed = valid(with(snapshot(1), json!({ "extensionPopup": popup }))).unwrap();
    assert_eq!(parsed.extension_popup.unwrap().width, 320.0);
    assert!(valid(with(snapshot(1), json!({ "extensionPopup": with(popup, json!({ "width": -1 })) }))).is_err());
}

#[test]
fn prompts_name_only_known_places_security_and_protection_states() {
    let prompt = json!({ "id": "p", "kind": "alert", "origin": "example.com", "title": "About this site",
        "message": "", "anchor": "site", "security": "secure", "protection": "notReady",
        "actions": [{ "id": "done", "label": "Done", "emphasis": "primary" }] });
    let one = |extra: Value| valid(with(snapshot(1), json!({ "prompt": with(prompt.clone(), extra) })));
    let parsed = one(json!({})).unwrap().prompt.unwrap();
    assert_eq!(parsed.anchor, Some(merlin_protocol::PromptAnchor::Site));
    assert_eq!(parsed.protection.map(|p| p.as_str()), Some("notReady"));
    assert!(one(json!({ "anchor": "toolbar" })).is_err());
    assert!(one(json!({ "security": "fine" })).is_err());
    assert!(one(json!({ "protection": "blocked" })).is_err());
}

#[test]
fn address_suggestions_are_validated_before_they_render() {
    let item = json!({ "kind": "search", "title": "cats", "detail": "", "url": "https://search/?q=cats",
        "completion": "", "default": true });
    let event = json!({ "type": "omnibox.results", "windowId": "window-one", "queryId": "q1", "items": [item] });
    assert!(matches!(parse_engine_event(&event.to_string()).unwrap(), EngineEvent::OmniboxResults { .. }));
    let bad = with(event, json!({ "items": [with(item, json!({ "kind": "script" }))] }));
    assert!(parse_engine_event(&bad.to_string()).is_err());
}

#[test]
fn control_t_requires_an_explicit_live_boolean() {
    let get = |value: Value| {
        let (client, _) = client(&json!({ "ok": true, "value": value }).to_string());
        client.call(&Call::ModalCanStartControlT {})
    };
    for allowed in [false, true] {
        assert_eq!(get(json!(allowed)), Ok(Answer::CanStartControlT(allowed)));
    }
    for value in [Value::Null, json!(1), json!("true"), json!({})] {
        assert!(get(value).is_err());
    }
}

#[test]
fn icons_must_be_png_data_urls() {
    let get = |value: Value| {
        let (client, _) = client(&json!({ "ok": true, "value": value }).to_string());
        client.call(&Call::FaviconsGet { tab_id: "t".into() })
    };
    let Ok(Answer::Favicon(Some(icon))) = get(json!({ "key": "1", "url": "data:image/png;base64,AA==" })) else { panic!() };
    assert_eq!(icon.key, "1");
    assert_eq!(get(Value::Null), Ok(Answer::Favicon(None)));
    assert!(get(json!({ "key": "1", "url": "https://tracker.example/icon.png" })).is_err());
}

#[test]
fn tab_layout_message_tone_and_next_key_hints_are_validated() {
    let modal = |extra: Value| {
        let s = snapshot(1);
        let modal = with(s["modal"].clone(), extra);
        valid(with(s, json!({ "modal": modal })))
    };
    let parsed = modal(json!({ "tabLayout": "top", "messageIsError": true,
        "whichKey": [{ "keys": "gt", "description": "Next tab" }] }))
    .unwrap();
    assert_eq!(parsed.modal.tab_layout, Some(merlin_protocol::TabLayout::Top));
    assert_eq!(parsed.modal.which_key.unwrap()[0].keys, "gt");
    assert!(modal(json!({ "tabLayout": "bottom" })).is_err());
    assert!(modal(json!({ "messageIsError": "yes" })).is_err());
    assert!(modal(json!({ "whichKey": [{ "keys": "g" }] })).is_err());
}

#[test]
fn the_ctrl_tab_switcher_names_tabs_of_this_window_and_a_card_among_them() {
    let s = with(snapshot(1), json!({ "tabs": [tab("1"), tab("2")], "activeTabId": "1" }));
    let switcher = json!({ "tabs": ["1", "2"], "selected": 1, "recent": true });
    let one = |value: Value| valid(with(s.clone(), json!({ "switcher": value })));
    assert_eq!(one(switcher.clone()).unwrap().switcher.unwrap().selected, 1.0);
    assert!(one(Value::Null).unwrap().switcher.is_none());
    assert!(one(with(switcher.clone(), json!({ "selected": 2 }))).is_err());
    assert!(one(with(switcher.clone(), json!({ "tabs": ["1", "9"] }))).is_err());
    assert!(one(with(switcher, json!({ "recent": "yes" }))).is_err());
}

#[test]
fn command_t_asks_for_the_new_tab_pop_up_as_a_panel() {
    let event = parse_engine_event(r#"{"type":"panel.open","windowId":"w","panel":"newTab"}"#).unwrap();
    assert!(matches!(event, EngineEvent::PanelOpen { panel, .. } if panel.as_str() == "newTab"));
}

#[test]
fn crashed_tabs_and_the_full_download_list_are_validated() {
    let one = |extra: Value| valid(with(snapshot(1), json!({ "tabs": [with(tab("1"), extra)] })));
    assert_eq!(one(json!({ "crashed": true })).unwrap().tabs[0].crashed, Some(true));
    assert!(one(json!({ "crashed": "yes" })).is_err());
    assert_eq!(one(json!({ "start": true })).unwrap().tabs[0].start, Some(true));
    assert!(one(json!({ "start": "yes" })).is_err());
    assert_eq!(one(json!({ "color": "#1E3A7A" })).unwrap().tabs[0].color.as_deref(), Some("#1E3A7A"));
    assert!(one(json!({ "color": "red" })).is_err());
    assert!(one(json!({ "color": "url(https://x.test/)" })).is_err());
    assert_eq!(one(json!({ "surface": "#0F0F0F" })).unwrap().tabs[0].surface.as_deref(), Some("#0F0F0F"));
    assert!(one(json!({ "surface": "black" })).is_err());

    let answer = |value: Value| {
        let (client, _) = client(r#"{"ok":true,"value":null}"#);
        let (id, outcome) = request(&client, Request::DownloadsList {}, Duration::from_secs(30));
        client.receive(&reply(&id, true, value, None));
        outcome.borrow_mut().take().unwrap()
    };
    let Ok(Answer::Downloads(list)) =
        answer(json!([{ "id": "1", "name": "a.zip", "received": 2, "total": 2, "state": "complete" }]))
    else {
        panic!()
    };
    assert_eq!(list.len(), 1);
    assert!(answer(json!([{ "id": "1", "name": "a.zip", "received": -1, "total": 2, "state": "complete" }])).is_err());
}

#[test]
fn tab_groups_are_validated_and_grouped_tabs_must_name_one_of_them() {
    let grouped = |id: &str, group: &str| with(tab(id), json!({ "group": group }));
    let group = json!({ "id": "g1", "title": "Research", "color": "blue", "collapsed": false });
    let s = with(snapshot(1), json!({ "tabs": [grouped("a", "g1"), tab("b")], "activeTabId": "a", "groups": [group] }));
    assert_eq!(valid(s.clone()).unwrap().groups.unwrap()[0].title, "Research");
    assert!(valid(with(s.clone(), json!({ "tabs": [grouped("a", "gone")] }))).is_err());
    assert!(valid(with(s.clone(), json!({ "groups": [with(group.clone(), json!({ "color": "mauve" }))] }))).is_err());
    assert!(valid(with(s, json!({ "groups": [group.clone(), group] }))).is_err());
    // Older engines send no groups at all.
    assert!(valid(with(snapshot(1), json!({ "tabs": [tab("a")], "activeTabId": "a" }))).is_ok());
}

#[test]
fn every_split_names_its_tabs_which_sit_together_in_twos_or_more() {
    let split = |id: &str, split: &str| with(tab(id), json!({ "split": split }));
    let s = with(snapshot(1), json!({ "tabs": [tab("a"), split("b", "s1"), split("c", "s1"), tab("d")], "activeTabId": "a" }));
    assert_eq!(valid(s.clone()).unwrap().tabs[1].split.as_deref(), Some("s1"));
    let error = valid(with(s.clone(), json!({ "tabs": [split("a", "s1"), tab("b")] }))).unwrap_err();
    assert!(error.0.contains("split"));
    let error = valid(with(s.clone(), json!({ "tabs": [split("a", "s1"), tab("b"), split("c", "s1")] }))).unwrap_err();
    assert!(error.0.contains("split"));
    assert!(valid(with(s, json!({ "tabs": [split("a", ""), split("b", "")] }))).is_err());
}

#[test]
fn a_peek_is_described_exactly() {
    let peek = json!({ "url": "https://docs.rs/", "title": "Docs.rs", "loading": true, "canGoBack": false });
    assert_eq!(valid(with(snapshot(1), json!({ "peek": peek }))).unwrap().peek.unwrap().title, "Docs.rs");
    assert!(valid(with(snapshot(1), json!({ "peek": null }))).unwrap().peek.is_none());
    assert!(valid(with(snapshot(1), json!({ "peek": with(peek, json!({ "loading": "yes" })) }))).is_err());
}

#[test]
fn a_test_instances_request_to_fail_is_read_only_as_render_or_timer() {
    assert!(parse_engine_event(r#"{"type":"test.throw","windowId":"w","where":"render"}"#).is_ok());
    assert!(parse_engine_event(r#"{"type":"test.throw","windowId":"w","where":"timer"}"#).is_ok());
    assert!(parse_engine_event(r#"{"type":"test.throw","windowId":"w","where":"exit"}"#).is_err());
}

#[test]
fn a_tabs_media_is_described_exactly() {
    let media = json!({ "playing": false, "title": "Song", "artist": "", "canNext": true, "canPrevious": false });
    let one = |media: Value| valid(with(snapshot(1), json!({ "tabs": [with(tab("t"), json!({ "media": media }))] })));
    assert_eq!(one(media.clone()).unwrap().tabs[0].media.as_ref().unwrap().title, "Song");
    assert!(valid(with(snapshot(1), json!({ "tabs": [tab("t")] }))).unwrap().tabs[0].media.is_none());
    assert!(one(with(media, json!({ "playing": "yes" }))).is_err());
    assert!(one(json!({ "playing": true })).is_err());
}

#[test]
fn a_tabs_zoom_is_a_positive_percent_and_whether_it_is_the_default() {
    let one = |zoom: Value| valid(with(snapshot(1), json!({ "tabs": [with(tab("t"), json!({ "zoom": zoom }))] })));
    assert_eq!(one(json!({ "percent": 125, "default": false })).unwrap().tabs[0].zoom.unwrap().percent, 125.0);
    assert!(one(json!({ "percent": 0, "default": true })).is_err());
    assert!(one(json!({ "percent": 110 })).is_err());
}

#[test]
fn a_history_swipe_names_its_direction_and_how_far_it_has_gone() {
    let swipe = json!({ "type": "history.swipe", "windowId": "window-one", "direction": "back", "progress": 0.4,
        "ready": false, "ended": false });
    assert!(matches!(parse_engine_event(&swipe.to_string()).unwrap(), EngineEvent::HistorySwipe { progress, .. }
        if progress == 0.4));
    assert!(parse_engine_event(&with(swipe.clone(), json!({ "direction": "up" })).to_string()).is_err());
    assert!(parse_engine_event(&with(swipe, json!({ "progress": "far" })).to_string()).is_err());
}

#[test]
fn every_call_and_request_in_the_vocabulary_has_a_variant() {
    use merlin_protocol::vocabulary::method;
    let source = include_str!("../src/calls.rs");
    let section = |from: &str, to: &str| {
        let start = source.find(from).unwrap();
        let end = source[start..].find(to).map(|i| start + i).unwrap_or(source.len());
        let mut names: Vec<&str> =
            source[start..end].split("#[serde(rename = \"").skip(1).map(|rest| &rest[..rest.find('"').unwrap()]).collect();
        names.sort_unstable();
        names
    };
    let mut calls = method::CALLS.to_vec();
    calls.sort_unstable();
    let mut requests = method::REQUESTS.to_vec();
    // Both the full-list and paged requests use downloads.list. Check the
    // exact multiplicity so accidental aliases elsewhere still fail.
    requests.push("downloads.list");
    requests.sort_unstable();
    assert_eq!(section("pub enum Call {", "\n}\n"), calls);
    assert_eq!(section("pub enum Request {", "\n}\n"), requests);
}

#[test]
fn a_snapshot_round_trips_through_serde() {
    let s = valid(with(snapshot(7), json!({ "tabs": [tab("a")], "activeTabId": "a" }))).unwrap();
    let again: Snapshot = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    assert_eq!(again, s);
}

#[test]
fn download_pages_keep_the_full_list_request_compatible() {
    let (method, args) =
        Request::DownloadsPage { page_size: 101, after_id: Some("45".into()), query: "report".into() }.encode("7");
    assert_eq!(method, "downloads.list");
    assert_eq!(
        serde_json::from_str::<Value>(&args).unwrap(),
        json!({
            "pageSize":101,"afterId":"45","query":"report","requestId":"7"
        })
    );
    assert_eq!(Request::DownloadsList {}.encode("9").1, r#"{"requestId":"9"}"#);
}
