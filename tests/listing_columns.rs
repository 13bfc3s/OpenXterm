use openxterm::controllers::listing_columns::{listing_columns, Column};

const SPACING: f32 = 12.0;

fn width_of(columns: &[Column]) -> f32 {
    columns.iter().map(|column| column.width()).sum::<f32>()
        + SPACING * (columns.len().saturating_sub(1)) as f32
}

#[test]
fn a_wide_listing_shows_every_column_in_order() {
    assert_eq!(listing_columns(2000.0, SPACING), Column::ALL.to_vec());
}

#[test]
fn the_default_sidebar_keeps_name_and_size() {
    assert_eq!(
        listing_columns(225.0, SPACING),
        [Column::Name, Column::Size]
    );
}

#[test]
fn columns_go_one_at_a_time_permissions_first_then_type_then_modified_then_size() {
    let all = width_of(&Column::ALL);
    let steps = [
        (all, Column::ALL.to_vec()),
        (
            all - 1.0,
            vec![Column::Name, Column::Size, Column::Type, Column::Modified],
        ),
        (
            width_of(&[Column::Name, Column::Size, Column::Type, Column::Modified]) - 1.0,
            vec![Column::Name, Column::Size, Column::Modified],
        ),
        (
            width_of(&[Column::Name, Column::Size, Column::Modified]) - 1.0,
            vec![Column::Name, Column::Size],
        ),
        (
            width_of(&[Column::Name, Column::Size]) - 1.0,
            vec![Column::Name],
        ),
    ];
    for (width, expected) in steps {
        assert_eq!(listing_columns(width, SPACING), expected, "at {width}");
    }
}

#[test]
fn the_name_stays_however_narrow() {
    assert_eq!(listing_columns(0.0, SPACING), [Column::Name]);
}

#[test]
fn every_column_has_its_header() {
    let titles: Vec<&str> = Column::ALL.iter().map(|column| column.title()).collect();
    assert_eq!(titles, ["Name", "Size", "Type", "Modified", "Permissions"]);
}
