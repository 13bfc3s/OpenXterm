//! What is typed into a password field, kept from the toolkit that draws it.
//!
//! egui copies the text of a field several times in every frame, and keeps
//! earlier versions of it for undo, in a password field too. So it is given the
//! dots as the field's text, and its edits are made to the password here.

use std::fmt::{Debug, Formatter};
use std::ops::Range;

use eframe::egui::text::{CCursor, CharIndex};
use eframe::egui::{TextBuffer, TextEdit};
use zeroize::{Zeroize, Zeroizing};

use crate::credentials::CredentialSecret;

const DOT: char = '•';

#[derive(Clone, Default, Eq, PartialEq)]
pub struct SecretEntry {
    typed: Zeroizing<String>,
    /// One [`DOT`] for each character of `typed`.
    dots: String,
}

impl SecretEntry {
    pub fn is_empty(&self) -> bool {
        self.typed.is_empty()
    }

    /// The field to type it into.
    pub fn field(&mut self) -> TextEdit<'_> {
        TextEdit::singleline(self).password(true)
    }

    /// A copy of what was typed, without the line ends a paste can bring.
    pub fn secret(&self) -> CredentialSecret {
        CredentialSecret::new(self.typed.trim_end_matches(['\r', '\n']))
    }

    /// What was typed. The field is empty afterwards.
    pub fn take(&mut self) -> CredentialSecret {
        self.dots.clear();
        CredentialSecret::new(std::mem::take(&mut *self.typed))
    }

    pub fn clear(&mut self) {
        self.dots.clear();
        self.typed.zeroize();
    }

    /// Put `text` in the place of `bytes`.
    ///
    /// In a new buffer, so that the old one is wiped whole. Growing in place
    /// can move the text and leave a copy behind, and shortening in place
    /// leaves the end of it in the buffer.
    fn replace(&mut self, bytes: Range<usize>, text: &str) {
        let (before, after) = (&self.typed[..bytes.start], &self.typed[bytes.end..]);
        let length = before.len() + text.len() + after.len();
        let mut edited = Zeroizing::new(String::with_capacity(length));
        for part in [before, text, after] {
            edited.push_str(part);
        }
        self.dots = edited.chars().map(|_| DOT).collect();
        self.typed = edited;
    }

    fn byte(&self, character: CharIndex) -> usize {
        self.typed
            .char_indices()
            .nth(character.0)
            .map_or(self.typed.len(), |(byte, _)| byte)
    }
}

impl From<&str> for SecretEntry {
    fn from(text: &str) -> Self {
        let mut entry = Self::default();
        entry.insert_text(text, CharIndex(0));
        entry
    }
}

impl Debug for SecretEntry {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

impl TextBuffer for SecretEntry {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        &self.dots
    }

    fn insert_text(&mut self, text: &str, at: CharIndex) -> usize {
        let at = self.byte(at);
        self.replace(at..at, text);
        text.chars().count()
    }

    fn delete_char_range(&mut self, range: Range<CharIndex>) {
        self.replace(self.byte(range.start)..self.byte(range.end), "");
    }

    /// Undo and redo bring back dots, and there is no password to go with them.
    fn replace_with(&mut self, _dots: &str) {}

    /// There are no words to be seen in a row of dots.
    fn delete_previous_word(&mut self, cursor: CCursor) -> CCursor {
        self.delete_selected_ccursor_range([CCursor::new(CharIndex(0)), cursor])
    }

    fn delete_next_word(&mut self, cursor: CCursor) -> CCursor {
        let end = CCursor::new(CharIndex(self.typed.chars().count()));
        self.delete_selected_ccursor_range([cursor, end])
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Self>()
    }
}
