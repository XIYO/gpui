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
//!
//! This is the order, kept apart from UIKit so that it can be tested on any
//! host. The text input view implements [`ReturnTarget`] over UIKit.

/// Whether `text`, which UIKit inserts, is the return key: one line break and
/// nothing else. A paste or a dictated sentence that contains line breaks is
/// text.
pub(crate) fn is_return(text: &str) -> bool {
    matches!(text, "\n" | "\r" | "\r\n")
}

/// What the return key acts on.
pub(crate) trait ReturnTarget {
    /// Commits the text an input method is composing, keeping it, and does
    /// nothing when it composes nothing.
    fn commit_composition(&mut self);

    /// Presses Enter through GPUI's key dispatch.
    fn press_enter(&mut self);
}

/// Delivers the return key to `target`.
///
/// An input method's composition is committed first, as a macOS input method
/// commits before it hands Return back to the key bindings, so the bindings
/// see the whole text. Enter then goes through the key bindings, once.
pub(crate) fn press_return(target: &mut impl ReturnTarget) {
    target.commit_composition();
    target.press_enter();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text input that records what the return key did to it.
    #[derive(Default)]
    struct Recorder {
        text: String,
        composing: Option<&'static str>,
        steps: Vec<String>,
    }

    impl ReturnTarget for Recorder {
        fn commit_composition(&mut self) {
            if let Some(composing) = self.composing.take() {
                self.text.push_str(composing);
                self.steps.push(format!("commit {composing}"));
            }
        }

        fn press_enter(&mut self) {
            self.steps.push(format!("enter with {:?}", self.text));
        }
    }

    #[test]
    fn a_line_break_alone_is_the_return_key() {
        assert!(is_return("\n"));
        assert!(is_return("\r"));
        assert!(is_return("\r\n"));
        assert!(!is_return(""));
        assert!(!is_return("a"));
        assert!(!is_return("a\n"));
        assert!(!is_return("\n\n"));
        assert!(!is_return("first\nsecond"));
    }

    #[test]
    fn the_return_key_is_one_enter_and_no_text() {
        let mut input = Recorder {
            text: "search".to_owned(),
            ..Recorder::default()
        };
        press_return(&mut input);
        assert_eq!(input.steps, ["enter with \"search\""]);
        assert_eq!(input.text, "search");
    }

    /// A Korean input method composes a syllable as marked text. Return commits
    /// it first, so the bindings see the whole text, and presses Enter once.
    #[test]
    fn a_composition_is_committed_before_enter() {
        let mut input = Recorder {
            text: "사".to_owned(),
            composing: Some("선"),
            ..Recorder::default()
        };
        press_return(&mut input);
        assert_eq!(input.steps, ["commit 선", "enter with \"사선\""]);
        assert_eq!(input.text, "사선");
    }
}
