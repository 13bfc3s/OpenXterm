use openxterm::controllers::scale_trial::{expired, prompt, seconds_left, start, ScaleTrial};

#[test]
fn letting_go_starts_a_trial_with_the_old_scale_to_go_back_to() {
    let trial = start(1.0, 1.25, None, 100.0).unwrap();
    assert_eq!(
        trial,
        ScaleTrial {
            previous: 1.0,
            trial: 1.25,
            started: 100.0
        }
    );
    assert!(
        start(1.0, 1.0, None, 100.0).is_none(),
        "no change, no question"
    );
}

#[test]
fn a_second_drag_keeps_the_first_fallback_and_restarts_the_clock() {
    let first = start(1.0, 1.25, None, 100.0);
    let second = start(1.25, 1.5, first, 105.0).unwrap();
    assert_eq!(second.previous, 1.0);
    assert_eq!(second.started, 105.0);
    // Dragging back to where it started is no trial at all.
    assert!(start(1.5, 1.0, Some(second), 106.0).is_none());
}

#[test]
fn it_counts_down_fifteen_seconds_and_then_counts_as_no() {
    let trial = start(1.0, 1.5, None, 0.0).unwrap();
    assert_eq!(seconds_left(&trial, 0.0), 15);
    assert_eq!(seconds_left(&trial, 14.2), 1);
    assert!(!expired(&trial, 14.9));
    assert!(expired(&trial, 15.0));
    assert_eq!(seconds_left(&trial, 20.0), 0);
    assert_eq!(
        prompt(&trial, 3.0),
        "Keep the interface at 150%? Going back to 100% in 12 s."
    );
}
