//! Text fields inside rows of Settings that come and go: each keeps its own
//! text while its row shows, and tells the row what is typed.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{App, AppContext as _, ElementId, Entity, Focusable as _, SharedString, Subscription, Window};
use merlin_ui::field::{FieldEvent, TextField};

type Heard = Rc<dyn Fn(&FieldEvent, &str, &mut App)>;

struct RowField {
    field: Entity<TextField>,
    heard: Rc<RefCell<Option<Heard>>>,
    _events: Subscription,
}

/// What a row's field starts with and is called.
pub struct FieldLook<'a> {
    pub text: &'a str,
    pub placeholder: &'static str,
    pub label: SharedString,
    /// The keyboard goes to it as it is drawn.
    pub focus: bool,
}

/// The field `id`. It starts with `look.text`; afterwards what it holds is
/// its own. `on` hears its events with the text as it is then.
pub fn row_field(
    id: impl Into<ElementId>,
    look: FieldLook<'_>,
    on: impl Fn(&FieldEvent, &str, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Entity<TextField> {
    let FieldLook { text, placeholder, label, focus } = look;
    let text = text.to_owned();
    let row = window.use_keyed_state(id, cx, |_, cx| {
        let field = cx.new(|cx| TextField::new(placeholder, cx).with_label(label));
        field.update(cx, |field, cx| field.set_text(text, cx));
        let heard: Rc<RefCell<Option<Heard>>> = Rc::default();
        let listen = heard.clone();
        let events = cx.subscribe(&field, move |_, field, event, cx| {
            let on = listen.borrow().clone();
            if let Some(on) = on {
                let text = field.read(cx).text().to_owned();
                on(event, &text, cx);
            }
        });
        RowField { field, heard, _events: events }
    });
    let row = row.read(cx);
    *row.heard.borrow_mut() = Some(Rc::new(on));
    let field = row.field.clone();
    if focus {
        let handle = field.focus_handle(cx);
        window.focus(&handle, cx);
    }
    field
}
