use openxterm::controllers::split_layout::{
    can_add_pane, can_add_pane_in, can_remove_pane, can_remove_pane_in, clamp_pane_count,
    grid_cells, grid_dims, grid_pane_count, is_single_axis, min_panes_for, next_orientation,
    pane_count_after_add, pane_count_after_remove, pane_count_for, SplitOrientation,
    MAX_SPLIT_PANES, MIN_GRID_CELLS, MIN_SPLIT_PANES,
};

/// Every orientation, so a rule can be asserted over all three at once.
const ALL: [SplitOrientation; 3] = [
    SplitOrientation::Columns,
    SplitOrientation::Rows,
    SplitOrientation::Grid,
];

#[test]
fn the_orientation_cycle_returns_to_where_it_started() {
    let start = SplitOrientation::Columns;
    let second = next_orientation(start);
    let third = next_orientation(second);

    assert_eq!(second, SplitOrientation::Rows);
    assert_eq!(third, SplitOrientation::Grid);
    assert_eq!(
        next_orientation(third),
        start,
        "three presses of one button must come back round"
    );
}

#[test]
fn every_orientation_has_a_distinct_glyph_and_label() {
    let all = [
        SplitOrientation::Columns,
        SplitOrientation::Rows,
        SplitOrientation::Grid,
    ];
    for (index, one) in all.iter().enumerate() {
        for other in &all[index + 1..] {
            assert_ne!(
                one.glyph(),
                other.glyph(),
                "the button is the only thing saying which orientation is on"
            );
            assert_ne!(one.label(), other.label());
        }
    }
}

#[test]
fn three_panes_in_a_grid_is_two_by_two_with_one_cell_blank() {
    // The feature's own example: "if you are in grid orientation and there are
    // fewer panes than 4 leave the missing panes blank".
    assert_eq!(grid_dims(3), (2, 2));
    assert_eq!(grid_cells(3), 4);
    assert_eq!(
        grid_cells(3) - 3,
        1,
        "the fourth cell is drawn, and it is blank"
    );
}

#[test]
fn grid_cells_never_lose_a_pane() {
    for count in 1..=MAX_SPLIT_PANES {
        let (rows, columns) = grid_dims(count);
        assert!(
            rows * columns >= count,
            "{count} panes need at least {count} cells, got {rows}x{columns}"
        );
        assert!(
            rows * columns < count + columns || rows * columns == MIN_GRID_CELLS,
            "{count} panes in {rows}x{columns} leaves a whole empty row"
        );
    }
}

#[test]
fn a_grid_is_never_smaller_than_two_by_two() {
    // "Fewer panes than 4 leave the missing panes blank" only means anything
    // if the grid has four cells to leave blank. One row of two would be a
    // column split under another name, and cycling into it would look like the
    // button had done nothing — at exactly the pane count a new split opens
    // with.
    for count in 0..=MIN_GRID_CELLS {
        assert_eq!(grid_dims(count), (2, 2), "{count} panes");
    }
    assert_eq!(grid_cells(2), MIN_GRID_CELLS);
    // The shape still has four cells for two panes; what changed is that the
    // shell no longer puts a grid in that state — `grid_pane_count` turns the
    // two leftover cells into two more panes rather than into filler.
    assert_eq!(grid_pane_count(2), MIN_GRID_CELLS);
}

#[test]
fn grid_shapes_stay_close_to_square() {
    assert_eq!(grid_dims(4), (2, 2));
    assert_eq!(grid_dims(5), (2, 3));
    assert_eq!(grid_dims(9), (3, 3));
    assert_eq!(grid_dims(24), (5, 5));
}

#[test]
fn a_grid_is_never_zero_by_zero() {
    // The draw path divides the tab's width by the column count and its
    // height by the row count. A zero on either axis is a division by zero
    // before it is a layout bug.
    let (rows, columns) = grid_dims(0);
    assert_eq!((rows, columns), (2, 2));
    for count in 0..=MAX_SPLIT_PANES {
        let (rows, columns) = grid_dims(count);
        assert!(
            rows > 0 && columns > 0,
            "{count} panes gave {rows}x{columns}"
        );
    }
}

#[test]
fn pane_count_is_bounded_by_a_stated_maximum_not_by_size() {
    // The old rule capped a tab at ten panes because no pane could be smaller
    // than a tenth of its axis. Twenty-four panes in a grid are five rows of
    // five, and none of them is a tenth of anything.
    assert_eq!(MAX_SPLIT_PANES, 24);
    assert!(can_add_pane(23));
    assert!(!can_add_pane(MAX_SPLIT_PANES));
    assert!(can_remove_pane(2));
    assert!(!can_remove_pane(MIN_SPLIT_PANES));
}

#[test]
fn clamping_keeps_a_pane_count_usable() {
    assert_eq!(clamp_pane_count(0), MIN_SPLIT_PANES);
    assert_eq!(clamp_pane_count(3), 3);
    assert_eq!(clamp_pane_count(MAX_SPLIT_PANES + 9), MAX_SPLIT_PANES);
}

#[test]
fn only_the_one_axis_orientations_have_draggable_dividers() {
    assert!(is_single_axis(SplitOrientation::Columns));
    assert!(is_single_axis(SplitOrientation::Rows));
    assert!(
        !is_single_axis(SplitOrientation::Grid),
        "a grid has no single axis for a fraction to be a fraction of"
    );
}

#[test]
fn a_grid_never_shows_fewer_than_four_panes() {
    // The floor is on *panes*, not on cells. A 2x2 shape holding two panes
    // drew two cells nothing could be bound to, which is the one thing on
    // screen that looks like a blank pane and is not one.
    assert_eq!(min_panes_for(SplitOrientation::Grid), MIN_GRID_CELLS);
    for count in 0..=MIN_GRID_CELLS {
        assert_eq!(
            pane_count_for(SplitOrientation::Grid, count),
            MIN_GRID_CELLS,
            "{count} panes in a grid"
        );
    }
    assert!(!can_remove_pane_in(SplitOrientation::Grid, MIN_GRID_CELLS));
}

#[test]
fn only_a_grid_has_a_floor_above_one_pane() {
    for orientation in [SplitOrientation::Columns, SplitOrientation::Rows] {
        assert_eq!(min_panes_for(orientation), MIN_SPLIT_PANES);
        assert_eq!(pane_count_for(orientation, 1), 1);
        assert_eq!(pane_count_for(orientation, 3), 3);
        assert!(!can_remove_pane_in(orientation, MIN_SPLIT_PANES));
    }
}

#[test]
fn a_grid_pane_count_always_fills_its_shape() {
    // Every cell the grid draws is a pane, so every cell can be bound to.
    // The single exception is the cap: 24 panes want a 5x5, and the
    // twenty-fifth cell is the one filler cell left in the program.
    for count in 0..=MAX_SPLIT_PANES {
        let panes = grid_pane_count(count);
        if panes == MAX_SPLIT_PANES {
            continue;
        }
        assert_eq!(
            grid_cells(panes),
            panes,
            "{count} panes rounded to {panes}, which does not fill its shape"
        );
    }
    assert_eq!(grid_pane_count(MAX_SPLIT_PANES), MAX_SPLIT_PANES);
    assert_eq!(grid_cells(MAX_SPLIT_PANES), 25, "the one shape left over");
}

#[test]
fn the_grid_ladder_climbs_a_row_or_a_column_at_a_time() {
    let mut count = min_panes_for(SplitOrientation::Grid);
    let mut rungs = vec![count];
    while can_add_pane_in(SplitOrientation::Grid, count) {
        count = pane_count_after_add(SplitOrientation::Grid, count);
        rungs.push(count);
    }
    assert_eq!(rungs, vec![4, 6, 9, 12, 16, 20, 24]);
    assert_eq!(count, MAX_SPLIT_PANES, "the ladder reaches the stated cap");
}

#[test]
fn adding_then_removing_a_pane_returns_to_the_count_it_started_at() {
    // (+) followed by (−) is the gesture a user makes to find out what the
    // buttons do. In a grid both step between whole shapes, so the round trip
    // has to land back where it started rather than one rung adrift.
    for orientation in ALL {
        let mut count = min_panes_for(orientation);
        while can_add_pane_in(orientation, count) {
            let grown = pane_count_after_add(orientation, count);
            assert!(grown > count, "{orientation:?}: (+) at {count} did nothing");
            assert_eq!(
                pane_count_after_remove(orientation, grown),
                count,
                "{orientation:?}: {count} grew to {grown} and did not come back"
            );
            count = grown;
        }
        assert_eq!(
            count, MAX_SPLIT_PANES,
            "{orientation:?} tops out at the cap"
        );
    }
}

#[test]
fn the_pane_count_controls_stop_at_the_bounds_rather_than_stepping_past_them() {
    for orientation in ALL {
        let floor = min_panes_for(orientation);
        assert!(!can_remove_pane_in(orientation, floor));
        assert_eq!(pane_count_after_remove(orientation, floor), floor);
        assert!(!can_add_pane_in(orientation, MAX_SPLIT_PANES));
        assert_eq!(
            pane_count_after_add(orientation, MAX_SPLIT_PANES),
            MAX_SPLIT_PANES
        );
        // And every count in between is held inside the range, whichever
        // direction it came from.
        for count in 0..=MAX_SPLIT_PANES + 4 {
            let fitted = pane_count_for(orientation, count);
            assert!(
                (floor..=MAX_SPLIT_PANES).contains(&fitted),
                "{orientation:?}: {count} fitted to {fitted}"
            );
        }
    }
}

#[test]
fn fitting_a_count_to_an_orientation_never_drops_a_pane() {
    // Cycling onto a grid pads the tab up to a whole shape. It must never do
    // the opposite: a pane holds a terminal, and rounding *down* would unbind
    // a session the user had put there.
    for orientation in ALL {
        for count in MIN_SPLIT_PANES..=MAX_SPLIT_PANES {
            assert!(
                pane_count_for(orientation, count) >= count,
                "{orientation:?}: {count} panes shrank when the orientation changed"
            );
        }
    }
}

mod split_plans {
    use openxterm::controllers::split_layout::{
        split_into, split_once, SplitFrom, SplitOrientation as O, SplitPlan, SplitPreset,
        SPLIT_PRESETS,
    };

    #[test]
    fn splitting_a_terminal_keeps_it_in_the_first_pane() {
        assert_eq!(
            split_once(SplitFrom::Terminal, O::Columns),
            SplitPlan::NewTab {
                orientation: O::Columns,
                panes: 2,
                with_current: true
            }
        );
        assert_eq!(
            split_once(SplitFrom::Nothing, O::Rows),
            SplitPlan::NewTab {
                orientation: O::Rows,
                panes: 2,
                with_current: false
            }
        );
        // A grid's smallest shape is four.
        assert_eq!(
            split_once(SplitFrom::Terminal, O::Grid),
            SplitPlan::NewTab {
                orientation: O::Grid,
                panes: 4,
                with_current: true
            }
        );
    }

    #[test]
    fn splitting_a_split_adds_to_it_in_its_own_shape() {
        let rows = SplitFrom::Split {
            orientation: O::Rows,
            panes: 2,
        };
        assert_eq!(
            split_once(rows, O::Columns),
            SplitPlan::Grow {
                orientation: O::Rows,
                panes: 3
            }
        );
        let grid = SplitFrom::Split {
            orientation: O::Grid,
            panes: 4,
        };
        assert_eq!(
            split_once(grid, O::Columns),
            SplitPlan::Grow {
                orientation: O::Grid,
                panes: 6
            }
        );
    }

    #[test]
    fn four_local_panes_is_one_preset() {
        let grid = SPLIT_PRESETS
            .iter()
            .find(|(label, _)| label.starts_with("Grid"))
            .map(|(_, preset)| *preset)
            .unwrap();
        assert_eq!(
            split_into(SplitFrom::Terminal, grid),
            SplitPlan::NewTab {
                orientation: O::Grid,
                panes: 4,
                with_current: true
            }
        );
    }

    #[test]
    fn a_preset_on_a_split_reshapes_it_and_never_shrinks_it() {
        let five = SplitFrom::Split {
            orientation: O::Columns,
            panes: 5,
        };
        let two = SplitPreset {
            orientation: O::Rows,
            panes: 2,
        };
        assert_eq!(
            split_into(five, two),
            SplitPlan::Grow {
                orientation: O::Rows,
                panes: 5
            }
        );
        let grid = SplitPreset {
            orientation: O::Grid,
            panes: 4,
        };
        // Five panes in a grid round up to the 2x3 shape.
        assert_eq!(
            split_into(five, grid),
            SplitPlan::Grow {
                orientation: O::Grid,
                panes: 6
            }
        );
    }
}
