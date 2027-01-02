//! Components drawn in GPUI's test window and read through the
//! accessibility tree VoiceOver would get (D9): every control speaks its
//! name, its role and its state, and VoiceOver's actions change it.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::accesskit::{Action, Node, NodeId, Role as AxRole, Toggled, TreeUpdate};
use gpui::{
    AppContext as _, Context, Focusable as _, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div,
};
use merlin_protocol::Appearance;
use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
use merlin_theme::Theme;
use merlin_theme::chrome::classic_look;
use merlin_theme::motion::duration;
use merlin_ui::button::Button;
use merlin_ui::controls::{Segment, Segmented, Toggle};
use merlin_ui::field::TextField;
use merlin_ui::gallery::Gallery;
use merlin_ui::slider::Slider;

fn install_theme(cx: &mut TestAppContext, mode: AppearanceMode) {
    cx.update(|cx| {
        let appearance = Appearance { mode, accent: AppearanceAccent::Ocean, reduce_motion: false };
        merlin_ui::style::set_theme(Theme::resolve(&appearance, false, false, classic_look()), cx);
    });
}

/// The window's tree with VoiceOver on, after a frame.
fn spoken(cx: &mut VisualTestContext) -> TreeUpdate {
    cx.update(|window, _| window.activate_a11y_for_tests());
    cx.run_until_parked();
    cx.update(|window, _| window.a11y_tree_for_tests()).expect("the window sent an accessibility tree")
}

fn named<'a>(tree: &'a TreeUpdate, label: &str) -> Vec<(NodeId, &'a Node)> {
    tree.nodes.iter().filter(|(_, node)| node.label() == Some(label)).map(|(id, node)| (*id, node)).collect()
}

fn only<'a>(tree: &'a TreeUpdate, label: &str) -> (NodeId, &'a Node) {
    let nodes = named(tree, label);
    assert_eq!(nodes.len(), 1, "one node is named {label:?}");
    nodes[0]
}

#[gpui::test]
fn every_control_in_the_gallery_is_spoken(cx: &mut TestAppContext) {
    for mode in [AppearanceMode::Light, AppearanceMode::Dark] {
        install_theme(cx, mode);
        let (_, cx) = cx.add_window_view(|_, cx| Gallery::new(cx));
        let tree = spoken(cx);
        let unspoken = cx.update(|window, _| window.a11y_unspoken_clickables_for_tests());
        assert!(unspoken.is_empty(), "clickables with no accessibility node: {unspoken:#?}");
        // Both columns (light and dark) carry the same controls: two fields each.
        assert_eq!(named(&tree, "Search or enter address").len(), 4);
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == AxRole::Switch));
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == AxRole::Slider));
        assert!(tree.nodes.iter().any(|(_, node)| node.role() == AxRole::Button));
    }
}

/// A view holding one control's value, so a test can read what an action did.
struct Harness<T: 'static> {
    value: Rc<RefCell<T>>,
    draw: fn(T, Rc<RefCell<T>>) -> gpui::AnyElement,
}

impl<T: Clone + 'static> Render for Harness<T> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let value = self.value.borrow().clone();
        div().size_full().p_4().child((self.draw)(value, self.value.clone()))
    }
}

fn harness<T: Clone + 'static>(
    cx: &mut TestAppContext,
    value: T,
    draw: fn(T, Rc<RefCell<T>>) -> gpui::AnyElement,
) -> (Rc<RefCell<T>>, &mut VisualTestContext) {
    install_theme(cx, AppearanceMode::Light);
    let value = Rc::new(RefCell::new(value));
    let shared = value.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Harness { value: shared, draw });
    (value, cx)
}

fn act(cx: &mut VisualTestContext, node: NodeId, action: Action) {
    cx.update(|window, cx| window.perform_a11y_action_for_tests(node, action, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_toggle_is_a_switch_voiceover_can_flip(cx: &mut TestAppContext) {
    let (value, cx) = harness(cx, false, |on, value| {
        Toggle::new("wifi", "Wi-Fi", on).on_change(move |on, _, _| *value.borrow_mut() = on).into_any_element()
    });
    let tree = spoken(cx);
    let (id, node) = only(&tree, "Wi-Fi");
    assert_eq!(node.role(), AxRole::Switch);
    assert_eq!(node.toggled(), Some(Toggled::False));
    act(cx, id, Action::Click);
    assert!(*value.borrow(), "VoiceOver's press turned it on");
    let tree = spoken(cx);
    assert_eq!(only(&tree, "Wi-Fi").1.toggled(), Some(Toggled::True));
}

#[gpui::test]
fn a_disabled_toggle_ignores_voiceover(cx: &mut TestAppContext) {
    let (value, cx) = harness(cx, false, |on, value| {
        Toggle::new("wifi", "Wi-Fi", on).disabled(true).on_change(move |on, _, _| *value.borrow_mut() = on).into_any_element()
    });
    let tree = spoken(cx);
    let (id, node) = only(&tree, "Wi-Fi");
    assert!(node.is_disabled());
    act(cx, id, Action::Click);
    assert!(!*value.borrow());
}

#[gpui::test]
fn a_slider_steps_with_voiceover(cx: &mut TestAppContext) {
    let (value, cx) = harness(cx, 0.5, |level, value| {
        Slider::new("glass", "Transparency", level, format!("{}%", (level * 100.0).round()))
            .on_change(move |level, _, _| *value.borrow_mut() = level)
            .into_any_element()
    });
    let tree = spoken(cx);
    let (id, node) = only(&tree, "Transparency");
    assert_eq!(node.role(), AxRole::Slider);
    act(cx, id, Action::Increment);
    assert!((*value.borrow() - 0.55).abs() < 1e-9, "one step up: {}", value.borrow());
    act(cx, id, Action::Decrement);
    act(cx, id, Action::Decrement);
    assert!((*value.borrow() - 0.45).abs() < 1e-9, "two steps down: {}", value.borrow());
}

#[gpui::test]
fn a_segmented_control_says_which_segment_is_chosen(cx: &mut TestAppContext) {
    let (value, cx) = harness(cx, 0u8, |chosen, value| {
        Segmented::new("place", "Address Bar", chosen, vec![Segment::new(0u8, "Toolbar"), Segment::new(1u8, "Sidebar")])
            .on_change(move |chosen, _, _| *value.borrow_mut() = chosen)
            .into_any_element()
    });
    let tree = spoken(cx);
    assert!(only(&tree, "Toolbar").1.is_selected() == Some(true));
    assert!(only(&tree, "Sidebar").1.is_selected() != Some(true));
    let (sidebar, _) = only(&tree, "Sidebar");
    act(cx, sidebar, Action::Click);
    assert_eq!(*value.borrow(), 1);
    let tree = spoken(cx);
    assert!(only(&tree, "Sidebar").1.is_selected() == Some(true));
}

#[gpui::test]
fn a_button_is_pressed_by_voiceover(cx: &mut TestAppContext) {
    let (value, cx) = harness(cx, 0u32, |presses, value| {
        let _ = presses;
        Button::new("check", "Check Now").on_click(move |_, _, _| *value.borrow_mut() += 1).into_any_element()
    });
    let tree = spoken(cx);
    let (id, node) = only(&tree, "Check Now");
    assert_eq!(node.role(), AxRole::Button);
    act(cx, id, Action::Click);
    assert_eq!(*value.borrow(), 1);
}

#[gpui::test]
fn clickable_popover_rows_draw_and_respond(cx: &mut TestAppContext) {
    let (clicked, cx) = harness(cx, false, |_, clicked| {
        merlin_ui::rows::PopoverRow::new("download", "Open download")
            .on_click(move |_, _, _| *clicked.borrow_mut() = true)
            .into_any_element()
    });
    let tree = spoken(cx);
    act(cx, only(&tree, "Open download").0, Action::Click);
    assert!(*clicked.borrow());
}

#[gpui::test]
fn downloads_header_and_footer_stay_inside_the_bubble(cx: &mut TestAppContext) {
    use merlin_theme::tokens::geometry;
    use merlin_ui::popover::{Frame, Popover};
    use merlin_ui::rows::{MenuTextButton, PopoverRow, menu_section, menu_separator};

    for above in [true, false] {
        let (_, cx) = harness(cx, above, |above, _| {
            let theme = Theme::default();
            let button = Frame::new(764.0, if above { 548.0 } else { 8.0 }, 28.0, 28.0);
            let clear = MenuTextButton::new("clear", "Clear", |_, _, _| {}).into_any_element();
            Popover::new("downloads", "Downloads", true, Some(button), (800.0, 600.0), |_, _, _| {})
                .instant()
                .child(menu_section("Recent downloads", Some(clear), &theme))
                .child(PopoverRow::new("row", "invoice.pdf").detail("2 KB").on_click(|_, _, _| {}))
                .child(menu_separator(&theme))
                .child(MenuTextButton::new("all", "View all downloads", |_, _, _| {}).footer())
                .into_any_element()
        });
        let tree = spoken(cx);
        let bounds = |label| only(&tree, label).1.bounds().expect("visible row");
        let (panel, clear, row, footer) =
            (bounds("Downloads"), bounds("Clear"), bounds("invoice.pdf"), bounds("View all downloads"));
        let scale = cx.update(|window, _| window.scale_factor());
        let inset = f64::from(geometry::PANEL_ROW_INSET * scale);
        let tip = f64::from(geometry::ARROW_HEIGHT * scale);
        assert!(clear.y0 - panel.y0 >= inset + if above { 0.0 } else { tip });
        assert!(panel.y1 - footer.y1 >= inset + if above { tip } else { 0.0 });
        assert!(clear.y1 <= row.y0 && row.y1 <= footer.y0);
        assert_eq!((row.x0, row.x1), (footer.x0, footer.x1));
        assert!(row.x0 - panel.x0 >= inset && panel.x1 - row.x1 >= inset);
    }
}

#[gpui::test]
fn a_bookmark_accessory_does_not_activate_the_bookmark(cx: &mut TestAppContext) {
    use merlin_ui::rows::ListRow;

    let (actions, cx) = harness(cx, Vec::new(), |_, actions| {
        let edit = actions.clone();
        ListRow::new("bookmark", "Example")
            .hover_trailing(Button::new("edit", "Edit bookmark").on_click(move |_, _, _| edit.borrow_mut().push("edit")))
            .on_click(move |_, _, _| actions.borrow_mut().push("open"))
            .into_any_element()
    });
    let tree = spoken(cx);
    let bounds = only(&tree, "Edit bookmark").1.bounds().expect("accessory button");
    let scale = cx.update(|window, _| window.scale_factor());
    let middle = |a: f64, b: f64| gpui::px((a + b) as f32 / (2.0 * scale));
    let point = gpui::point(middle(bounds.x0, bounds.x1), middle(bounds.y0, bounds.y1));
    cx.simulate_mouse_down(point, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_up(point, gpui::MouseButton::Left, gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(actions.borrow().as_slice(), &["edit"]);
}

/// A window of 20 tabs with the switcher over it, the last one chosen.
fn switcher(layout: merlin_state::prefs::CtrlTabLayout, leaving: bool, picked: Rc<RefCell<Option<usize>>>) -> gpui::AnyElement {
    use merlin_protocol::{Tab, TabSwitcher};
    use merlin_ui::tab_switcher::{Layout, overlay};

    let mut state = merlin_state::BrowserState::default();
    let tabs: Vec<_> = (0..20).map(|i| i.to_string()).collect();
    // The switcher can reach tabs in another space, outside the visible sidebar.
    for id in &tabs {
        state.tabs_before_space_filter.push(Arc::new(Tab {
            id: id.clone(),
            title: format!("Page {id}"),
            url: format!("https://{id}.test/"),
            ..Tab::default()
        }));
    }
    let layout = Layout::new(layout, (1200.0, 800.0), tabs.len(), 19);
    overlay(
        &state,
        &TabSwitcher { tabs, selected: 19.0, recent: true },
        &layout,
        &Default::default(),
        |tab| merlin_ui::favicon::Favicon::new(tab.clone(), None),
        move |index, _| *picked.borrow_mut() = index,
        &Default::default(),
        (1.0, leaving),
        &Theme::default(),
    )
}

#[gpui::test]
fn tab_switcher_shows_every_tab_and_clicks_choose_one(cx: &mut TestAppContext) {
    use merlin_state::prefs::CtrlTabLayout::{Grid, Vertical};
    for (layout, draw) in [
        (Grid, (|_, picked| switcher(Grid, false, picked)) as fn(_, _) -> _),
        (Vertical, |_, picked| switcher(Vertical, false, picked)),
    ] {
        let (picked, cx) = harness(cx, None::<usize>, draw);
        let tree = spoken(cx);
        assert_eq!(only(&tree, "Recent tabs").1.role(), AxRole::Dialog);
        assert_eq!(only(&tree, "Page 19").1.is_selected(), Some(true));
        let at = |index: usize| {
            let (_, card) = only(&tree, &format!("Page {index}"));
            assert_eq!(card.role(), AxRole::Tab);
            card.bounds().expect("a card in the window")
        };
        // Five to a row and then the next row, or down a column first.
        let (first, second, sixth) = (at(0), at(1), at(5));
        match layout {
            Grid => assert!(second.x0 > first.x1 && second.y0 == first.y0 && sixth.x0 == first.x0 && sixth.y0 > first.y1),
            Vertical => assert!(second.y0 > first.y1 && second.x0 == first.x0 && sixth.x0 == first.x0),
        }
        let (other, card) = only(&tree, "Page 16");
        assert_ne!(card.is_selected(), Some(true));
        act(cx, other, Action::Click);
        assert_eq!(*picked.borrow(), Some(16));
        // macOS reports a click while Control is held as a right click.
        let bounds = at(17);
        let scale = cx.update(|window, _| window.scale_factor());
        let middle = |a: f64, b: f64| gpui::px((a + b) as f32 / (2.0 * scale));
        let point = gpui::point(middle(bounds.x0, bounds.x1), middle(bounds.y0, bounds.y1));
        cx.simulate_mouse_down(point, gpui::MouseButton::Right, gpui::Modifiers::default());
        cx.simulate_mouse_up(point, gpui::MouseButton::Right, gpui::Modifiers::default());
        cx.run_until_parked();
        assert_eq!(*picked.borrow(), Some(17));
        act(cx, only(&tree, "Cancel tab switch").0, Action::Click);
        assert_eq!(*picked.borrow(), None);
    }
}

#[gpui::test]
fn a_leaving_tab_switcher_is_silent_and_takes_no_clicks(cx: &mut TestAppContext) {
    let (picked, cx) = harness(cx, None::<usize>, |_, picked| switcher(merlin_state::prefs::CtrlTabLayout::Grid, true, picked));
    let tree = spoken(cx);
    assert!(named(&tree, "Recent tabs").is_empty() && named(&tree, "Cancel tab switch").is_empty());
    let middle = cx.update(|window, _| gpui::Bounds::new(Default::default(), window.viewport_size()).center());
    cx.simulate_click(middle, gpui::Modifiers::default());
    assert_eq!(*picked.borrow(), None);
}

/// A window holding one text field.
struct FieldHost(gpui::Entity<TextField>);

impl Render for FieldHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.0.clone())
    }
}

/// How many times the field asks to be drawn again within `span`.
fn redraws(cx: &mut VisualTestContext, field: &gpui::Entity<TextField>, span: Duration) -> usize {
    let count = Rc::new(RefCell::new(0));
    let counter = count.clone();
    let _watch = cx.update(|_, cx| cx.observe(field, move |_, _| *counter.borrow_mut() += 1));
    cx.executor().advance_clock(span);
    cx.run_until_parked();
    *count.borrow()
}

#[gpui::test]
fn the_caret_blinks_then_rests(cx: &mut TestAppContext) {
    install_theme(cx, AppearanceMode::Light);
    let field = cx.new(|cx| TextField::new("Search or enter address", cx));
    let shown = field.clone();
    let (_, cx) = cx.add_window_view(move |_, _| FieldHost(shown));
    cx.update(|window, cx| {
        window.activate_window();
        window.focus(&field.focus_handle(cx), cx);
    });
    cx.run_until_parked();
    let blink = duration::CARET_BLINK;
    assert!(redraws(cx, &field, blink * 4) >= 3, "a focused field's caret blinks");
    redraws(cx, &field, duration::CARET_BLINK_STOP);
    assert_eq!(redraws(cx, &field, blink * 20), 0, "the caret rests, on, after a while");
    // Typing wakes it.
    cx.simulate_input("a");
    assert!(redraws(cx, &field, blink * 4) >= 3, "typing starts the blink again");
    // A window in the background shows a still caret, or none.
    cx.deactivate_window();
    redraws(cx, &field, blink);
    assert_eq!(redraws(cx, &field, blink * 20), 0, "a background window's caret doesn't blink");
}

#[gpui::test]
fn a_large_picture_is_held_once_drawn(cx: &mut TestAppContext) {
    // The strokes of the start page's tulip: over 2 MB decoded, past the
    // 64 kB a picture needs to be held only in the atlas.
    const PETALS: &[u8] = include_bytes!("../../../assets/start/tulip-petals.png");
    let (_, cx) = cx.add_window_view(|_, cx| Gallery::new(cx));
    cx.update(|window, cx| {
        let first = merlin_ui::artwork::picture("test-petals", PETALS, None, cx).expect("the picture decodes");
        let pixels = first.as_bytes(0).expect("handed out decoded the first time").to_vec();
        assert_eq!(pixels.len(), 450 * 1308 * 4);
        let again = merlin_ui::artwork::picture("test-petals", PETALS, None, cx).expect("kept");
        assert_eq!(again.as_bytes(0), None, "the cache keeps no second copy of a large picture");
        assert_eq!(again.id, first.id, "the stand-in finds the drawn picture in the atlas");
        assert_eq!(again.size(0), first.size(0));
        assert_eq!(again.frame_count(), 1);
        let reloaded = again.reload().expect("a window without it decodes it again");
        assert_eq!(reloaded.as_bytes(0), Some(pixels.as_slice()));
        merlin_ui::artwork::forget("test-petals", window, cx);
        assert!(!merlin_ui::artwork::holds("test-petals", cx));
    });
}

#[gpui::test]
fn a_stand_in_draws_in_a_window_that_has_not_drawn_it(cx: &mut TestAppContext) {
    const PETALS: &[u8] = include_bytes!("../../../assets/start/tulip-petals.png");
    let (_, cx) = cx.add_window_view(|_, cx| Gallery::new(cx));
    let stand_in = cx.update(|_, cx| {
        merlin_ui::artwork::picture("test-petals-draw", PETALS, None, cx);
        merlin_ui::artwork::picture("test-petals-draw", PETALS, None, cx).expect("kept")
    });
    assert_eq!(stand_in.as_bytes(0), None);
    let picture = stand_in.clone();
    cx.draw(gpui::point(gpui::px(0.), gpui::px(0.)), gpui::size(gpui::px(200.), gpui::px(120.)), move |_, _| {
        div().size_full().child(merlin_ui::artwork::picture_element(picture).size_full())
    });
    cx.update(|window, cx| {
        assert!(window.has_image_atlas_entry(&stand_in), "drawn from its pixels decoded again");
        merlin_ui::artwork::forget("test-petals-draw", window, cx);
        assert!(!window.has_image_atlas_entry(&stand_in));
    });
}

#[gpui::test]
fn a_forgotten_picture_is_let_go(cx: &mut TestAppContext) {
    // A bundled picture, drawn as it is and in a colour.
    const DOT: &[u8] = include_bytes!("../../../assets/start/merlin-prompt@2x.png");
    let (_, cx) = cx.add_window_view(|_, cx| Gallery::new(cx));
    cx.update(|window, cx| {
        let plain = merlin_ui::artwork::picture("test-dot", DOT, None, cx).expect("the picture decodes");
        let inked = merlin_ui::artwork::picture("test-dot", DOT, Some(merlin_theme::Rgba::hex(0xFF0000)), cx);
        assert!(inked.is_some());
        let again = merlin_ui::artwork::picture("test-dot", DOT, None, cx).expect("kept");
        assert!(Arc::ptr_eq(&plain, &again), "a shown picture is decoded once");
        assert!(merlin_ui::artwork::holds("test-dot", cx));
        merlin_ui::artwork::forget("test-dot", window, cx);
        assert!(!merlin_ui::artwork::holds("test-dot", cx), "forgetting lets go of every colour");
        let fresh = merlin_ui::artwork::picture("test-dot", DOT, None, cx).expect("decoded again");
        assert!(!Arc::ptr_eq(&plain, &fresh), "drawing it again decodes it again");
        merlin_ui::artwork::forget("absent", window, cx);
    });
}

/// A pop-up as its owners draw one: open, or leaving until it has gone.
struct PopupHarness {
    open: bool,
    rows: usize,
    field: gpui::Entity<TextField>,
    chosen: Rc<RefCell<Vec<usize>>>,
    progress: Rc<RefCell<Option<f64>>>,
}

impl Render for PopupHarness {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use merlin_ui::overlay::{CenteredPopup, PopupRow, popup_field, popup_list, popup_progress};
        let progress = popup_progress("popup", self.open, window, cx);
        *self.progress.borrow_mut() = progress;
        let theme = Theme::default();
        let list = merlin_ui::rows::selection_scroll("selection", Some(0), window, cx);
        let highlight = merlin_ui::highlight::use_highlight("highlight", Some(&list), window, cx);
        div().size_full().children(progress.map(|progress| {
            let rows = (0..self.rows)
                .map(|row| {
                    let chosen = self.chosen.clone();
                    PopupRow::new(("row", row), format!("Row {row}"), row == 0, move |_, _, _| chosen.borrow_mut().push(row))
                        .highlight(&highlight)
                        .into_any_element()
                })
                .collect();
            CenteredPopup::new("popup", "New tab", 600.0, |_, _| {})
                .moving(self.open, progress)
                .child(popup_field(&self.field, self.open, "magnifyingglass", None, &theme, window, cx))
                .child(popup_list("list", &list, &highlight, 0.0, false, rows, window, cx))
                .child(Button::new("under", "Under the list"))
        }))
    }
}

type PopupParts = (gpui::Entity<PopupHarness>, Rc<RefCell<Vec<usize>>>, Rc<RefCell<Option<f64>>>);

fn popup(cx: &mut TestAppContext) -> (PopupParts, &mut VisualTestContext) {
    install_theme(cx, AppearanceMode::Light);
    let (chosen, progress) = (Rc::<RefCell<Vec<usize>>>::default(), Rc::<RefCell<Option<f64>>>::default());
    let (seen, at) = (chosen.clone(), progress.clone());
    let (view, cx) = cx.add_window_view(move |_, cx| PopupHarness {
        open: true,
        rows: 2,
        field: cx.new(|cx| TextField::new("Search or enter an address", cx)),
        chosen: seen,
        progress: at,
    });
    ((view, chosen, progress), cx)
}

/// Draws a frame `after` some real time, which the springs run on.
fn frame(cx: &mut VisualTestContext, after: Duration) {
    std::thread::sleep(after);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// Long enough for a pop-up's springs and its list to settle.
const SETTLED: Duration = Duration::from_millis(60);

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..12 {
        frame(cx, SETTLED);
    }
}

#[gpui::test]
fn a_leaving_popup_is_drawn_but_lets_go_of_the_keyboard_and_the_pointer(cx: &mut TestAppContext) {
    let ((view, chosen, progress), cx) = popup(cx);
    assert!(progress.borrow().is_some_and(|p| p < 0.5), "it opens from hidden: {progress:?}");
    settle(cx);
    assert_eq!(*progress.borrow(), Some(1.0));
    let field = view.read_with(cx, |view, _| view.field.clone());
    cx.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
    let tree = spoken(cx);
    let row = only(&tree, "Row 1").1.bounds().expect("a row");
    let scale = cx.update(|window, _| window.scale_factor());
    let middle = |a: f64, b: f64| gpui::px((a + b) as f32 / (2.0 * scale));
    let point = gpui::point(middle(row.x0, row.x1), middle(row.y0, row.y1));
    let click = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_down(point, gpui::MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_up(point, gpui::MouseButton::Left, gpui::Modifiers::default());
    };
    click(cx);
    assert_eq!(*chosen.borrow(), [1]);

    view.update(cx, |view, cx| {
        view.open = false;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(progress.borrow().is_some_and(|p| p > 0.0), "still drawn: {progress:?}");
    let tree = spoken(cx);
    assert!(named(&tree, "New tab").is_empty() && named(&tree, "Row 1").is_empty(), "VoiceOver has moved on");
    assert!(!tree.nodes.iter().any(|(_, node)| node.role() == AxRole::TextInput));
    click(cx);
    assert_eq!(*chosen.borrow(), [1], "nothing can be chosen as it goes");
    settle(cx);
    assert_eq!(*progress.borrow(), None);
}

#[gpui::test]
fn a_popups_height_follows_its_rows(cx: &mut TestAppContext) {
    use merlin_theme::tokens::{geometry, space};

    let ((view, _, _), cx) = popup(cx);
    settle(cx);
    let under = |cx: &mut VisualTestContext| {
        let tree = spoken(cx);
        let bounds = |label| only(&tree, label).1.bounds().expect("drawn");
        let scale = cx.update(|window, _| f64::from(window.scale_factor()));
        (bounds("Under the list").y0 - bounds("Row 0").y0) / scale
    };
    let natural = |rows: f32| f64::from(rows * geometry::PALETTE_ROW + space::SM);
    let near = |a: f64, b: f64| (a - b).abs() < 1.0;
    let two = under(cx);
    assert!(near(two, natural(2.0)), "{two}");
    view.update(cx, |view, cx| {
        view.rows = 6;
        cx.notify();
    });
    cx.run_until_parked();
    let before = under(cx);
    assert!(before < natural(6.0) - 1.0, "it doesn't jump to {before}");
    settle(cx);
    let six = under(cx);
    assert!(near(six, natural(6.0)), "{six}");
    view.update(cx, |view, cx| {
        view.rows = 30;
        cx.notify();
    });
    settle(cx);
    let most = under(cx);
    assert!(near(most, f64::from(geometry::POPUP_LIST - space::SM)), "it scrolls from there: {most}");
}

/// The address field's panel over a field in the toolbar, with two rows.
#[gpui::test]
fn the_address_panel_speaks_its_rows_and_opens_them(cx: &mut TestAppContext) {
    use merlin_theme::tokens::address_panel as token;
    use merlin_ui::address_panel::{AddressPanel, AddressRow, PanelPlace};
    use merlin_ui::highlight::Highlight;
    use merlin_ui::popover::Frame;

    fn place() -> PanelPlace {
        PanelPlace::toolbar(Frame::new(130.0, 48.0, 500.0, 34.0), (800.0, 600.0))
    }
    let (opened, cx) = harness(cx, None::<usize>, |_, opened| {
        let highlight = Highlight::default();
        let row = |index: usize, title: &'static str| {
            let opened = opened.clone();
            AddressRow::new(("row", index), place().rows(), div(), title, &highlight, move |_, _, _| {
                *opened.borrow_mut() = Some(index)
            })
        };
        let rows = vec![
            row(0, "Skerry Light")
                .detail(Some("tidewater.film"))
                .hint("Switch to tab", Some("↩"))
                .selected(true)
                .into_any_element(),
            row(1, "skerry").disabled(true).into_any_element(),
        ];
        let list = (place().rows().list(2), gpui::ScrollHandle::new(), highlight);
        AddressPanel::new(place(), 1.0, list, rows, |_, _, _| {}).into_any_element()
    });
    let tree = spoken(cx);
    let (first, row) = only(&tree, "Skerry Light, tidewater.film, Switch to tab");
    assert_eq!((row.role(), row.is_selected()), (AxRole::MenuItem, Some(true)));
    // The rows' group ends where the panel does, as far under the last row
    // as the rows are from its sides.
    let (group, last) = (only(&tree, "Suggestions").1, only(&tree, "skerry"));
    let scale = cx.update(|window, _| f64::from(window.scale_factor()));
    let (group, bottom) = (group.bounds().unwrap(), last.1.bounds().unwrap().y1);
    assert_eq!(group.y1 - group.y0, f64::from(place().rows().list(2)) * scale);
    assert_eq!(group.y1 - bottom, f64::from(token::FOOT) * scale);
    let greyed = last.0;
    act(cx, greyed, Action::Click);
    assert_eq!(*opened.borrow(), None, "a greyed row opens nothing");
    act(cx, first, Action::Click);
    assert_eq!(*opened.borrow(), Some(0));
}

#[gpui::test]
fn a_completion_is_typed_through_taken_or_turned_down(cx: &mut TestAppContext) {
    install_theme(cx, AppearanceMode::Light);
    cx.update(merlin_ui::field::bind_keys);
    let (field, cx) = cx.add_window_view(|_, cx| TextField::new("Search or enter an address", cx).handing_keys());
    cx.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
    let shows = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        field.read_with(cx, |field, _| (field.text().to_owned(), field.completion().to_owned(), field.selection()))
    };
    let expect = |cx: &mut VisualTestContext, rest: &str| {
        field.update(cx, |field, cx| {
            field.set_completion(rest);
            cx.notify();
        });
        cx.run_until_parked();
    };
    cx.simulate_input("yo");
    expect(cx, "utube.com");
    assert_eq!(shows(cx), ("yo".into(), "utube.com".into(), 2..2));
    // Typing what it expected leaves the rest; anything else drops it.
    cx.simulate_input("u");
    assert_eq!(shows(cx), ("you".into(), "tube.com".into(), 3..3));
    cx.simulate_input("r");
    assert_eq!(shows(cx), ("your".into(), String::new(), 4..4));
    // It is what is selected, so Delete takes it and nothing typed.
    expect(cx, "s.test");
    cx.simulate_keystrokes("backspace");
    assert_eq!(shows(cx), ("your".into(), String::new(), 4..4));
    // The arrows take it, as they leave any selection.
    expect(cx, "s.test");
    cx.simulate_keystrokes("right");
    assert_eq!(shows(cx), ("yours.test".into(), String::new(), 10..10));
    expect(cx, "/a");
    cx.simulate_keystrokes("left");
    assert_eq!(shows(cx), ("yours.test/a".into(), String::new(), 10..10));
    // It only shows after a caret at the end.
    expect(cx, "/b");
    assert_eq!(shows(cx).1, "");
}
