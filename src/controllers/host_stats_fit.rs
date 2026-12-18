//! How much of the host status bar fits on its one line.
//!
//! The bar wrapped onto as many rows as it needed. At the minimum window
//! size and 150% scale that was five rows, a third of the window, and the
//! terminal above it shrank to five lines: the bar was taking the room it
//! exists to describe. It is one line now. Metrics keep their configured
//! order, as many as fit, and a "+N more" label at the end holds the rest in
//! its hover text, so nothing is lost, only folded.

/// How many of the metrics, `widths` wide in their order, fit on a line of
/// `available` points that already holds the `lead` (the bar's title). Each
/// metric costs its width plus `gap` (the separator before it). When some do
/// not fit, `more` is the width of the "+N more" label, which must fit too.
pub fn metrics_that_fit(lead: f32, widths: &[f32], gap: f32, more: f32, available: f32) -> usize {
    let total = |count: usize| lead + widths[..count].iter().map(|width| gap + width).sum::<f32>();
    if total(widths.len()) <= available {
        return widths.len();
    }
    (0..widths.len())
        .rev()
        .find(|&count| total(count) + gap + more <= available)
        .unwrap_or(0)
}

/// The label for the metrics that did not fit, or `None` when all did.
pub fn more_label(hidden: usize) -> Option<String> {
    (hidden > 0).then(|| format!("+{hidden} more"))
}
