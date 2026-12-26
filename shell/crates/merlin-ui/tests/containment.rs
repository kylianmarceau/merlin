//! A handler that panics is contained: the app, its window and what the
//! handler was updating all still work afterwards.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, Modifiers, MouseButton, ParentElement, Render, Styled,
    TestAppContext, Window, div, point, px,
};

struct Counter {
    moves: usize,
    presses: usize,
}

struct Page {
    counter: Entity<Counter>,
    drawn: Rc<RefCell<usize>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        *self.drawn.borrow_mut() += 1;
        let (moved, pressed) = (self.counter.clone(), self.counter.clone());
        div()
            .size_full()
            .on_mouse_move(move |_, _, cx| {
                moved.update(cx, |counter, cx| {
                    counter.moves += 1;
                    cx.notify();
                    panic!("the pointer moved");
                })
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                pressed.update(cx, |counter, cx| {
                    counter.presses += 1;
                    cx.notify();
                })
            })
            .child("page")
    }
}

#[gpui::test]
fn a_panic_in_a_mouse_handler_leaves_the_app_working(cx: &mut TestAppContext) {
    let caught = Rc::new(RefCell::new(Vec::new()));
    gpui::on_handler_panic({
        let caught = caught.clone();
        move |payload| caught.borrow_mut().push(payload.downcast_ref::<&str>().map(ToString::to_string))
    });
    let counter = cx.new(|_| Counter { moves: 0, presses: 0 });
    let heard = Rc::new(RefCell::new(0));
    let _heard = cx.update(|cx| {
        let heard = heard.clone();
        cx.observe(&counter, move |_, _| *heard.borrow_mut() += 1)
    });
    let page = counter.clone();
    let (_, cx) = cx.add_window_view(|_, _| Page { counter: page, drawn: Rc::default() });

    for turn in 1..=3 {
        cx.simulate_mouse_move(point(px(40.0), px(40.0)), None, Modifiers::default());
        assert_eq!(caught.borrow().len(), turn, "the handler is told of each panic");
        // What rebuilding the interface does: draw it again.
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let before = *heard.borrow();
        cx.simulate_mouse_down(point(px(40.0), px(40.0)), MouseButton::Left, Modifiers::default());
        assert_eq!(counter.read_with(cx, |counter, _| (counter.moves, counter.presses)), (turn, turn));
        assert!(*heard.borrow() > before, "effects still reach observers");
    }
    assert_eq!(caught.borrow()[0].as_deref(), Some("the pointer moved"));
}

struct Follower {
    drawn: Rc<RefCell<usize>>,
}

impl Render for Follower {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        *self.drawn.borrow_mut() += 1;
        div().size_full().on_mouse_move(|_, window, _| window.request_animation_frame()).child("follower")
    }
}

#[gpui::test]
fn asking_for_a_frame_from_a_mouse_handler_draws_the_window_again(cx: &mut TestAppContext) {
    let drawn = Rc::new(RefCell::new(0));
    let count = drawn.clone();
    let (_, cx) = cx.add_window_view(|_, _| Follower { drawn: count });
    cx.simulate_mouse_move(point(px(10.0), px(10.0)), None, Modifiers::default());
    cx.run_until_parked();
    let before = *drawn.borrow();
    cx.simulate_mouse_move(point(px(20.0), px(20.0)), None, Modifiers::default());
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    assert!(*drawn.borrow() > before, "it is drawn again");
}
