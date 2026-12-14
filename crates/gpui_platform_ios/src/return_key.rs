//! The return key, which UIKit delivers to a text input as an inserted line
//! break.
//!
//! UIKit sends no key event for the software keyboard's return key, nor for a
//! hardware keyboard's Return while a text input is first responder: it calls
//! `insertText:` with a line break. GPUI delivers it as an Enter key press
//! instead, as macOS and the web deliver Return, so key bindings decide what
//! it does: a one-line input submits, a multi-line input inserts a line break,
//! a dialog confirms. The line break itself is never inserted as text, as on
//! macOS, where AppKit turns an unhandled Return into a command GPUI ignores.
//! Inserted, it would replace the selection or the composition, and a
//! one-line input, dropping the break, would be left with neither.
//!
//! This is `insertText:`, kept apart from UIKit so that it can be tested on any
//! host. The text input view implements [`TextInput`] over UIKit.

/// What UIKit's `insertText:` acts on.
pub(crate) trait TextInput {
    /// Replaces the composition, or else the selection, with `text`.
    fn replace_text(&mut self, text: &str);

    /// Commits the text an input method is composing, keeping it, and does
    /// nothing when it composes nothing.
    fn commit_composition(&mut self);

    /// Presses Enter through GPUI's key dispatch.
    fn press_enter(&mut self);
}

/// Inserts `text`, which UIKit gives `insertText:`, into `input`, unless it is
/// the return key.
///
/// For the return key an input method's composition is committed first, as a
/// macOS input method commits before it hands Return back to the key bindings,
/// so the bindings see the whole text. Enter then goes through the key
/// bindings, once, and nothing is inserted.
pub(crate) fn insert_text(input: &mut impl TextInput, text: &str) {
    if is_return(text) {
        input.commit_composition();
        input.press_enter();
    } else {
        input.replace_text(text);
    }
}

/// Whether `text` is the return key: one line break and nothing else. A paste
/// or a dictated sentence that contains line breaks is text.
fn is_return(text: &str) -> bool {
    matches!(text, "\n" | "\r" | "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Range;

    /// A one-line input as GPUI Kit's is, which drops the line breaks it is
    /// given, and records what UIKit's calls did to it.
    #[derive(Default)]
    struct OneLine {
        text: String,
        selection: Range<usize>,
        composing: Option<Range<usize>>,
        steps: Vec<String>,
    }

    impl OneLine {
        fn new(text: &str, selection: Range<usize>) -> Self {
            Self {
                text: text.to_owned(),
                selection,
                ..Self::default()
            }
        }
    }

    impl TextInput for OneLine {
        fn replace_text(&mut self, text: &str) {
            let text = text.replace(['\n', '\r'], "");
            let range = self
                .composing
                .take()
                .unwrap_or_else(|| self.selection.clone());
            self.text.replace_range(range.clone(), &text);
            let caret = range.start + text.len();
            self.selection = caret..caret;
            self.steps.push(format!("insert {text:?}"));
        }

        fn commit_composition(&mut self) {
            if let Some(composing) = self.composing.take() {
                self.steps.push(format!("commit {}", &self.text[composing]));
            }
        }

        fn press_enter(&mut self) {
            self.steps.push(format!("enter with {:?}", self.text));
        }
    }

    #[test]
    fn text_is_inserted_over_the_selection() {
        let mut input = OneLine::new("abc", 1..2);
        insert_text(&mut input, "x");
        assert_eq!(input.text, "axc");
        assert_eq!(input.steps, ["insert \"x\""]);
        // Pasted or dictated lines are text, not the return key, even ending
        // in a line break.
        insert_text(&mut input, "one\ntwo");
        insert_text(&mut input, "!\n");
        assert_eq!(input.text, "axonetwo!c");
        assert!(input.steps.iter().all(|step| step.starts_with("insert")));
    }

    #[test]
    fn the_return_key_is_one_enter_and_no_text() {
        for line_break in ["\n", "\r", "\r\n"] {
            let mut input = OneLine::new("search", 6..6);
            insert_text(&mut input, line_break);
            assert_eq!(input.steps, ["enter with \"search\""], "{line_break:?}");
            assert_eq!(input.text, "search");
        }
    }

    /// The selection stays, and so does the text chosen: inserted, the line
    /// break would replace "b", and a one-line input would leave "ac".
    #[test]
    fn the_return_key_keeps_the_selection() {
        let mut input = OneLine::new("abc", 1..2);
        insert_text(&mut input, "\n");
        assert_eq!(input.steps, ["enter with \"abc\""]);
        assert_eq!(input.text, "abc");
        assert_eq!(input.selection, 1..2);
    }

    /// A Korean input method composes a syllable as marked text. Return commits
    /// it first, so the bindings see the whole text, and presses Enter once.
    #[test]
    fn a_composition_is_committed_before_enter() {
        let mut input = OneLine::new("사선", 6..6);
        input.composing = Some(3..6);
        insert_text(&mut input, "\n");
        assert_eq!(input.steps, ["commit 선", "enter with \"사선\""]);
        assert_eq!(input.text, "사선");
        assert_eq!(input.composing, None);
    }
}
