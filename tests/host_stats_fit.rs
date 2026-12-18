use openxterm::controllers::host_stats_fit::{metrics_that_fit, more_label};

const GAP: f32 = 17.0;
const MORE: f32 = 70.0;

#[test]
fn everything_shows_when_it_fits_on_the_line() {
    let widths = [100.0, 80.0, 120.0];
    // 150 + 3 × 17 + 300 = 501.
    assert_eq!(metrics_that_fit(150.0, &widths, GAP, MORE, 501.0), 3);
    assert_eq!(metrics_that_fit(150.0, &widths, GAP, MORE, 2000.0), 3);
    assert_eq!(more_label(0), None);
}

/// Measured at the minimum window size and 150%: the bar used to wrap onto
/// five rows and leave the terminal five lines tall.
#[test]
fn what_does_not_fit_folds_into_a_more_label_that_fits_too() {
    let widths = [100.0, 80.0, 120.0, 90.0];
    // One short of all four: the "+N more" label needs its room as well.
    // Lead 150, two metrics = 150 + 117 + 97 = 364, plus gap and label = 451.
    assert_eq!(metrics_that_fit(150.0, &widths, GAP, MORE, 451.0), 2);
    assert_eq!(metrics_that_fit(150.0, &widths, GAP, MORE, 450.0), 1);
    assert_eq!(more_label(2).as_deref(), Some("+2 more"));
}

#[test]
fn order_is_kept_and_a_wide_metric_is_not_skipped_for_a_narrow_one_after_it() {
    // A narrower later metric would fit, but showing it out of order would
    // make the bar's layout jump as values change width.
    let widths = [100.0, 400.0, 20.0];
    assert_eq!(metrics_that_fit(150.0, &widths, GAP, MORE, 400.0), 1);
}

#[test]
fn a_line_too_narrow_for_any_metric_shows_none_rather_than_overflowing() {
    assert_eq!(metrics_that_fit(150.0, &[100.0], GAP, MORE, 200.0), 0);
    assert_eq!(metrics_that_fit(150.0, &[], GAP, MORE, 10.0), 0);
}
