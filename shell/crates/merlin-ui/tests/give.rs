//! Lists that give, moved by a trackpad's events in GPUI's test window.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Context, InteractiveElement as _, IntoElement, ListAlignment, ListState, ParentElement as _, Render, ScrollDelta,
    ScrollEvent, ScrollHandle, ScrollPhase, StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, px,
};
use merlin_protocol::Appearance;
use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
use merlin_theme::Theme;
use merlin_theme::chrome::classic_look;
use merlin_ui::button::frame_probe;
use merlin_ui::give::{stretchy, stretchy_rows, use_give};

const ROW: f32 = 40.0;
const HIGH: f32 = 400.0;
const MANY: usize = 30;

/// Thirty rows in an area that shows ten of them.
struct Rows {
    area: ScrollHandle,
    list: Option<ListState>,
    /// Where each was drawn last.
    tops: Rc<RefCell<Vec<f32>>>,
}

fn row(at: usize, tops: &Rc<RefCell<Vec<f32>>>) -> gpui::Div {
    let tops = tops.clone();
    div().flex_none().w_full().h(px(ROW)).child(frame_probe(Rc::new(move |frame, _, _| tops.borrow_mut()[at] = frame.y)))
}

impl Render for Rows {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let whole = div().w_full().h(px(HIGH)).flex().flex_col();
        if let Some(list) = self.list.clone() {
            let tops = self.tops.clone();
            let give = use_give("give", &list, window, cx);
            let rows = stretchy_rows(move |at, _, _| row(at, &tops).into_any_element());
            return whole.child(give.around(gpui::list(list, rows).size_full())).into_any_element();
        }
        let give = use_give("give", &self.area, window, cx);
        let rows: Vec<_> = (0..MANY).map(|at| stretchy(row(at, &self.tops))).collect();
        let area = div().id("rows").size_full().overflow_y_scroll().track_scroll(&self.area).flex().flex_col().children(rows);
        whole.child(give.around(area)).into_any_element()
    }
}

fn open(long: bool, still: bool, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<f32>>>, &mut VisualTestContext) {
    cx.update(|cx| {
        let appearance = Appearance { mode: AppearanceMode::Light, accent: AppearanceAccent::Ocean, reduce_motion: still };
        merlin_ui::style::set_theme(Theme::resolve(&appearance, false, still, classic_look()), cx);
    });
    let tops = Rc::new(RefCell::new(vec![0.0; MANY]));
    let drawn = tops.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Rows {
        area: ScrollHandle::new(),
        list: long.then(|| ListState::new(MANY, ListAlignment::Top, px(HIGH))),
        tops: drawn,
    });
    frame(cx);
    (tops, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn scroll(dy: f32, gesture: ScrollPhase, momentum: ScrollPhase, cx: &mut VisualTestContext) {
    cx.simulate_event(ScrollEvent {
        position: point(px(50.0), px(120.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
        gesture_phase: gesture,
        momentum_phase: momentum,
        ..ScrollEvent::default()
    });
    frame(cx);
}

fn drag(dy: f32, cx: &mut VisualTestContext) {
    scroll(dy, ScrollPhase::Changed, ScrollPhase::None, cx);
}

/// Long enough for it to close up.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(40));
        frame(cx);
    }
}

fn gives(long: bool, cx: &mut TestAppContext) {
    let (tops, cx) = open(long, false, cx);
    let at = |row: usize| tops.borrow()[row];
    assert_eq!((at(0), at(9)), (0.0, 9.0 * ROW));
    scroll(0.0, ScrollPhase::Began, ScrollPhase::None, cx);

    // Down past its top: the first row goes a little, the last one seen more.
    drag(40.0, cx);
    drag(40.0, cx);
    let (first, last) = (at(0), at(9) - 9.0 * ROW);
    assert!(first > 8.0 && first < 20.0, "the first row is at {first}");
    assert!(last > first * 2.0 && last < 80.0 * 0.55, "the tenth has gone {last}");
    assert!((1..10).all(|row| at(row) - at(row - 1) > ROW), "every gap is open");

    // Back up by 100: 80 of it closes the gaps, and the list has the rest.
    drag(-100.0, cx);
    assert_eq!((at(0), at(9)), (-20.0, 9.0 * ROW - 20.0));

    // Let go while pulled, it closes up where it was.
    drag(60.0, cx);
    assert!(at(0) > 5.0);
    scroll(0.0, ScrollPhase::Ended, ScrollPhase::None, cx);
    settle(cx);
    assert_eq!((at(0), at(9)), (0.0, 9.0 * ROW));

    // Thrown at its foot: it gets there, is knocked once, and rests there.
    scroll(-60.0, ScrollPhase::Began, ScrollPhase::None, cx);
    scroll(0.0, ScrollPhase::Ended, ScrollPhase::None, cx);
    for _ in 0..8 {
        scroll(-120.0, ScrollPhase::None, ScrollPhase::Changed, cx);
    }
    scroll(0.0, ScrollPhase::None, ScrollPhase::Ended, cx);
    settle(cx);
    assert_eq!(at(MANY - 1), HIGH - ROW, "the last row stands at the foot");
}

#[gpui::test]
fn an_area_gives_at_its_ends(cx: &mut TestAppContext) {
    gives(false, cx);
}

#[gpui::test]
fn a_long_list_gives_at_its_ends(cx: &mut TestAppContext) {
    gives(true, cx);
}

#[gpui::test]
fn with_reduce_motion_it_stops_at_its_ends(cx: &mut TestAppContext) {
    let (tops, cx) = open(false, true, cx);
    scroll(0.0, ScrollPhase::Began, ScrollPhase::None, cx);
    drag(80.0, cx);
    assert_eq!((tops.borrow()[0], tops.borrow()[9]), (0.0, 9.0 * ROW));
    drag(-30.0, cx);
    assert_eq!(tops.borrow()[0], -30.0);
}
