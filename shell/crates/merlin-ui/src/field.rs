//! A single-line text field (`Field.tsx`), drawn by GPUI on the edits in
//! [`crate::editing`]: macOS's editing keys, selection with the pointer
//! (a double click takes a word, a triple click everything), undo, marked
//! text for input methods and dictation, copy and paste. The element began
//! as GPUI's input example (Apache-2.0).

use std::ops::Range;
use std::time::Instant;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, GlobalElementId, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PaintQuad, Pixels, Point, Role as AxRole, ShapedLine, SharedString, Style, Task, TextRun, UTF16Selection, UnderlineStyle,
    Window, actions, div, fill, point, prelude::*, px, relative, size,
};
use merlin_theme::Role;
use merlin_theme::motion::duration;
use merlin_theme::tokens::{font, geometry, opacity};
use unicode_segmentation::UnicodeSegmentation;

use crate::button::{IconButton, IconButtonSize};
use crate::editing::{Motion, TextBuffer};
use crate::icon::{IconSize, IconWeight, icon};
use crate::secret::{self, Secret};
use crate::style::{Radius, Space, TextVariant, Tokens, color, pt, theme};
use crate::surface::command_plate;

actions!(
    text_field,
    [
        MoveLeft,
        MoveRight,
        MoveWordLeft,
        MoveWordRight,
        MoveLineStart,
        MoveLineEnd,
        MoveUp,
        MoveDown,
        SelectLeft,
        SelectRight,
        SelectWordLeft,
        SelectWordRight,
        SelectLineStart,
        SelectLineEnd,
        SelectAll,
        DeleteBackward,
        DeleteForward,
        DeleteWordBackward,
        DeleteWordForward,
        DeleteToLineStart,
        DeleteToLineEnd,
        Transpose,
        Undo,
        Redo,
        Copy,
        Cut,
        Paste,
        ShowCharacterPalette,
        Submit,
        SubmitAlternate,
        Cancel,
        NextField,
    ]
);

/// The keys a text field binds, in the `TextField` key context: macOS's
/// standard text bindings, Emacs's Control keys included.
pub fn bind_keys(cx: &mut App) {
    let c = Some("TextField");
    cx.bind_keys([
        KeyBinding::new("left", MoveLeft, c),
        KeyBinding::new("ctrl-b", MoveLeft, c),
        KeyBinding::new("right", MoveRight, c),
        KeyBinding::new("ctrl-f", MoveRight, c),
        KeyBinding::new("alt-left", MoveWordLeft, c),
        KeyBinding::new("alt-right", MoveWordRight, c),
        KeyBinding::new("cmd-left", MoveLineStart, c),
        KeyBinding::new("home", MoveLineStart, c),
        KeyBinding::new("ctrl-a", MoveLineStart, c),
        KeyBinding::new("cmd-up", MoveLineStart, c),
        KeyBinding::new("cmd-right", MoveLineEnd, c),
        KeyBinding::new("end", MoveLineEnd, c),
        KeyBinding::new("ctrl-e", MoveLineEnd, c),
        KeyBinding::new("cmd-down", MoveLineEnd, c),
        KeyBinding::new("up", MoveUp, c),
        KeyBinding::new("ctrl-p", MoveUp, c),
        KeyBinding::new("down", MoveDown, c),
        KeyBinding::new("ctrl-n", MoveDown, c),
        KeyBinding::new("shift-left", SelectLeft, c),
        KeyBinding::new("shift-right", SelectRight, c),
        KeyBinding::new("alt-shift-left", SelectWordLeft, c),
        KeyBinding::new("alt-shift-right", SelectWordRight, c),
        KeyBinding::new("cmd-shift-left", SelectLineStart, c),
        KeyBinding::new("shift-home", SelectLineStart, c),
        KeyBinding::new("shift-up", SelectLineStart, c),
        KeyBinding::new("cmd-shift-up", SelectLineStart, c),
        KeyBinding::new("cmd-shift-right", SelectLineEnd, c),
        KeyBinding::new("shift-end", SelectLineEnd, c),
        KeyBinding::new("shift-down", SelectLineEnd, c),
        KeyBinding::new("cmd-shift-down", SelectLineEnd, c),
        KeyBinding::new("cmd-a", SelectAll, c),
        KeyBinding::new("backspace", DeleteBackward, c),
        KeyBinding::new("shift-backspace", DeleteBackward, c),
        KeyBinding::new("ctrl-h", DeleteBackward, c),
        KeyBinding::new("delete", DeleteForward, c),
        KeyBinding::new("ctrl-d", DeleteForward, c),
        KeyBinding::new("alt-backspace", DeleteWordBackward, c),
        KeyBinding::new("ctrl-w", DeleteWordBackward, c),
        KeyBinding::new("alt-delete", DeleteWordForward, c),
        KeyBinding::new("cmd-backspace", DeleteToLineStart, c),
        KeyBinding::new("cmd-delete", DeleteToLineEnd, c),
        KeyBinding::new("ctrl-k", DeleteToLineEnd, c),
        KeyBinding::new("ctrl-t", Transpose, c),
        KeyBinding::new("cmd-z", Undo, c),
        KeyBinding::new("cmd-shift-z", Redo, c),
        KeyBinding::new("cmd-c", Copy, c),
        KeyBinding::new("cmd-x", Cut, c),
        KeyBinding::new("cmd-v", Paste, c),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, c),
        KeyBinding::new("enter", Submit, c),
        KeyBinding::new("cmd-enter", SubmitAlternate, c),
        KeyBinding::new("escape", Cancel, c),
        KeyBinding::new("tab", NextField, c),
    ]);
}

/// A key a field hands to its owner instead of acting on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKey {
    Up,
    Down,
    Tab,
    /// ⌘Return (the address field's "in a new tab").
    CommandReturn,
}

/// What a text field tells its owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldEvent {
    /// The text changed.
    Changed,
    /// Return was pressed.
    Submit,
    /// Escape was pressed.
    Cancel,
    /// A key the owner asked for (a pop-up's list moving).
    Key(FieldKey),
    Focused,
    Blurred,
}

/// Ink for an input on a custom surface that doesn't follow the window palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldInk {
    pub text: gpui::Hsla,
    pub placeholder: gpui::Hsla,
    pub caret: gpui::Hsla,
    pub selection: gpui::Hsla,
}

/// A single-line text field.
pub struct TextField {
    focus_handle: FocusHandle,
    buffer: TextBuffer,
    placeholder: SharedString,
    ink: Option<FieldInk>,
    /// Its placeholder's ink.
    hint: Role,
    label: SharedString,
    /// Up, Down and Tab go to the owner (a pop-up's list) instead.
    hands_keys: bool,
    /// What it has no use for goes on to what is around it: select all with
    /// nothing in it, undo with nothing done.
    passes_on: bool,
    editable: bool,
    /// Its text shows in the danger colour (a search that found nothing).
    refused: bool,
    /// A password: a dot for each character, unless the person asked to see
    /// it. Nothing is copied out of it while it is hidden.
    secret: Option<Secret>,
    /// Several lines (the config file): Return starts a new line, Up and
    /// Down move between lines, and the field grows to fit.
    multiline: bool,
    /// Each drawn line, with where it starts in the text, when multiline.
    last_lines: Vec<(usize, ShapedLine)>,
    last_line_height: Pixels,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    /// How far the text is scrolled left to keep the caret in view.
    scroll_x: Pixels,
    is_selecting: bool,
    caret_on: bool,
    blink: Option<Task<()>>,
    was_focused: bool,
    /// The rest of what is being typed, as the owner expects it to go on.
    completion: SharedString,
}

impl std::fmt::Debug for TextField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextField").field("buffer", &self.buffer).field("placeholder", &self.placeholder).finish_non_exhaustive()
    }
}

impl TextField {
    /// An empty field with `placeholder`.
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let placeholder: SharedString = placeholder.into();
        Self {
            focus_handle: cx.focus_handle(),
            buffer: TextBuffer::default(),
            label: placeholder.clone(),
            placeholder,
            ink: None,
            hint: Role::TextTertiary,
            hands_keys: false,
            passes_on: false,
            refused: false,
            secret: None,
            multiline: false,
            last_lines: Vec::new(),
            last_line_height: px(0.0),
            editable: true,
            last_layout: None,
            last_bounds: None,
            scroll_x: px(0.0),
            is_selecting: false,
            caret_on: true,
            blink: None,
            was_focused: false,
            completion: SharedString::default(),
        }
    }

    /// What VoiceOver calls it.
    pub fn with_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// What the field shows while empty, and its name for assistive
    /// technology: a field that names different things in turn.
    pub fn set_hint(&mut self, placeholder: impl Into<SharedString>, label: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = placeholder.into();
        self.label = label.into();
        cx.notify();
    }

    /// A password field: a dot shows for each character, VoiceOver reads it
    /// as one, and nothing in it can be copied out, until the person asks to
    /// see what they typed ([`Self::reveal`]).
    pub fn secure(mut self) -> Self {
        self.secret = Some(Secret::default());
        self
    }

    /// What was typed in secret can be read.
    pub fn revealed(&self) -> bool {
        self.secret.as_ref().is_some_and(Secret::open)
    }

    /// Shows what was typed in secret, or hides it again.
    pub fn reveal(&mut self, open: bool, cx: &mut Context<Self>) {
        if let Some(secret) = self.secret.as_mut().filter(|secret| secret.open() != open) {
            secret.show(open, Instant::now());
            cx.notify();
        }
    }

    /// Nothing in it may be read or copied.
    fn hidden(&self) -> bool {
        self.secret.as_ref().is_some_and(|secret| !secret.open())
    }

    /// The word typed in secret was edited, or `put` there by its owner.
    fn follow(&mut self, put: bool) {
        if let Some(secret) = &mut self.secret {
            secret.follow(self.buffer.text(), put);
        }
    }

    /// Where a byte of the text is, across the drawn line.
    fn x_of(&self, index: usize) -> Option<Pixels> {
        match &self.secret {
            Some(secret) => Some(pt(secret.at(self.buffer.text()[..index].graphemes(true).count()))),
            None => Some(self.current_layout()?.x_for_index(index)),
        }
    }

    /// The byte of the text that is nearest `x` on the drawn line.
    fn index_at(&self, x: Pixels) -> Option<usize> {
        let text = self.buffer.text();
        match &self.secret {
            Some(secret) => {
                let letter = secret.closest(x.into());
                Some(text.grapheme_indices(true).nth(letter).map_or(text.len(), |(index, _)| index))
            }
            None => Some(self.last_layout.as_ref()?.closest_index_for_x(x)),
        }
    }

    /// The last drawn line, if it still shows the text.
    fn current_layout(&self) -> Option<&ShapedLine> {
        self.last_layout.as_ref().filter(|layout| layout.text.strip_suffix(self.completion()) == Some(self.buffer.text()))
    }

    /// Shows `rest` selected after the text, as though it had been typed
    /// ahead: typing goes through it, moving the caret takes it, deleting
    /// lets it go. Its owner sets it as it draws the field.
    pub fn set_completion(&mut self, rest: &str) {
        if self.completion.as_ref() != rest {
            self.completion = rest.to_owned().into();
        }
    }

    /// The completion as it shows: only after a caret at the text's end.
    pub fn completion(&self) -> &str {
        let end = self.buffer.text().len();
        let shows = end > 0 && self.buffer.selection() == (end..end) && self.buffer.marked().is_none();
        if shows && self.secret.is_none() && !self.multiline { &self.completion } else { "" }
    }

    /// Makes the completion part of the text, still selected.
    fn take_completion(&mut self, window: &Window, cx: &mut Context<Self>) {
        let typed = self.buffer.text().len();
        let rest = self.completion().to_owned();
        self.completion = SharedString::default();
        if !rest.is_empty() && self.buffer.insert(&rest) {
            self.buffer.select(typed..self.buffer.text().len());
            self.changed(window, cx);
        }
    }

    /// Changes what shows while the field is empty.
    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) {
        let placeholder = placeholder.into();
        if self.placeholder != placeholder {
            self.placeholder = placeholder;
            cx.notify();
        }
    }

    /// Customize the single-line editor without replacing the input or its focus handle.
    pub fn set_ink(&mut self, ink: FieldInk, cx: &mut Context<Self>) {
        if self.ink != Some(ink) {
            self.ink = Some(ink);
            cx.notify();
        }
    }

    /// A field of several lines.
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    /// The line `index` is on, by the last drawing.
    fn line_at(&self, index: usize) -> usize {
        self.last_lines.iter().rposition(|(start, _)| *start <= index).unwrap_or(0)
    }

    /// Up or Down a line, keeping the caret's place across.
    fn vertical(&mut self, down: bool, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.last_lines.is_empty() {
            return;
        }
        let cursor = self.buffer.cursor();
        let line = self.line_at(cursor);
        let (start, shaped) = &self.last_lines[line];
        let x = shaped.x_for_index(cursor - start);
        let target = match (down, line) {
            (false, 0) => 0,
            (true, l) if l + 1 >= self.last_lines.len() => self.buffer.text().len(),
            _ => {
                let (start, shaped) = &self.last_lines[if down { line + 1 } else { line - 1 }];
                start + shaped.closest_index_for_x(x).min(shaped.text.len())
            }
        };
        if extend {
            self.buffer.select_to(target);
        } else {
            self.buffer.move_to(target);
        }
        self.touched(window, cx);
    }

    /// The start or end of the caret's line, when multiline.
    fn line_edge(&self, end: bool) -> usize {
        let text = self.buffer.text();
        let cursor = self.buffer.cursor();
        if end {
            text[cursor..].find('\n').map_or(text.len(), |i| cursor + i)
        } else {
            text[..cursor].rfind('\n').map_or(0, |i| i + 1)
        }
    }

    /// For a field over a list: select all while it is empty, and undo with
    /// nothing to undo in it, are meant for the list.
    pub fn passing_on(mut self) -> Self {
        self.passes_on = true;
        self
    }

    /// Up, Down and Tab go to the owner as [`FieldEvent::Key`].
    pub fn handing_keys(mut self) -> Self {
        self.hands_keys = true;
        self
    }

    /// For a field on a glass pop-up. Dark glass over a white page is the
    /// same grey as the usual placeholder, so it takes a brighter one.
    pub fn on_glass(mut self) -> Self {
        self.hint = Role::TextSecondary;
        self
    }

    pub fn set_editable(&mut self, editable: bool, cx: &mut Context<Self>) {
        if self.editable != editable {
            self.editable = editable;
            cx.notify();
        }
    }

    /// The field's text.
    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    /// The selection, in bytes.
    pub fn selection(&self) -> Range<usize> {
        self.buffer.selection()
    }

    /// Its text as it last looked, or its placeholder, with no caret and no
    /// way to type in it: for a pop-up on its way out, whose field must have
    /// given the keyboard back already.
    pub fn still(&self, theme: &merlin_theme::Theme) -> gpui::Div {
        let text = self.buffer.text();
        let (shown, tone) = if text.is_empty() {
            (self.placeholder.clone(), self.hint)
        } else {
            (SharedString::from(text.to_owned()), Role::TextPrimary)
        };
        div().w_full().overflow_hidden().child(
            div().relative().left(-self.scroll_x).whitespace_nowrap().text_color(color(theme.colors.get(tone))).child(shown),
        )
    }

    /// Replaces the text, selecting all of it.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.buffer.set_text(text.into().to_string());
        self.follow(true);
        self.completion = SharedString::default();
        self.scroll_x = px(0.0);
        cx.notify();
    }

    /// Shows the text in the danger colour, or not.
    pub fn set_refused(&mut self, refused: bool, cx: &mut Context<Self>) {
        if self.refused != refused {
            self.refused = refused;
            cx.notify();
        }
    }

    /// Replaces the text with the caret after it (text the owner was sent,
    /// so typing goes on from its end).
    pub fn set_text_at_end(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.buffer.set_text(text.into().to_string());
        self.follow(true);
        self.completion = SharedString::default();
        self.buffer.move_to(self.buffer.text().len());
        cx.notify();
    }

    /// Types `rest` at the end of the text, the caret after it (the
    /// address field taking its completion with Tab).
    pub fn append(&mut self, rest: &str, window: &Window, cx: &mut Context<Self>) {
        self.buffer.move_to(self.buffer.text().len());
        if self.buffer.insert(rest) {
            self.changed(window, cx);
        }
    }

    /// Selects everything, so typing replaces it (⌘L's address).
    pub fn select_all_text(&mut self, cx: &mut Context<Self>) {
        self.buffer.select_all();
        cx.notify();
    }

    /// Empties the field.
    pub fn reset(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.buffer = TextBuffer::default();
        self.follow(true);
        self.completion = SharedString::default();
        self.scroll_x = px(0.0);
        self.is_selecting = false;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    /// The caret moved or the text changed: it shows, and restarts its blink.
    fn touched(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.caret_on = true;
        self.blink = None;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.follow(false);
        self.completion = SharedString::default();
        window.notify_text_input_changed(&self.focus_handle);
        self.touched(window, cx);
        cx.emit(FieldEvent::Changed);
    }

    fn keep_blinking(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.blink.is_some() {
            return;
        }
        let this = cx.entity().downgrade();
        let blinks = duration::CARET_BLINK_STOP.as_millis() / duration::CARET_BLINK.as_millis();
        self.blink = Some(window.spawn(cx, async move |cx| {
            for blink in 1..=blinks {
                cx.background_executor().timer(duration::CARET_BLINK).await;
                // The last one leaves the caret on, until the field is
                // touched again.
                let alive = this.update(cx, |field, cx| {
                    field.caret_on = blink == blinks || !field.caret_on;
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        }));
    }

    fn go(&mut self, motion: Motion, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.take_completion(window, cx);
        if self.multiline && matches!(motion, Motion::LineStart | Motion::LineEnd) {
            let edge = self.line_edge(motion == Motion::LineEnd);
            if extend {
                self.buffer.select_to(edge);
            } else {
                self.buffer.move_to(edge);
            }
        } else {
            self.buffer.motion(motion, extend);
        }
        self.touched(window, cx);
    }

    fn erase(&mut self, motion: Motion, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable {
            return;
        }
        if !self.completion().is_empty() {
            // It is what is selected, so it is all that goes.
            return self.changed(window, cx);
        }
        if self.multiline && matches!(motion, Motion::LineStart | Motion::LineEnd) {
            let (cursor, edge) = (self.buffer.cursor(), self.line_edge(motion == Motion::LineEnd));
            if cursor == edge {
                return window.play_system_bell();
            }
            self.buffer.replace(Some(cursor.min(edge)..cursor.max(edge)), "");
            return self.changed(window, cx);
        }
        if self.buffer.delete(motion) {
            self.changed(window, cx);
        } else {
            window.play_system_bell();
        }
    }

    fn hand(&mut self, key: FieldKey, motion: Motion, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline && matches!(key, FieldKey::Up | FieldKey::Down) {
            return self.vertical(key == FieldKey::Down, false, window, cx);
        }
        if self.hands_keys {
            cx.emit(FieldEvent::Key(key));
        } else {
            self.go(motion, false, window, cx);
        }
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.take_completion(window, cx);
        let at = self.index_for_mouse_position(event.position);
        match event.click_count {
            2 => self.buffer.select_word_at(at),
            n if n >= 3 => self.buffer.select_all(),
            _ => {
                self.is_selecting = true;
                if event.modifiers.shift {
                    self.buffer.select_to(at);
                } else {
                    self.buffer.move_to(at);
                }
            }
        }
        self.touched(window, cx);
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            self.buffer.select_to(self.index_for_mouse_position(event.position));
            self.touched(window, cx);
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.multiline {
            let Some(bounds) = self.last_bounds.as_ref() else { return 0 };
            if self.last_lines.is_empty() || self.last_line_height <= px(0.0) {
                return 0;
            }
            let row = ((position.y - bounds.top()) / self.last_line_height).floor().max(0.0) as usize;
            let (start, line) = &self.last_lines[row.min(self.last_lines.len() - 1)];
            return start + line.closest_index_for_x(position.x - bounds.left()).min(line.text.len());
        }
        let Some(bounds) = self.last_bounds.as_ref().filter(|_| !self.buffer.text().is_empty()) else { return 0 };
        self.index_at(position.x - bounds.left() + self.scroll_x).unwrap_or(0)
    }

    fn copy_selection(&self, cx: &mut Context<Self>) {
        if !self.hidden() && !self.buffer.selection().is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.buffer.selected_text().to_string()));
        }
    }
}

macro_rules! action_handlers {
    ($($action:ident => |$this:ident, $window:ident, $cx:ident| $body:expr;)*) => {
        impl TextField {
            fn on_actions(&self, element: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
                element $(.on_action(cx.listener(|$this: &mut Self, _: &$action, $window: &mut Window, $cx: &mut Context<Self>| $body)))*
            }
        }
    };
}

action_handlers! {
    MoveLeft => |this, window, cx| this.go(Motion::Left, false, window, cx);
    MoveRight => |this, window, cx| this.go(Motion::Right, false, window, cx);
    MoveWordLeft => |this, window, cx| this.go(Motion::WordLeft, false, window, cx);
    MoveWordRight => |this, window, cx| this.go(Motion::WordRight, false, window, cx);
    MoveLineStart => |this, window, cx| this.go(Motion::LineStart, false, window, cx);
    MoveLineEnd => |this, window, cx| this.go(Motion::LineEnd, false, window, cx);
    MoveUp => |this, window, cx| this.hand(FieldKey::Up, Motion::LineStart, window, cx);
    MoveDown => |this, window, cx| this.hand(FieldKey::Down, Motion::LineEnd, window, cx);
    SelectLeft => |this, window, cx| this.go(Motion::Left, true, window, cx);
    SelectRight => |this, window, cx| this.go(Motion::Right, true, window, cx);
    SelectWordLeft => |this, window, cx| this.go(Motion::WordLeft, true, window, cx);
    SelectWordRight => |this, window, cx| this.go(Motion::WordRight, true, window, cx);
    SelectLineStart => |this, window, cx| this.go(Motion::LineStart, true, window, cx);
    SelectLineEnd => |this, window, cx| this.go(Motion::LineEnd, true, window, cx);
    SelectAll => |this, window, cx| {
        if this.passes_on && this.buffer.text().is_empty() { return cx.propagate() }
        this.take_completion(window, cx);
        this.buffer.select_all();
        this.touched(window, cx)
    };
    DeleteBackward => |this, window, cx| this.erase(Motion::Left, window, cx);
    DeleteForward => |this, window, cx| this.erase(Motion::Right, window, cx);
    DeleteWordBackward => |this, window, cx| this.erase(Motion::WordLeft, window, cx);
    DeleteWordForward => |this, window, cx| this.erase(Motion::WordRight, window, cx);
    DeleteToLineStart => |this, window, cx| this.erase(Motion::LineStart, window, cx);
    DeleteToLineEnd => |this, window, cx| this.erase(Motion::LineEnd, window, cx);
    Transpose => |this, window, cx| {
        if this.editable && this.buffer.transpose() { this.changed(window, cx) } else { window.play_system_bell() }
    };
    Undo => |this, window, cx| {
        if this.editable && this.buffer.undo() {
            this.changed(window, cx)
        } else if this.passes_on {
            cx.propagate()
        } else {
            window.play_system_bell()
        }
    };
    Redo => |this, window, cx| {
        if this.editable && this.buffer.redo() { this.changed(window, cx) } else { window.play_system_bell() }
    };
    Copy => |this, _window, cx| this.copy_selection(cx);
    Cut => |this, window, cx| {
        if !this.editable || this.hidden() { return this.copy_selection(cx) }
        if let Some(cut) = this.buffer.cut() {
            cx.write_to_clipboard(ClipboardItem::new_string(cut));
            this.changed(window, cx);
        }
    };
    Paste => |this, window, cx| {
        if let (true, Some(text)) = (this.editable, cx.read_from_clipboard().and_then(|item| item.text())) {
            this.buffer.paste(&text);
            this.changed(window, cx);
        }
    };
    ShowCharacterPalette => |_this, window, _cx| window.show_character_palette();
    Submit => |this, window, cx| {
        if !this.multiline { return cx.emit(FieldEvent::Submit) }
        if this.editable && this.buffer.insert("\n") { this.changed(window, cx) }
    };
    SubmitAlternate => |this, _window, cx| {
        cx.emit(if this.hands_keys { FieldEvent::Key(FieldKey::CommandReturn) } else { FieldEvent::Submit })
    };
    Cancel => |_this, _window, cx| cx.emit(FieldEvent::Cancel);
    NextField => |this, window, cx| {
        if this.hands_keys { cx.emit(FieldEvent::Key(FieldKey::Tab)) } else { window.focus_next(cx) }
    };
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.buffer.range_from_utf16(&range_utf16);
        actual_range.replace(self.buffer.range_to_utf16(&range));
        Some(self.buffer.text()[range].to_string())
    }

    fn selected_text_range(&mut self, _ignore: bool, _window: &mut Window, _cx: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.buffer.range_to_utf16(&self.buffer.selection()), reversed: self.buffer.reversed() })
    }

    fn set_selected_text_range(&mut self, range_utf16: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.buffer.range_from_utf16(&range_utf16);
        self.buffer.select(range);
        self.touched(window, cx);
    }

    fn text_length_utf16(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text().encode_utf16().count())
    }

    fn marked_text_range(&self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer.marked().map(|range| self.buffer.range_to_utf16(&range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.unmark();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable {
            return;
        }
        let range = range_utf16.map(|range| self.buffer.range_from_utf16(&range));
        // Typing what it expected leaves the rest of the completion.
        let through = range.is_none() && !new_text.is_empty();
        let rest = self.completion().strip_prefix(new_text).filter(|_| through).unwrap_or_default().to_owned();
        self.buffer.replace(range, new_text);
        self.changed(window, cx);
        self.completion = rest.into();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable {
            return;
        }
        let range = range_utf16.map(|range| self.buffer.range_from_utf16(&range));
        // The selection inside the new text, from UTF-16 to bytes of it.
        let selected = new_selected_range_utf16.map(|s| {
            let to_bytes = |units: usize| {
                let mut bytes = 0;
                let mut seen = 0;
                for ch in new_text.chars() {
                    if seen >= units {
                        break;
                    }
                    seen += ch.len_utf16();
                    bytes += ch.len_utf8();
                }
                bytes
            };
            to_bytes(s.start)..to_bytes(s.end)
        });
        self.buffer.replace_and_mark(range, new_text, selected);
        self.changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if self.multiline {
            let range = self.buffer.range_from_utf16(&range_utf16);
            let row = self.line_at(range.start);
            let (start, line) = self.last_lines.get(row)?;
            let top = bounds.top() + self.last_line_height * row as f32;
            let end = range.end.min(start + line.text.len());
            return Some(Bounds::from_corners(
                point(bounds.left() + line.x_for_index(range.start - start), top),
                point(bounds.left() + line.x_for_index(end - start), top + self.last_line_height),
            ));
        }
        let range = self.buffer.range_from_utf16(&range_utf16);
        let left = bounds.left() - self.scroll_x;
        Some(Bounds::from_corners(
            point(left + self.x_of(range.start)?, bounds.top()),
            point(left + self.x_of(range.end)?, bounds.bottom()),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx).into_iter().collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let local = self.last_bounds?.localize(&point)?;
        if self.multiline {
            let bounds = self.last_bounds?;
            return Some(self.buffer.offset_to_utf16(self.index_for_mouse_position(local + bounds.origin)));
        }
        if self.secret.is_none() {
            self.current_layout()?;
        }
        Some(self.buffer.offset_to_utf16(self.index_at(local.x + self.scroll_x)?))
    }
}

struct TextElement {
    input: Entity<TextField>,
}

/// A word typed in secret, as it draws in one frame.
struct SecretLine {
    marks: Vec<secret::Mark>,
    size: Pixels,
    run: TextRun,
    /// Under what an input method is still composing.
    composing: Option<PaintQuad>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    secret: Option<SecretLine>,
    /// How wide all of it is.
    width: Pixels,
    origin_x: Pixels,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    /// A multiline field's lines, with where each starts, and its selection.
    lines: Vec<(usize, ShapedLine)>,
    washes: Vec<PaintQuad>,
}

/// Where each line of `text` starts.
fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect()
}

impl TextElement {
    /// A multiline field: each line shaped on its own, the selection lit
    /// line by line, the caret on its line. Long lines are clipped.
    fn prepaint_lines(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> PrepaintState {
        let theme = theme(cx);
        let input = self.input.read(cx);
        let text = input.buffer.text().to_owned();
        let selection = input.buffer.selection();
        let cursor = input.buffer.cursor();
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = window.line_height();
        let (display, ink) = if text.is_empty() {
            (input.placeholder.to_string(), color(theme.colors.get(input.hint)))
        } else {
            (text.clone(), color(theme.colors.get(Role::TextPrimary)))
        };
        let starts = line_starts(&display);
        let mut lines = Vec::new();
        let mut washes = Vec::new();
        let mut caret = None;
        for (row, start) in starts.iter().enumerate() {
            let end = starts.get(row + 1).map_or(display.len(), |next| next - 1);
            let piece = SharedString::from(display[*start..end].to_owned());
            let run = TextRun {
                len: piece.len(),
                font: style.font(),
                color: ink,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(piece, font_size, &[run], None);
            let top = bounds.top() + line_height * row as f32;
            if !text.is_empty() && !selection.is_empty() && selection.start <= end && selection.end > *start {
                let from = selection.start.max(*start) - start;
                let to = selection.end.min(end) - start;
                // A selected line break shows as a little room after the line.
                let tail = if selection.end > end { pt(geometry::CARET * 3.0) } else { px(0.0) };
                washes.push(fill(
                    Bounds::from_corners(
                        point(bounds.left() + shaped.x_for_index(from), top),
                        point(bounds.left() + shaped.x_for_index(to) + tail, top + line_height),
                    ),
                    color(theme.colors.get(Role::TextSelection)),
                ));
            }
            if selection.is_empty() && cursor >= *start && cursor <= end && caret.is_none() {
                let x = if text.is_empty() { px(0.0) } else { shaped.x_for_index(cursor - start) };
                caret = Some(fill(
                    Bounds::new(point(bounds.left() + x, top), size(pt(geometry::CARET), line_height)),
                    color(theme.colors.get(Role::TextPrimary)),
                ));
            }
            lines.push((*start, shaped));
        }
        PrepaintState {
            line: None,
            secret: None,
            width: bounds.size.width,
            origin_x: bounds.left(),
            cursor: caret,
            selection: None,
            lines,
            washes,
        }
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let input = self.input.read(cx);
        let lines = if input.multiline { input.buffer.text().split('\n').count().max(1) } else { 1 };
        style.size.height = (window.line_height() * lines as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        if self.input.read(cx).multiline {
            return self.prepaint_lines(bounds, window, cx);
        }
        let theme = theme(cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let input = self.input.read(cx);
        let content = SharedString::from(input.buffer.text().to_owned());
        let selection = input.buffer.selection();
        let cursor = input.buffer.cursor();
        let marked = input.buffer.marked();
        let mut scroll_x = input.scroll_x;
        let inks = input.ink.unwrap_or_else(|| FieldInk {
            text: color(theme.colors.get(Role::TextPrimary)),
            placeholder: color(theme.colors.get(input.hint)),
            caret: color(theme.colors.get(Role::TextPrimary)),
            selection: color(theme.colors.get(Role::TextSelection)),
        });
        let rest = input.completion();
        let plain = if input.refused { color(theme.colors.get(Role::TextDanger)) } else { inks.text };
        let hidden = input.secret.is_some();
        let (display, ink) = if content.is_empty() {
            (input.placeholder.clone(), inks.placeholder)
        } else if hidden {
            (SharedString::default(), plain)
        } else if !rest.is_empty() {
            (SharedString::from(format!("{content}{rest}")), inks.text)
        } else {
            (content.clone(), plain)
        };
        let run = TextRun {
            len: display.len(),
            font: style.font(),
            color: ink,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let composing = marked.clone().filter(|_| hidden);
        let secret_run = TextRun { color: plain, ..run.clone() };
        let runs = match marked.filter(|_| !content.is_empty() && !hidden) {
            Some(marked) => [
                TextRun { len: marked.start, ..run.clone() },
                TextRun {
                    len: marked.end - marked.start,
                    underline: Some(UnderlineStyle { color: Some(ink), thickness: pt(geometry::HAIRLINE), wavy: false }),
                    ..run.clone()
                },
                TextRun { len: display.len() - marked.end, ..run },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect(),
            None => vec![run],
        };
        let line = window.text_system().shape_line(display, font_size, &runs, None);
        if hidden {
            self.input.update(cx, |input, _| {
                if let Some(secret) = &mut input.secret {
                    secret.measure(font_size, &secret_run, window);
                }
            });
        }
        let input = self.input.read(cx);
        let rest = input.completion();
        let (long, line_width) = match &input.secret {
            Some(secret) if !content.is_empty() => (content.len(), pt(secret.width())),
            _ => (line.text.len(), line.width),
        };
        let x_of = |index: usize| match &input.secret {
            Some(_) => input.x_of(index).unwrap_or_default(),
            None => line.x_for_index(index),
        };

        // Selecting a long address should show the site, not its final
        // query parameters. Drag selections still follow the moving end.
        let show_start = !input.is_selecting && selection == (0..long);
        let selection = if rest.is_empty() { selection } else { cursor..long };
        let caret_x = if content.is_empty() { px(0.0) } else { x_of(cursor) };
        let width = bounds.size.width;
        let room = (width - pt(geometry::CARET)).max(px(0.0));
        if show_start {
            scroll_x = px(0.0);
        } else if caret_x - scroll_x > room {
            scroll_x = caret_x - room;
        } else if caret_x < scroll_x {
            scroll_x = caret_x;
        }
        scroll_x = scroll_x.min((line_width - room).max(px(0.0))).max(px(0.0));
        // Keep the offset in the same coordinate system as hit testing and IME ranges.
        if style.text_align == gpui::TextAlign::Center && line_width < room {
            scroll_x = (line_width - room) / 2.0;
        }
        let origin_x = bounds.left() - scroll_x;

        let (selection, cursor) = if selection.is_empty() || content.is_empty() {
            let caret = fill(
                Bounds::new(point(origin_x + caret_x, bounds.top()), size(pt(geometry::CARET), bounds.size.height)),
                inks.caret,
            );
            (None, Some(caret))
        } else {
            let wash = fill(
                Bounds::from_corners(
                    point(origin_x + x_of(selection.start), bounds.top()),
                    point(origin_x + x_of(selection.end), bounds.bottom()),
                ),
                inks.selection,
            );
            (Some(wash), None)
        };
        let secret = input.secret.as_ref().map(|secret| SecretLine {
            marks: secret.marks(scroll_x.into(), (scroll_x + width).into()),
            size: font_size,
            composing: composing.map(|range| {
                let foot = bounds.bottom() - pt(geometry::HAIRLINE);
                let (from, to) = (point(origin_x + x_of(range.start), foot), point(origin_x + x_of(range.end), bounds.bottom()));
                fill(Bounds::from_corners(from, to), plain)
            }),
            run: secret_run,
        });
        self.input.update(cx, |input, _| input.scroll_x = scroll_x);
        PrepaintState {
            line: Some(line),
            secret,
            width: line_width,
            origin_x,
            cursor,
            selection,
            lines: Vec::new(),
            washes: Vec::new(),
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (focus_handle, caret_on) = {
            let input = self.input.read(cx);
            (input.focus_handle.clone(), input.caret_on)
        };
        window.handle_input(&focus_handle, ElementInputHandler::new(bounds, self.input.clone()), cx);
        if prepaint.line.is_none() {
            let line_height = window.line_height();
            let lines = std::mem::take(&mut prepaint.lines);
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                if focus_handle.is_focused(window) {
                    for wash in prepaint.washes.drain(..) {
                        window.paint_quad(wash);
                    }
                }
                for (row, (_, line)) in lines.iter().enumerate() {
                    let top = bounds.top() + line_height * row as f32;
                    let _ = line.paint(point(bounds.left(), top), line_height, gpui::TextAlign::Left, None, window, cx);
                }
                if focus_handle.is_focused(window)
                    && window.is_window_active()
                    && caret_on
                    && let Some(cursor) = prepaint.cursor.take()
                {
                    window.paint_quad(cursor);
                }
            });
            let shown_text = self.input.read(cx).buffer.text().is_empty();
            self.input.update(cx, |input, _| {
                // The placeholder's lines say nothing about the text's.
                input.last_lines = if shown_text { lines.into_iter().take(1).collect() } else { lines };
                input.last_line_height = line_height;
                input.last_bounds = Some(bounds);
            });
            return;
        }
        let Some(line) = prepaint.line.take() else { return };
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            let input = self.input.read(cx);
            let fade = prepaint.width > bounds.size.width
                && !input.is_selecting
                && !input.buffer.text().is_empty()
                && input.buffer.selection() == (0..input.buffer.text().len());
            // Text only looks selected where typing would replace it.
            let held = focus_handle.is_focused(window);
            let mut paint = |window: &mut Window| {
                if let Some(selection) = prepaint.selection.take().filter(|_| held) {
                    window.paint_quad(selection)
                }
                let _ = line.paint(
                    point(prepaint.origin_x, bounds.top()),
                    window.line_height(),
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
                if let Some(secret) = prepaint.secret.take() {
                    let origin = point(prepaint.origin_x, bounds.top());
                    secret::paint(&secret.marks, origin, window.line_height(), secret.size, &secret.run, window, cx);
                    if let Some(composing) = secret.composing {
                        window.paint_quad(composing);
                    }
                }
            };
            // Fade only a clipped full selection, never the active caret.
            if fade {
                window.with_fade_mask(
                    gpui::FadeMask {
                        bounds,
                        edge: gpui::FadeEdge::Trailing,
                        length: pt(crate::fade::FADE_LENGTH).min(bounds.size.width),
                    },
                    paint,
                );
            } else {
                paint(window);
            }
            if focus_handle.is_focused(window)
                && window.is_window_active()
                && caret_on
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });
        self.input.update(cx, |input, _| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
        });
    }
}

impl EventEmitter<FieldEvent> for TextField {}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        if focused != self.was_focused {
            self.was_focused = focused;
            cx.emit(if focused { FieldEvent::Focused } else { FieldEvent::Blurred });
        }
        let reduce = theme(cx).reduce_motion;
        if let Some(secret) = &mut self.secret {
            // Nobody looks at a window in the background: what was shown in
            // it is hidden again.
            if !window.is_window_active() {
                secret.show(false, Instant::now());
            }
            if secret.tick(reduce, Instant::now()) {
                window.request_animation_frame();
            }
        }
        // As in AppKit, a window in the background shows no caret.
        if focused && window.is_window_active() {
            self.keep_blinking(window, cx);
        } else {
            self.blink = None;
            self.caret_on = true;
        }
        let element = div()
            .flex()
            .key_context("TextField")
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .w_full()
            .child(TextElement { input: cx.entity() });
        let element = self.on_actions(element, cx);
        div()
            .id("text-field")
            .role(if self.hidden() { AxRole::PasswordInput } else { AxRole::TextInput })
            .aria_label(self.label.clone())
            .w_full()
            .child(element)
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// A field's height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldSize {
    #[default]
    Regular,
    /// The start page's search.
    Large,
}

/// A text field's frame (`Field.tsx`): the frame, not the text, shows
/// hover and focus.
#[derive(IntoElement)]
pub struct Field {
    input: Entity<TextField>,
    icon: Option<SharedString>,
    trailing: Option<gpui::AnyElement>,
    size: FieldSize,
    mono: bool,
    pill: bool,
    command_glass: bool,
    min_height: Option<f32>,
}

debug_fields!(Field { input, icon, size, mono, pill, command_glass, min_height });

impl Field {
    pub fn new(input: Entity<TextField>) -> Self {
        Self {
            input,
            icon: None,
            trailing: None,
            size: FieldSize::Regular,
            mono: false,
            pill: false,
            command_glass: false,
            min_height: None,
        }
    }
    /// At least this tall (a multiline field's room), in points.
    pub fn min_height(mut self, points: f32) -> Self {
        self.min_height = Some(points);
        self
    }
    pub fn icon(mut self, symbol: impl Into<SharedString>) -> Self {
        self.icon = Some(symbol.into());
        self
    }
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }
    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }
    pub fn pill(mut self, pill: bool) -> Self {
        self.pill = pill;
        self
    }
    /// Settings navigation search can carry its own glass on a solid sidebar.
    pub fn command_glass(mut self, enabled: bool) -> Self {
        self.command_glass = enabled;
        self
    }
}

impl RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let field = self.input.read(cx);
        let focused = field.focus_handle.is_focused(window);
        let editable = field.editable;
        let large = self.size == FieldSize::Large;
        let height = if self.pill {
            geometry::CONTROL
        } else if large {
            geometry::START_INPUT
        } else {
            geometry::CONTROL_LARGE
        };
        let focus = field.focus_handle.clone();
        let multiline = field.multiline;
        let eye = eye_button(&self.input, &theme, window, cx);
        let radius = if self.pill { Radius::Pill } else { Radius::Field };
        div()
            .flex()
            .flex_row()
            .when(!multiline, |frame| frame.items_center())
            .when(multiline, |frame| frame.items_start().py(pt(Space::Sm.value())))
            .gap_t(Space::Sm)
            .min_h(pt(self.min_height.unwrap_or(height).max(height)))
            .pad_x(Space::Md)
            .radius(radius)
            .map(|frame| {
                if self.command_glass && theme.glass.on {
                    frame.relative().child(command_plate(radius.value(), &theme))
                } else {
                    frame.fill(if focused { Role::FillFieldFocus } else { Role::FillField }, &theme)
                }
            })
            .border(pt(geometry::HAIRLINE))
            .border_color(color(theme.colors.get(if focused { Role::BorderDefault } else { Role::FillTransparent })))
            .when(!editable, |frame| frame.opacity(opacity::DIM))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&focus, cx))
            .children(self.icon.map(|name| {
                icon(
                    name,
                    Role::IconSecondary,
                    if large { IconSize::Regular } else { IconSize::Small },
                    IconWeight::Medium,
                    &theme,
                    window,
                    cx,
                )
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .type_style(if large { TextVariant::Input } else { TextVariant::Body })
                    .when(self.mono, |text| text.font_family(font::MONO))
                    .child(self.input),
            )
            .children(self.trailing)
            .children(eye)
    }
}

/// The button at the end of a password's field, which shows what was typed.
fn eye_button(
    input: &Entity<TextField>,
    theme: &merlin_theme::Theme,
    window: &mut Window,
    cx: &mut App,
) -> Option<impl IntoElement + use<>> {
    let (open, editable, id) = {
        let field = input.read(cx);
        (field.secret.as_ref()?.open(), field.editable, ElementId::from(("show-typed", input.entity_id())))
    };
    let art = secret::eye((id.clone(), "lid"), open, IconSize::Regular.points(), Role::IconSecondary, theme, window, cx);
    let input = input.clone();
    let button = IconButton::new(id, if open { "Hide what you typed" } else { "Show what you typed" }, "eye")
        .size(IconButtonSize::Small)
        .art(art)
        .disabled(!editable)
        .on_click(move |_, _, cx| input.update(cx, |field, cx| field.reveal(!field.revealed(), cx)));
    // It sits closer to the edge than words do.
    Some(div().flex_none().mr(pt(Space::Xs.value() - Space::Md.value())).child(button))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_starts_after_a_break() {
        assert_eq!(line_starts(""), [0]);
        assert_eq!(line_starts("a\nbc\n"), [0, 2, 5]);
    }

    #[test]
    fn the_caret_blinks_at_the_system_rate() {
        assert_eq!(duration::CARET_BLINK.as_millis(), 530);
    }
}
