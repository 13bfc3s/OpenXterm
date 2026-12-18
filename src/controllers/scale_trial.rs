//! Trying a new interface scale before keeping it.
//!
//! The scale slider used to rescale the window while it was being dragged:
//! the slider moved under the pointer, the Settings window jumped, and the
//! drag landed somewhere else. Now a drag only moves the number. When the
//! slider is let go, the scale is applied on trial and the user has
//! [`CONFIRM_SECONDS`] to keep it. Doing nothing puts the old scale back, so
//! a scale that pushed the confirmation off screen, or made it unreadable,
//! undoes itself.

/// How long a new scale waits to be kept before it is put back.
pub const CONFIRM_SECONDS: f64 = 15.0;

/// A scale being tried.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleTrial {
    /// The scale to go back to.
    pub previous: f32,
    /// The scale on trial.
    pub trial: f32,
    /// When the trial started, in seconds on the caller's clock.
    pub started: f64,
}

/// Start trying `chosen` after the slider is let go. `applied` is the scale in
/// use now, and `current` a trial already running: a second drag during one
/// keeps the first trial's fallback, so No always returns to the scale from
/// before any trying. `None` when there is nothing to try.
pub fn start(
    applied: f32,
    chosen: f32,
    current: Option<ScaleTrial>,
    now: f64,
) -> Option<ScaleTrial> {
    let previous = current.map_or(applied, |trial| trial.previous);
    if (chosen - previous).abs() < f32::EPSILON {
        return None;
    }
    Some(ScaleTrial {
        previous,
        trial: chosen,
        started: now,
    })
}

/// Whole seconds left to answer, counting down from [`CONFIRM_SECONDS`].
pub fn seconds_left(trial: &ScaleTrial, now: f64) -> u32 {
    (CONFIRM_SECONDS - (now - trial.started)).ceil().max(0.0) as u32
}

/// Whether the time to answer has run out, which counts as No.
pub fn expired(trial: &ScaleTrial, now: f64) -> bool {
    now - trial.started >= CONFIRM_SECONDS
}

/// The question, with the countdown.
pub fn prompt(trial: &ScaleTrial, now: f64) -> String {
    format!(
        "Keep the interface at {:.0}%? Going back to {:.0}% in {} s.",
        trial.trial * 100.0,
        trial.previous * 100.0,
        seconds_left(trial, now)
    )
}
