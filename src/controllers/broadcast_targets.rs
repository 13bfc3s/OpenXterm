//! Who a broadcast reaches.
//!
//! Broadcast used to be a global mode with a flag on each terminal, and the
//! fan-out was written out at four call sites: typed input, paste, snippets and
//! the tiled renderer. Three of them honoured `broadcast_excluded`; `send_snippet`
//! did not, so a snippet went to a session the user had explicitly excluded.
//! That is what four copies of a rule buys.
//!
//! It is one rule now, stated here, and it changed shape on the way: broadcast
//! belongs to a *split tab* rather than the application, and exclusion belongs
//! to a *pane* rather than a terminal. Both follow from what the feature asked
//! for — "exclude panes from broadcast" — and from what a split tab already is:
//! a set of viewports deliberately arranged together, which is exactly the set
//! a broadcast wants to address. "Broadcast to everything" is no longer a mode;
//! it is a split tab with the sessions bound into it.

use crate::controllers::terminal_store::TerminalId;

/// Every terminal a broadcast from one split tab reaches.
///
/// Takes what each pane holds — the terminal it shows, and whether the user
/// excluded it — rather than the tab itself, so the rule stays free of the
/// shell's types. A blank pane contributes nothing: there is no process behind
/// it to receive anything.
///
/// Returns in pane order, so a caller reporting or logging what it sent to
/// speaks in the order the user sees.
pub fn broadcast_targets(
    enabled: bool,
    panes: impl IntoIterator<Item = (Option<TerminalId>, bool)>,
) -> Vec<TerminalId> {
    if !enabled {
        return Vec::new();
    }
    panes
        .into_iter()
        .filter(|(_, excluded)| !excluded)
        .filter_map(|(bound, _)| bound)
        .collect()
}

/// How many of a tab's panes a broadcast would reach, as `(included, total)`.
///
/// Counted over *bound* panes only. The old label summed `tab.panes.len()`
/// across every tab, which counted blank panes as targets and so promised to
/// reach more sessions than exist — the number a warning label has one job not
/// to get wrong.
pub fn broadcast_counts(
    panes: impl IntoIterator<Item = (Option<TerminalId>, bool)>,
) -> (usize, usize) {
    let mut included = 0;
    let mut total = 0;
    for (bound, excluded) in panes {
        if bound.is_some() {
            total += 1;
            if !excluded {
                included += 1;
            }
        }
    }
    (included, total)
}

/// Status-label text for the target set: `included` of `total` panes will
/// receive input.
pub fn broadcast_summary(included: usize, total: usize) -> String {
    if total == 0 {
        "no panes".to_string()
    } else if included == total {
        format!("all {total} panes")
    } else {
        format!("{included} of {total} panes")
    }
}
