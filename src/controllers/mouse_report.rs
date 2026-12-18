//! Which pointer events a terminal pane forwards to an application that asked
//! for mouse reporting (htop, less, tmux, vim).
//!
//! The shell reads egui's pointer state, maps it to a cell, and asks these
//! functions what to send; encoding the bytes stays in `term_screen`.

/// One button's edges this frame. `code` is the xterm button number:
/// 0 primary, 1 middle, 2 secondary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ButtonEdge {
    pub code: u8,
    pub pressed: bool,
    pub released: bool,
}

/// One report to encode and write: a press, or a release.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Report {
    pub code: u8,
    pub press: bool,
}

/// The press/release reports for this frame, in order, and whether a primary
/// press is still forwarded afterwards.
///
/// Shift reserves new presses for selection, but a primary release always
/// pairs with a press that was actually forwarded, so toggling Shift mid-drag
/// cannot leave the application with a stuck button.
pub fn button_reports(
    buttons: &[ButtonEdge],
    shift: bool,
    mut primary_forwarded: bool,
) -> (Vec<Report>, bool) {
    let mut reports = Vec::new();
    for edge in buttons {
        let primary = edge.code == 0;
        if edge.pressed && !shift {
            reports.push(Report {
                code: edge.code,
                press: true,
            });
            if primary {
                primary_forwarded = true;
            }
        }
        let release = if primary {
            edge.released && primary_forwarded
        } else {
            edge.released && !shift
        };
        if release {
            reports.push(Report {
                code: edge.code,
                press: false,
            });
            if primary {
                primary_forwarded = false;
            }
        }
    }
    (reports, primary_forwarded)
}

/// The wheel as a button press: 64 up, 65 down. Shift keeps it for the pane.
pub fn wheel_button(wheel: f32, shift: bool) -> Option<u8> {
    if wheel == 0.0 || shift {
        None
    } else if wheel > 0.0 {
        Some(64)
    } else {
        Some(65)
    }
}

/// The button a motion report names: one changing this frame, otherwise a
/// primary press still being forwarded.
pub fn held_button(buttons: &[ButtonEdge], primary_forwarded: bool) -> Option<u8> {
    buttons
        .iter()
        .find(|edge| edge.pressed || edge.released)
        .map(|edge| edge.code)
        .or_else(|| primary_forwarded.then_some(0))
}

/// Whether to send a motion report: only when the mode wants one (`motion`,
/// from `term_screen::mouse_motion_button`), Shift is up, and the pointer has
/// crossed into a new cell. Reporting every pixel would flood the pty.
pub fn motion_report(
    motion: Option<u8>,
    shift: bool,
    last_cell: Option<(usize, usize)>,
    cell: (usize, usize),
) -> Option<u8> {
    motion.filter(|_| !shift && last_cell != Some(cell))
}
