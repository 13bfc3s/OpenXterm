use eframe::egui::Sense;
use openxterm::native_window::{copy_terminal_selection_on_release, terminal_selection_sense};
use openxterm::term_screen::TerminalBuffer;

#[test]
fn terminal_selection_claims_pointer_drag_gestures() {
    assert_eq!(terminal_selection_sense(), Sense::click_and_drag());
}

#[test]
fn releasing_a_non_empty_drag_requests_the_selected_text_for_the_clipboard() {
    let mut terminal = TerminalBuffer::new(20, 2);
    terminal.feed(b"hello world");

    assert_eq!(
        copy_terminal_selection_on_release(true, true, (0, 0), (0, 4), || {
            terminal.screen().text_in_range((0, 0), (0, 4))
        }),
        Some("hello".to_string())
    );
}

#[test]
fn copy_on_select_ignores_active_drags_empty_ranges_and_disabled_preferences() {
    let mut terminal = TerminalBuffer::new(20, 2);
    terminal.feed(b"hello world");

    assert_eq!(
        copy_terminal_selection_on_release(true, false, (0, 0), (0, 4), || {
            terminal.screen().text_in_range((0, 0), (0, 4))
        }),
        None,
        "an active drag must not publish partial text"
    );
    assert_eq!(
        copy_terminal_selection_on_release(true, true, (0, 0), (0, 0), || {
            terminal.screen().text_in_range((0, 0), (0, 0))
        }),
        None,
        "a click without a range must not clobber the clipboard"
    );
    assert_eq!(
        copy_terminal_selection_on_release(false, true, (0, 0), (0, 4), || {
            terminal.screen().text_in_range((0, 0), (0, 4))
        }),
        None,
        "the preference remains user-configurable"
    );
}
