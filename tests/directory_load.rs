//! What a remote pane shows while a listing is in flight, and the rule that
//! keeps a slow reply from moving the pane backwards.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use openxterm::controllers::directory_load::{DirectoryLoadController, ListingOutcome, LoadState};
use openxterm::file_browser::{DirEntryInfo, EntryKind};

fn token() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

fn entry(name: &str) -> DirEntryInfo {
    DirEntryInfo {
        name: name.to_string(),
        kind: EntryKind::Directory,
        size: 0,
        permissions: None,
        symlink_target: None,
        modified: None,
    }
}

fn listed(path: &str, names: &[&str]) -> ListingOutcome {
    ListingOutcome::Listed {
        path: PathBuf::from(path),
        entries: names.iter().map(|name| entry(name)).collect(),
    }
}

#[test]
fn a_new_controller_shows_nothing_and_is_not_loading() {
    let controller = DirectoryLoadController::default();

    assert_eq!(controller.state(), &LoadState::Idle);
    assert!(!controller.is_loading());
    assert_eq!(controller.state_path(), None);
    assert_eq!(controller.retry_target(), None);
}

#[test]
fn beginning_a_listing_shows_the_target_as_loading() {
    let mut controller = DirectoryLoadController::default();

    let id = controller.begin("prod", "/srv", false, token());

    assert_eq!(id.session(), "prod");
    assert!(controller.is_loading());
    assert_eq!(
        controller.state(),
        &LoadState::Loading {
            path: PathBuf::from("/srv"),
            home_pending: false,
        }
    );
    assert_eq!(controller.session(), Some("prod"));
}

#[test]
fn a_home_probe_marks_its_path_provisional() {
    // Opening a browser without a saved remote directory asks the far side
    // where home is, so the path shown while that runs may be replaced by the
    // answer. The pane needs to know not to promise it.
    let mut controller = DirectoryLoadController::default();

    controller.begin("prod", "/", true, token());

    assert_eq!(
        controller.state(),
        &LoadState::Loading {
            path: PathBuf::from("/"),
            home_pending: true,
        }
    );

    // The reply names the directory actually listed, which need not be the
    // one requested.
    let id = controller.begin("prod", "/", true, token());
    assert!(controller.complete(&id, listed("/home/deploy", &["src"])));
    assert_eq!(
        controller.state(),
        &LoadState::Loaded {
            path: PathBuf::from("/home/deploy")
        }
    );
}

#[test]
fn a_reply_to_a_superseded_request_is_dropped() {
    // The whole reason the generation exists. A listing for a big directory
    // started first can easily land after a small one started second; applying
    // it would move the pane back to a directory the user has left.
    let mut controller = DirectoryLoadController::default();

    let first = controller.begin("prod", "/var", false, token());
    let second = controller.begin("prod", "/etc", false, token());

    assert!(!controller.complete(&first, listed("/var", &["log"])));
    assert_eq!(
        controller.state(),
        &LoadState::Loading {
            path: PathBuf::from("/etc"),
            home_pending: false,
        },
        "the stale reply must not disturb the pane"
    );

    assert!(controller.complete(&second, listed("/etc", &["hosts"])));
    assert_eq!(
        controller.state(),
        &LoadState::Loaded {
            path: PathBuf::from("/etc")
        }
    );
}

#[test]
fn superseding_a_request_cancels_the_work_behind_it() {
    // Otherwise a listing nobody is waiting for keeps an sftp process alive,
    // and a user clicking quickly through directories spawns one per click
    // with none of them stopping.
    let mut controller = DirectoryLoadController::default();
    let first = token();
    let second = token();

    controller.begin("prod", "/var", false, first.clone());
    assert!(!first.load(Ordering::Acquire));

    controller.begin("prod", "/etc", false, second.clone());
    assert!(first.load(Ordering::Acquire), "the superseded request");
    assert!(!second.load(Ordering::Acquire), "the current one");
}

#[test]
fn a_reply_that_arrives_twice_is_applied_once() {
    let mut controller = DirectoryLoadController::default();
    let id = controller.begin("prod", "/etc", false, token());

    assert!(controller.complete(&id, listed("/etc", &["hosts"])));
    assert!(
        !controller.complete(&id, listed("/etc", &["hosts"])),
        "nothing is in flight any more"
    );
}

#[test]
fn a_failure_keeps_the_pane_and_offers_a_retry() {
    let mut controller = DirectoryLoadController::default();
    let id = controller.begin("prod", "/root", false, token());

    assert!(controller.complete(
        &id,
        ListingOutcome::Failed {
            message: "permission denied".to_string(),
        }
    ));

    assert_eq!(
        controller.state(),
        &LoadState::Failed {
            path: PathBuf::from("/root"),
            message: "permission denied".to_string(),
        }
    );
    assert_eq!(controller.failure(), Some("permission denied"));
    assert_eq!(controller.retry_target(), Some(Path::new("/root")));
    assert!(!controller.is_loading());
}

#[test]
fn only_a_failure_offers_a_retry() {
    let mut controller = DirectoryLoadController::default();
    assert_eq!(controller.retry_target(), None);

    let id = controller.begin("prod", "/etc", false, token());
    assert_eq!(controller.retry_target(), None, "while loading");

    controller.complete(&id, listed("/etc", &[]));
    assert_eq!(controller.retry_target(), None, "once loaded");
}

#[test]
fn a_cancelled_reply_leaves_the_pane_as_it_was() {
    let mut controller = DirectoryLoadController::default();
    let first = controller.begin("prod", "/etc", false, token());
    controller.complete(&first, listed("/etc", &["hosts"]));

    let second = controller.begin("prod", "/var", false, token());
    assert!(controller.complete(&second, ListingOutcome::Cancelled));

    assert_eq!(
        controller.state(),
        &LoadState::Loading {
            path: PathBuf::from("/var"),
            home_pending: false,
        },
        "cancelling clears the request, not the display"
    );
    assert!(!controller.is_loading() || controller.session().is_none());
}

#[test]
fn resetting_cancels_and_forgets() {
    let mut controller = DirectoryLoadController::default();
    let cancel = token();
    controller.begin("prod", "/etc", false, cancel.clone());

    controller.reset();

    assert!(cancel.load(Ordering::Acquire));
    assert_eq!(controller.state(), &LoadState::Idle);
    assert_eq!(controller.session(), None);
}

#[test]
fn generations_keep_rising_across_sessions() {
    // A browser rebound to another session must not accept the previous
    // session's outstanding reply.
    let mut controller = DirectoryLoadController::default();
    let prod = controller.begin("prod", "/etc", false, token());
    let staging = controller.begin("staging", "/etc", false, token());

    assert_ne!(prod.generation(), staging.generation());
    assert!(!controller.complete(&prod, listed("/etc", &["hosts"])));
    assert!(controller.complete(&staging, listed("/etc", &["hosts"])));
}
