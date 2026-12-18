//! The Home view's "recent sessions" list.
//!
//! A set ordered by recency, not a log: re-attaching something already listed
//! moves it to the front rather than adding a row. Entries naming a saved
//! session that no longer exists are filtered on read, so renaming or deleting
//! a session cannot leave a dead row behind.

/// How many recents the Home view keeps and shows.
pub const RECENT_SESSION_LIMIT: usize = 12;

/// Record an attachment in the recents list: newest first, one entry per
/// distinct origin, capped at `limit`. Re-attaching something already listed
/// moves it to the front and refreshes its timestamp rather than duplicating
/// it, so the list stays a set ordered by recency.
pub fn record_recent_session(
    recents: &mut Vec<crate::ui_prefs::RecentSession>,
    origin: crate::workspace_state::TabOrigin,
    now_secs: u64,
    limit: usize,
) {
    recents.retain(|entry| entry.origin != origin);
    recents.insert(
        0,
        crate::ui_prefs::RecentSession {
            origin,
            last_attached: now_secs,
        },
    );
    recents.truncate(limit.max(1));
}

/// The recents worth showing, newest first. Entries naming a saved session
/// that no longer exists are dropped, so renaming or deleting a session does
/// not leave a dead row behind; local-shell entries are always kept because
/// they do not depend on a stored session.
pub fn recent_sessions_to_show(
    recents: &[crate::ui_prefs::RecentSession],
    known_sessions: &[String],
    limit: usize,
) -> Vec<crate::ui_prefs::RecentSession> {
    use crate::workspace_state::TabOrigin;

    recents
        .iter()
        .filter(|entry| match &entry.origin {
            TabOrigin::Local { .. } => true,
            TabOrigin::Session { name } | TabOrigin::Sftp { name } => {
                known_sessions.iter().any(|known| known == name)
            }
        })
        .take(limit)
        .cloned()
        .collect()
}

/// Label for a recents row: the session name, or "Local shell" (optionally
/// naming the terminal profile) for a local tab.
pub fn recent_session_label(origin: &crate::workspace_state::TabOrigin) -> String {
    use crate::workspace_state::TabOrigin;

    match origin {
        TabOrigin::Local { profile: None } => "Local shell".to_string(),
        TabOrigin::Local {
            profile: Some(profile),
        } => format!("Local shell ({profile})"),
        TabOrigin::Session { name } => name.clone(),
        TabOrigin::Sftp { name } => format!("{name} (SFTP)"),
    }
}

/// Coarse "how long ago" label for a recents row. Deliberately low
/// resolution: the list is ordered by recency, so the label is only a hint.
pub fn relative_time_label(last_attached: u64, now_secs: u64) -> String {
    let elapsed = now_secs.saturating_sub(last_attached);
    match elapsed {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{}m ago", elapsed / 60),
        3600..=86_399 => format!("{}h ago", elapsed / 3600),
        _ => format!("{}d ago", elapsed / 86_400),
    }
}
