//! Tests for `openxterm::controllers::settings_layout`.

use openxterm::controllers::settings_layout::{
    card_columns, nav_shows_names, page_width, row_shape, RowShape, CARD_GAP, FULL_NAV_MIN_WINDOW,
    FULL_NAV_WIDTH, MAX_PAGE_WIDTH, MIN_CARD_WIDTH, MIN_ROW_TEXT, ROW_GAP,
};

#[test]
fn the_page_list_drops_its_names_before_it_squeezes_the_page() {
    assert!(nav_shows_names(860.0));
    assert!(!nav_shows_names(400.0));
    // With names showing at the narrowest width that has them, a page still
    // fits a row's words beside an ordinary control.
    let page = FULL_NAV_MIN_WINDOW - FULL_NAV_WIDTH;
    assert!(matches!(row_shape(page, 120.0), RowShape::Beside { .. }));
}

#[test]
fn a_maximized_window_does_not_pull_a_control_away_from_its_words() {
    assert_eq!(page_width(2400.0), MAX_PAGE_WIDTH);
    assert_eq!(page_width(500.0), 500.0);
    assert_eq!(page_width(-3.0), 0.0);
}

#[test]
fn a_control_sits_beside_its_words_only_while_they_stay_readable() {
    assert_eq!(
        row_shape(600.0, 100.0),
        RowShape::Beside {
            text_width: 600.0 - 100.0 - ROW_GAP
        }
    );
    // Exactly enough is enough; a point less is not.
    let just = MIN_ROW_TEXT + ROW_GAP + 200.0;
    assert!(matches!(row_shape(just, 200.0), RowShape::Beside { .. }));
    assert_eq!(row_shape(just - 1.0, 200.0), RowShape::Below);
    // A control wider than the row has nowhere else to go.
    assert_eq!(row_shape(300.0, 400.0), RowShape::Below);
}

#[test]
fn scheme_cards_fill_the_row_without_running_past_it() {
    for width in (60..1600).step_by(7) {
        let width = width as f32;
        let (columns, card) = card_columns(width);
        assert!(columns >= 1);
        let used = columns as f32 * card + CARD_GAP * (columns - 1) as f32;
        assert!(used <= width, "{columns} x {card} is wider than {width}");
        // Whatever is left over is rounding, never room for part of a card.
        assert!(width - used < columns as f32 + 1.0, "{width}: {used} used");
        if columns > 1 {
            assert!(card >= MIN_CARD_WIDTH, "{width}: cards of {card}");
        }
    }
}
