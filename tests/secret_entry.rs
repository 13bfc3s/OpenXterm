//! A password field: what is typed stays out of the toolkit's hands.

use eframe::egui::{self, Event, Key, Modifiers};
use openxterm::secret_entry::SecretEntry;

const PASSWORD: &str = "pass wörd-每次";

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// A focused password field, with one frame for each of `events`.
fn type_into(entry: &mut SecretEntry, events: impl IntoIterator<Item = Event>) -> egui::Context {
    let ctx = egui::Context::default();
    let id = egui::Id::unique("password");
    let first = std::iter::once(None);
    for (at, event) in first.chain(events.into_iter().map(Some)).enumerate() {
        let input = egui::RawInput {
            // Far enough apart for egui to keep each as a step to undo.
            time: Some(at as f64 * 10.0),
            events: event.into_iter().collect(),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.add(entry.field().id(id)).request_focus();
        });
        output.textures_delta.clear();
    }
    ctx
}

fn typed(text: &str) -> Vec<Event> {
    text.chars().map(|c| Event::Text(c.to_string())).collect()
}

#[test]
fn what_is_typed_and_pasted_arrives() {
    let mut entry = SecretEntry::default();
    type_into(&mut entry, typed(PASSWORD));
    assert_eq!(entry.take().expose(), PASSWORD);
    assert!(entry.is_empty());

    type_into(&mut entry, [Event::Paste(PASSWORD.to_string())]);
    assert_eq!(entry.secret().expose(), PASSWORD);
    entry.clear();
    assert!(entry.is_empty());
    assert_eq!(entry.take().expose(), "");
}

#[test]
fn it_is_edited_where_the_cursor_is() {
    let mut entry = SecretEntry::from("pässword");
    let mut events = vec![key(Key::End, Modifiers::NONE)];
    events.extend([(); 3].map(|()| key(Key::ArrowLeft, Modifiers::NONE)));
    events.push(key(Key::Backspace, Modifiers::NONE));
    events.push(Event::Text("每".to_string()));
    events.push(key(Key::Delete, Modifiers::NONE));
    type_into(&mut entry, events);
    assert_eq!(entry.take().expose(), "päss每rd");
}

/// Dots have no words, so the keys for a word take all that is on their side.
#[test]
fn deleting_a_word_deletes_up_to_the_end() {
    let back = key(Key::Backspace, Modifiers::CTRL | Modifiers::COMMAND);
    let mut entry = SecretEntry::from("two words");
    type_into(&mut entry, [key(Key::End, Modifiers::NONE), back]);
    assert!(entry.is_empty());
}

/// egui keeps the texts a field had, for Ctrl+Z. It has only the dots.
#[test]
fn undo_brings_nothing_back() {
    let undo = key(Key::Z, Modifiers::CTRL | Modifiers::COMMAND);
    let mut entry = SecretEntry::default();
    let mut events = typed("secret");
    events.push(undo);
    type_into(&mut entry, events);
    assert_eq!(entry.take().expose(), "secret");
}

/// Nothing egui remembers about the field between frames names the password.
#[test]
fn the_toolkit_never_has_the_text() {
    let mut entry = SecretEntry::default();
    let ctx = type_into(&mut entry, typed(PASSWORD));
    let state = egui::TextEdit::load_state(&ctx, egui::Id::unique("password")).unwrap();
    let mut undoer = state.undoer();
    let mut version = (Default::default(), String::new());
    let mut versions = 0;
    while let Some(earlier) = undoer.undo(&version).cloned() {
        assert!(earlier.1.chars().all(|c| c == '•'), "{:?}", earlier.1);
        version = earlier;
        versions += 1;
    }
    assert!(versions > 1, "{versions}");
    assert!(!format!("{entry:?}").contains("wörd"));
}
