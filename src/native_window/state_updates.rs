//! Update checks: the one the user asked for (`manual`) and the one run at
//! launch, with what it found.

use super::*;

#[derive(Default)]
pub(super) struct UpdateCheck {
    /// Update pop-over state: `None` while closed.
    pub(super) manual: Option<UpdateState>,
    pub(super) launch_check: Option<UpdateState>,
    /// Whether the launch check has already been kicked off this run.
    pub(super) launch_check_started: bool,
    /// Commits behind upstream, once a launch check has found some.
    pub(super) update_available: Option<u32>,
}
