use openxterm::controllers::dialog_focus::{
    choice_step, default_button, focus_after, tab_wraps_to, Dialog, DialogButton, KeyboardOwner,
    RingEnd,
};

#[test]
fn an_irreversible_answer_is_never_the_default() {
    for dialog in [
        Dialog::RiskyPaste,
        Dialog::DeleteRemote,
        Dialog::DeleteLocal,
        Dialog::DeleteSession,
        Dialog::EditConflict,
    ] {
        assert_eq!(default_button(dialog), DialogButton::Cancel, "{dialog:?}");
    }
}

#[test]
fn quit_asked_for_by_name_defaults_to_quitting() {
    assert_eq!(default_button(Dialog::Quit), DialogButton::Confirm);
}

#[test]
fn the_keyboard_goes_back_where_it_came_from() {
    assert_eq!(
        focus_after(KeyboardOwner::RemoteFiles, true),
        Some(KeyboardOwner::RemoteFiles)
    );
    assert_eq!(
        focus_after(KeyboardOwner::Terminal, true),
        Some(KeyboardOwner::Terminal)
    );
    assert_eq!(
        focus_after(KeyboardOwner::Sessions, false),
        Some(KeyboardOwner::Sessions)
    );
}

#[test]
fn from_anywhere_else_it_goes_to_the_terminal_if_there_is_one() {
    assert_eq!(
        focus_after(KeyboardOwner::Other, true),
        Some(KeyboardOwner::Terminal)
    );
    assert_eq!(focus_after(KeyboardOwner::Other, false), None);
    assert_eq!(focus_after(KeyboardOwner::Terminal, false), None);
}

#[test]
fn the_session_editor_starts_where_the_next_answer_goes() {
    use openxterm::controllers::dialog_focus::{editor_focus, EditorFocus};
    assert_eq!(editor_focus(true, true), EditorFocus::Name);
    assert_eq!(editor_focus(false, false), EditorFocus::TypeTiles);
    assert_eq!(editor_focus(false, true), EditorFocus::FirstField);
}

#[test]
fn arrows_walk_the_search_results_and_back_to_the_field() {
    use openxterm::controllers::dialog_focus::result_step;
    assert_eq!(result_step(None, true, 3), Some(0));
    assert_eq!(result_step(Some(0), true, 3), Some(1));
    assert_eq!(result_step(Some(2), true, 3), Some(2));
    assert_eq!(result_step(Some(1), false, 3), Some(0));
    assert_eq!(result_step(Some(0), false, 3), None);
    assert_eq!(result_step(None, false, 3), None);
    assert_eq!(result_step(None, true, 0), None);
}

#[test]
fn arrows_move_along_the_type_tiles_and_stop_at_the_ends() {
    use openxterm::controllers::dialog_focus::tile_step;
    assert_eq!(tile_step(0, true, 9), 1);
    assert_eq!(tile_step(8, true, 9), 8);
    assert_eq!(tile_step(3, false, 9), 2);
    assert_eq!(tile_step(0, false, 9), 0);
}

#[test]
fn tab_wraps_round_the_dialog_instead_of_leaving_it() {
    // Past the last widget, Tab goes back to the first; before the first,
    // Shift+Tab goes to the last.
    assert_eq!(tab_wraps_to(false, true, false), Some(RingEnd::First));
    assert_eq!(tab_wraps_to(true, false, true), Some(RingEnd::Last));
    // In between, and forward from the first or back from the last, egui
    // moves between the dialog's own widgets.
    assert_eq!(tab_wraps_to(false, false, false), None);
    assert_eq!(tab_wraps_to(false, false, true), None);
    assert_eq!(tab_wraps_to(true, false, false), None);
    assert_eq!(tab_wraps_to(false, true, true), None);
    // A dialog of one widget keeps it either way.
    assert_eq!(tab_wraps_to(true, true, false), Some(RingEnd::First));
    assert_eq!(tab_wraps_to(true, true, true), Some(RingEnd::Last));
}

#[test]
fn arrows_step_a_dropdown_through_its_choices_without_wrapping() {
    assert_eq!(choice_step(Some(0), true, 3), Some(1));
    assert_eq!(choice_step(Some(2), true, 3), Some(2));
    assert_eq!(choice_step(Some(1), false, 3), Some(0));
    assert_eq!(choice_step(Some(0), false, 3), Some(0));
    // A value that is none of the choices (a profile since deleted) starts
    // from the first.
    assert_eq!(choice_step(None, true, 3), Some(0));
    assert_eq!(choice_step(None, false, 3), Some(0));
    assert_eq!(choice_step(None, true, 0), None);
}
