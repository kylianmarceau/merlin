//! A one-line field's text and selection, edited the way macOS fields edit:
//! by character (grapheme), word and line, with undo that keeps a run of
//! typing as one step, and marked text for input methods. Plain state, so
//! every key's behaviour is tested here; `field.rs` draws it.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// Where a key moves the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// One character back (Left, Control-B).
    Left,
    /// One character on (Right, Control-F).
    Right,
    /// To the start of this or the previous word (Option-Left).
    WordLeft,
    /// To the end of this or the next word (Option-Right).
    WordRight,
    /// To the start of the line (Command-Left, Up, Home, Control-A).
    LineStart,
    /// To the end of the line (Command-Right, Down, End, Control-E).
    LineEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditKind {
    Typing,
    Deleting,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    text: String,
    selection: Range<usize>,
    reversed: bool,
}

/// How many steps undo keeps.
const UNDO_LIMIT: usize = 100;

/// A field's text, its selection and its history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextBuffer {
    text: String,
    selection: Range<usize>,
    /// The caret is at the selection's start (it was extended leftwards).
    reversed: bool,
    marked: Option<Range<usize>>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_edit: Option<EditKind>,
}

impl TextBuffer {
    /// `text` with the caret at its end.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self { text, selection: end..end, ..Self::default() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The selection, in bytes.
    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn reversed(&self) -> bool {
        self.reversed
    }

    /// Where the caret is: the end of the selection that moves.
    pub fn cursor(&self) -> usize {
        if self.reversed { self.selection.start } else { self.selection.end }
    }

    /// The text an input method is composing.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection.clone()]
    }

    /// Replaces everything (the owner set it), selecting all of it, and
    /// forgets the history.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.selection = 0..self.text.len();
        self.reversed = false;
        self.marked = None;
        self.undo.clear();
        self.redo.clear();
        self.last_edit = None;
    }

    fn clamp(&self, offset: usize) -> usize {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    }

    /// Puts the caret at `offset`.
    pub fn move_to(&mut self, offset: usize) {
        let offset = self.clamp(offset);
        self.selection = offset..offset;
        self.reversed = false;
        self.last_edit = None;
    }

    /// Extends the selection to `offset` from its fixed end.
    pub fn select_to(&mut self, offset: usize) {
        let offset = self.clamp(offset);
        let anchor = if self.reversed { self.selection.end } else { self.selection.start };
        self.reversed = offset < anchor;
        self.selection = if self.reversed { offset..anchor } else { anchor..offset };
        self.last_edit = None;
    }

    /// Selects `range` with the caret at its end.
    pub fn select(&mut self, range: Range<usize>) {
        self.selection = self.clamp(range.start)..self.clamp(range.end);
        self.reversed = false;
        self.last_edit = None;
    }

    pub fn select_all(&mut self) {
        self.select(0..self.text.len());
    }

    /// Selects the word at `offset`, or the run of spaces or punctuation
    /// there (a double click).
    pub fn select_word_at(&mut self, offset: usize) {
        let offset = self.clamp(offset);
        let range = self
            .text
            .split_word_bound_indices()
            .map(|(start, word)| start..start + word.len())
            .find(|range| range.contains(&offset) || (range.end == offset && offset == self.text.len()))
            .unwrap_or(offset..offset);
        self.select(range);
    }

    fn previous_grapheme(&self, offset: usize) -> usize {
        self.text.grapheme_indices(true).rev().find_map(|(i, _)| (i < offset).then_some(i)).unwrap_or(0)
    }

    fn next_grapheme(&self, offset: usize) -> usize {
        self.text.grapheme_indices(true).find_map(|(i, _)| (i > offset).then_some(i)).unwrap_or(self.text.len())
    }

    fn previous_word(&self, offset: usize) -> usize {
        self.text.unicode_word_indices().rev().find_map(|(i, _)| (i < offset).then_some(i)).unwrap_or(0)
    }

    fn next_word(&self, offset: usize) -> usize {
        self.text
            .unicode_word_indices()
            .find_map(|(i, word)| (i + word.len() > offset).then_some(i + word.len()))
            .unwrap_or(self.text.len())
    }

    /// Where `motion` takes the caret from `offset`.
    pub fn target(&self, motion: Motion, offset: usize) -> usize {
        match motion {
            Motion::Left => self.previous_grapheme(offset),
            Motion::Right => self.next_grapheme(offset),
            Motion::WordLeft => self.previous_word(offset),
            Motion::WordRight => self.next_word(offset),
            Motion::LineStart => 0,
            Motion::LineEnd => self.text.len(),
        }
    }

    /// Moves the caret, or with `extend` the selection's moving end. An
    /// arrow over a selection lands on its edge, as macOS does.
    pub fn motion(&mut self, motion: Motion, extend: bool) {
        if extend {
            self.select_to(self.target(motion, self.cursor()));
            return;
        }
        let to = match motion {
            Motion::Left if !self.selection.is_empty() => self.selection.start,
            Motion::Right if !self.selection.is_empty() => self.selection.end,
            Motion::WordLeft if !self.selection.is_empty() => self.target(motion, self.selection.start),
            Motion::WordRight if !self.selection.is_empty() => self.target(motion, self.selection.end),
            _ => self.target(motion, self.cursor()),
        };
        self.move_to(to);
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { text: self.text.clone(), selection: self.selection.clone(), reversed: self.reversed }
    }

    fn remember(&mut self, kind: EditKind) {
        // A run of typing, or of deleting, undoes as one step.
        if kind != EditKind::Other && self.last_edit == Some(kind) {
            return;
        }
        self.undo.push(self.snapshot());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.last_edit = Some(kind);
    }

    fn splice(&mut self, range: Range<usize>, with: &str) {
        self.text.replace_range(range.clone(), with);
        let caret = range.start + with.len();
        self.selection = caret..caret;
        self.reversed = false;
    }

    /// Types `text` over the selection (or the marked text). Returns
    /// whether anything changed.
    pub fn insert(&mut self, text: &str) -> bool {
        let range = self.marked.take().unwrap_or(self.selection.clone());
        if range.is_empty() && text.is_empty() {
            return false;
        }
        let kind = if text.is_empty() { EditKind::Deleting } else { EditKind::Typing };
        self.remember(if text.contains(' ') && kind == EditKind::Typing && text.len() > 1 { EditKind::Other } else { kind });
        self.splice(range, text);
        true
    }

    /// Pastes: like typing, but a step of its own.
    pub fn paste(&mut self, text: &str) -> bool {
        let text = text.replace(['\n', '\r'], " ");
        self.remember(EditKind::Other);
        let range = self.marked.take().unwrap_or(self.selection.clone());
        self.splice(range, &text);
        self.last_edit = None;
        true
    }

    /// Deletes the selection, or from the caret to where `motion` goes.
    /// Returns `false` when there was nothing to delete (the field beeps).
    pub fn delete(&mut self, motion: Motion) -> bool {
        let range = if self.selection.is_empty() {
            let caret = self.cursor();
            let to = self.target(motion, caret);
            caret.min(to)..caret.max(to)
        } else {
            self.selection.clone()
        };
        if range.is_empty() {
            return false;
        }
        self.remember(EditKind::Deleting);
        self.splice(range, "");
        true
    }

    /// Cuts the selection, returning it.
    pub fn cut(&mut self) -> Option<String> {
        if self.selection.is_empty() {
            return None;
        }
        let cut = self.selected_text().to_string();
        self.remember(EditKind::Other);
        self.splice(self.selection.clone(), "");
        self.last_edit = None;
        Some(cut)
    }

    /// Swaps the characters either side of the caret (Control-T).
    pub fn transpose(&mut self) -> bool {
        if !self.selection.is_empty() || self.text.len() < 2 {
            return false;
        }
        let mut caret = self.cursor();
        if caret == self.text.len() {
            caret = self.previous_grapheme(caret);
        }
        if caret == 0 {
            return false;
        }
        let before = self.previous_grapheme(caret);
        let after = self.next_grapheme(caret);
        let swapped = format!("{}{}", &self.text[caret..after], &self.text[before..caret]);
        self.remember(EditKind::Other);
        self.splice(before..after, &swapped);
        self.last_edit = None;
        true
    }

    /// An input method replaces `range` (or the marked text, or the
    /// selection) with `text`, committing it.
    pub fn replace(&mut self, range: Option<Range<usize>>, text: &str) {
        let range = range.or(self.marked.take()).unwrap_or(self.selection.clone());
        self.marked = None;
        self.remember(EditKind::Typing);
        let range = self.clamp(range.start)..self.clamp(range.end);
        self.splice(range, text);
    }

    /// An input method composes `text` in place of `range` (or the marked
    /// text, or the selection), leaving it marked; `selected` is the
    /// selection inside it.
    pub fn replace_and_mark(&mut self, range: Option<Range<usize>>, text: &str, selected: Option<Range<usize>>) {
        let range = range.or(self.marked.clone()).unwrap_or(self.selection.clone());
        let range = self.clamp(range.start)..self.clamp(range.end);
        if self.marked.is_none() {
            self.remember(EditKind::Other);
            self.last_edit = Some(EditKind::Typing);
        }
        self.text.replace_range(range.clone(), text);
        self.marked = (!text.is_empty()).then(|| range.start..range.start + text.len());
        let inside = selected.map_or(text.len()..text.len(), |s| s.start.min(text.len())..s.end.min(text.len()));
        self.selection = self.clamp(range.start + inside.start)..self.clamp(range.start + inside.end);
        self.reversed = false;
    }

    /// The input method has finished composing; the marked text stays.
    pub fn unmark(&mut self) {
        self.marked = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.text = snapshot.text;
        self.selection = snapshot.selection;
        self.reversed = snapshot.reversed;
        self.marked = None;
        self.last_edit = None;
    }

    /// Takes back the last step (Command-Z).
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else { return false };
        self.redo.push(self.snapshot());
        self.restore(snapshot);
        true
    }

    /// Puts it back (Command-Shift-Z).
    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.redo.pop() else { return false };
        self.undo.push(self.snapshot());
        self.restore(snapshot);
        true
    }

    /// UTF-16 offsets, as AppKit's text input speaks, to bytes.
    pub fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8 = 0;
        let mut utf16 = 0;
        for ch in self.text.chars() {
            if utf16 >= offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }
        utf8
    }

    pub fn offset_to_utf16(&self, offset: usize) -> usize {
        self.text[..self.clamp(offset)].encode_utf16().count()
    }

    pub fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    pub fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, caret: usize) -> TextBuffer {
        let mut buffer = TextBuffer::new(text);
        buffer.move_to(caret);
        buffer
    }

    #[test]
    fn option_arrows_move_by_word_as_macos_does() {
        let mut b = at("hello, wide world", 17);
        b.motion(Motion::WordLeft, false);
        assert_eq!(b.cursor(), 12);
        b.motion(Motion::WordLeft, false);
        assert_eq!(b.cursor(), 7);
        b.motion(Motion::WordLeft, false);
        assert_eq!(b.cursor(), 0);
        b.motion(Motion::WordRight, false);
        assert_eq!(b.cursor(), 5, "to the end of the word, before the comma");
        b.motion(Motion::WordRight, false);
        assert_eq!(b.cursor(), 11);
    }

    #[test]
    fn an_arrow_over_a_selection_lands_on_its_edge() {
        let mut b = at("abcdef", 1);
        b.select_to(4);
        b.motion(Motion::Left, false);
        assert_eq!(b.selection(), 1..1);
        b.select_to(4);
        b.motion(Motion::Right, false);
        assert_eq!(b.selection(), 4..4);
    }

    #[test]
    fn shift_extends_from_the_fixed_end_in_either_direction() {
        let mut b = at("abcdef", 3);
        b.motion(Motion::Left, true);
        b.motion(Motion::Left, true);
        assert_eq!((b.selection(), b.reversed()), (1..3, true));
        b.motion(Motion::LineEnd, true);
        assert_eq!((b.selection(), b.reversed()), (3..6, false));
    }

    #[test]
    fn deleting_by_character_word_and_line() {
        let mut b = at("one two three", 13);
        assert!(b.delete(Motion::WordLeft));
        assert_eq!(b.text(), "one two ");
        assert!(b.delete(Motion::LineStart));
        assert_eq!(b.text(), "");
        assert!(!b.delete(Motion::Left), "nothing left: the field beeps");
        let mut b = at("one two", 0);
        assert!(b.delete(Motion::Right));
        assert_eq!(b.text(), "ne two");
        assert!(b.delete(Motion::LineEnd));
        assert_eq!(b.text(), "");
    }

    #[test]
    fn graphemes_delete_whole() {
        let mut b = TextBuffer::new("e\u{301}👍🏽");
        assert!(b.delete(Motion::Left));
        assert_eq!(b.text(), "e\u{301}");
        assert!(b.delete(Motion::Left));
        assert_eq!(b.text(), "");
    }

    #[test]
    fn typing_undoes_as_one_step_and_redo_puts_it_back() {
        let mut b = TextBuffer::new("");
        for ch in ["h", "i", "!"] {
            b.insert(ch);
        }
        b.delete(Motion::Left);
        b.delete(Motion::Left);
        assert_eq!(b.text(), "h");
        assert!(b.undo());
        assert_eq!(b.text(), "hi!", "the deletes undo together");
        assert!(b.undo());
        assert_eq!(b.text(), "", "the typing undoes together");
        assert!(!b.undo());
        assert!(b.redo());
        assert_eq!(b.text(), "hi!");
        b.insert("x");
        assert!(!b.can_redo(), "a new edit forgets what was undone");
    }

    #[test]
    fn moving_the_caret_starts_a_new_undo_step() {
        let mut b = TextBuffer::new("");
        b.insert("a");
        b.motion(Motion::LineStart, false);
        b.insert("b");
        b.undo();
        assert_eq!(b.text(), "a");
    }

    #[test]
    fn an_input_method_composes_then_commits() {
        let mut b = TextBuffer::new("x");
        b.replace_and_mark(None, "に", None);
        assert_eq!((b.text(), b.marked()), ("xに", Some(1..4)));
        b.replace_and_mark(None, "日本", Some(0..6));
        assert_eq!((b.text(), b.marked(), b.selection()), ("x日本", Some(1..7), 1..7));
        b.replace(None, "日本");
        assert_eq!((b.text(), b.marked(), b.selection()), ("x日本", None, 7..7));
        b.undo();
        assert_eq!(b.text(), "x", "the composition undoes as one step");
    }

    #[test]
    fn paste_flattens_lines_and_cut_returns_the_selection() {
        let mut b = TextBuffer::new("ab");
        b.paste("one\ntwo");
        assert_eq!(b.text(), "abone two");
        b.select(0..2);
        assert_eq!(b.cut().as_deref(), Some("ab"));
        assert_eq!(b.text(), "one two");
        b.undo();
        assert_eq!(b.text(), "abone two");
    }

    #[test]
    fn double_click_selects_a_word_and_control_t_transposes() {
        let mut b = TextBuffer::new("find the cat");
        b.select_word_at(6);
        assert_eq!(b.selected_text(), "the");
        let mut b = at("abc", 2);
        assert!(b.transpose());
        assert_eq!((b.text(), b.cursor()), ("acb", 3));
    }

    #[test]
    fn utf16_offsets_round_trip() {
        let b = TextBuffer::new("a😀b");
        assert_eq!(b.offset_to_utf16(5), 3);
        assert_eq!(b.offset_from_utf16(3), 5);
        assert_eq!(b.range_from_utf16(&(1..3)), 1..5);
    }
}
