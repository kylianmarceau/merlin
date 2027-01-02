//! Choices shown as pictures, pointed at and chosen in GPUI's test window.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Context, IntoElement, Modifiers, MouseButton, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, px,
};
use merlin_protocol::Appearance;
use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
use merlin_theme::chrome::classic_look;
use merlin_theme::{Rgba, Theme};
use merlin_ui::scenery::Shows;
use merlin_ui::showcase::{Face, Sample, Showcase, use_scenes};
use merlin_ui::worn::looks;

/// Three pictures in a row 400 wide, and which is chosen.
struct Choices {
    chosen: Rc<Cell<usize>>,
}

impl Render for Choices {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = merlin_ui::style::theme(cx);
        let scenes = use_scenes("scenes", looks(&theme, None, false, 0.0), window, cx);
        let samples = [Face::Scene(Shows::Auto), Face::Scene(Shows::Glass), Face::Picture(None, Rgba::WHITE)];
        let samples = samples.into_iter().enumerate().map(|(at, face)| {
            let chosen = self.chosen.clone();
            Sample::new(format!("Choice {at}"), self.chosen.get() == at, face, move |_| chosen.set(at))
        });
        div().w(px(400.0)).child(Showcase::new("choices", "Choices", &scenes).samples(samples))
    }
}

fn open(still: bool, cx: &mut TestAppContext) -> (Rc<Cell<usize>>, &mut VisualTestContext) {
    cx.update(|cx| {
        let appearance = Appearance { mode: AppearanceMode::Dark, accent: AppearanceAccent::Ocean, reduce_motion: still };
        merlin_ui::style::set_theme(Theme::resolve(&appearance, true, still, classic_look()), cx);
    });
    let chosen = Rc::new(Cell::new(0));
    let held = chosen.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Choices { chosen: held });
    frame(cx);
    (chosen, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(40));
        frame(cx);
    }
}

#[gpui::test]
fn a_press_or_an_arrow_chooses(cx: &mut TestAppContext) {
    let (chosen, cx) = open(false, cx);
    cx.simulate_click(point(px(200.0), px(60.0)), Modifiers::default());
    assert_eq!(chosen.get(), 1);
    settle(cx);

    // The choices are one stop for the keyboard; the arrows go along them.
    cx.update(|window, cx| window.focus_next(cx));
    frame(cx);
    cx.simulate_keystrokes("right");
    assert_eq!(chosen.get(), 2);
    frame(cx);
    cx.simulate_keystrokes("right");
    assert_eq!(chosen.get(), 2, "the last one stays");
    cx.simulate_keystrokes("left");
    frame(cx);
    cx.simulate_keystrokes("left");
    assert_eq!(chosen.get(), 0);
    cx.update(|window, cx| {
        let first = window.focused(cx);
        window.focus_next(cx);
        assert_eq!(first, window.focused(cx), "and nothing in them stops it on its way");
    });
}

#[gpui::test]
fn pictures_lift_under_the_pointer_and_lie_still_with_reduced_motion(cx: &mut TestAppContext) {
    for still in [false, true] {
        let (_, cx) = open(still, cx);
        // The edges of the pictures and the ring.
        let drawn = |cx: &mut VisualTestContext| {
            cx.update(|window, _| window.painted_quads().iter().map(|quad| format!("{:?}", quad.bounds)).collect::<Vec<_>>())
        };
        let rest = drawn(cx);
        cx.simulate_mouse_move(point(px(60.0), px(40.0)), None::<MouseButton>, Modifiers::default());
        settle(cx);
        assert_eq!(drawn(cx) == rest, still, "with reduced motion: {still}");
        cx.simulate_mouse_move(point(px(390.0), px(300.0)), None::<MouseButton>, Modifiers::default());
        settle(cx);
    }
}
