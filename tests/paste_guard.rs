use openxterm::controllers::paste_guard::{paste_preview, paste_warning, review_paste};

#[test]
fn a_single_line_is_pasted_without_asking() {
    assert!(!review_paste("ls -la", false).needs_confirmation());
}

/// Copying a line out of a terminal usually brings its newline along.
#[test]
fn one_line_with_a_trailing_newline_is_not_asked_about() {
    let review = review_paste("make test\n", false);

    assert_eq!(review.lines, 1);
    assert!(!review.needs_confirmation());
}

#[test]
fn several_lines_without_bracketed_paste_are_asked_about() {
    let review = review_paste("cd /tmp\nrm -rf build\n", false);

    assert_eq!(review.lines, 2);
    assert!(review.runs_lines);
    assert!(review.needs_confirmation());
}

#[test]
fn carriage_returns_count_as_line_ends() {
    assert_eq!(review_paste("a\r\nb\rc", false).lines, 3);
}

/// With bracketed paste the shell holds the whole paste for editing, so
/// nothing runs until the user presses Enter.
#[test]
fn several_lines_with_bracketed_paste_go_straight_through() {
    assert!(!review_paste("cd /tmp\nrm -rf build\n", true).needs_confirmation());
}

#[test]
fn control_characters_are_asked_about_even_with_bracketed_paste() {
    let review = review_paste("echo hi\x1b[2J", true);

    assert_eq!(review.invisible, 1);
    assert!(review.needs_confirmation());
}

/// "Trojan Source": a right-to-left override makes the text display in a
/// different order than the shell reads it.
#[test]
fn direction_overrides_are_asked_about() {
    let review = review_paste("echo safe\u{202e}#", true);

    assert_eq!(review.invisible, 1);
}

#[test]
fn tabs_are_ordinary() {
    assert!(!review_paste("a\tb", false).needs_confirmation());
}

#[test]
fn the_preview_shows_invisible_characters_and_counts_what_it_left_out() {
    let (preview, hidden) = paste_preview("one\x1b[31m\ntwo\u{202e}\nthree\nfour\n", 2);

    assert_eq!(preview, "one^[[31m\ntwo<U+202E>");
    assert_eq!(hidden, 2);
}

#[test]
fn the_warning_names_each_reason() {
    let text = paste_warning(&review_paste("a\nb\x07\nc", false));

    assert!(text.contains("3 lines"), "{text}");
    assert!(text.contains("1 invisible"), "{text}");
}
