//! Terminal font size and UI scale zoom.

use super::*;

pub fn adjust_terminal_font_size(current: f32, shortcut: WorkstationShortcut) -> f32 {
    match shortcut {
        WorkstationShortcut::IncreaseTerminalFontSize => (current + 1.0).min(32.0),
        WorkstationShortcut::DecreaseTerminalFontSize => (current - 1.0).max(8.0),
        WorkstationShortcut::ResetTerminalFontSize => crate::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE,
        _ => current,
    }
}

pub fn apply_terminal_font_size_shortcut(
    prefs: &mut UiPrefs,
    shortcut: WorkstationShortcut,
) -> bool {
    let font_size = adjust_terminal_font_size(prefs.font_size, shortcut);
    if font_size == prefs.font_size {
        return false;
    }
    prefs.font_size = font_size;
    true
}

/// Apply a font shortcut with the active tab's profile context. Ctrl+0
/// resets an explicit profile override to the default terminal size.
pub fn apply_terminal_font_size_shortcut_for_profile(
    prefs: &mut UiPrefs,
    profile: Option<&str>,
    shortcut: WorkstationShortcut,
) -> bool {
    if shortcut == WorkstationShortcut::ResetTerminalFontSize {
        if let Some(profile) = profile.and_then(|name| {
            prefs
                .terminal_profiles
                .iter_mut()
                .find(|profile| profile.name == name)
        }) {
            if let Some(size) = profile.font_size.as_mut() {
                let default = crate::ui_prefs::DEFAULT_TERMINAL_FONT_SIZE;
                if *size != default {
                    *size = default;
                    return true;
                }
                return false;
            }
        }
    }
    apply_terminal_font_size_shortcut(prefs, shortcut)
}

/// The terminal font size after a Ctrl+wheel zoom gesture: multiplicative
/// like a browser, clamped to the same 8-32pt range as the +/- controls.
/// A non-finite factor (defensive; egui never produces one) is ignored.
pub fn font_size_after_wheel_zoom(current: f32, zoom: f32) -> f32 {
    let current = current.clamp(8.0, 32.0);
    if !zoom.is_finite() || zoom <= 0.0 {
        return current;
    }
    (current * zoom).clamp(8.0, 32.0)
}

/// Apply a Ctrl+wheel zoom factor to the font size that actually governs
/// the hovered tab: the tab profile's explicit override when it has one,
/// the global preference otherwise. Returns true when a size changed.
pub fn apply_terminal_font_wheel_zoom(
    prefs: &mut UiPrefs,
    profile: Option<&str>,
    zoom: f32,
) -> bool {
    if let Some(profile) = profile.and_then(|name| {
        prefs
            .terminal_profiles
            .iter_mut()
            .find(|profile| profile.name == name)
    }) {
        if let Some(size) = profile.font_size.as_mut() {
            let next = font_size_after_wheel_zoom(*size, zoom);
            if next == *size {
                return false;
            }
            *size = next;
            return true;
        }
    }
    // No profile override: the tab renders with the global size.
    let next = font_size_after_wheel_zoom(prefs.font_size, zoom);
    if next == prefs.font_size {
        return false;
    }
    prefs.font_size = next;
    true
}

/// Multiplicative UI-scale factor from this frame's Ctrl+Shift+wheel
/// events. Shifted wheel input never reaches egui's own zoom tracking
/// (shift converts it to horizontal scrolling), so the raw events are
/// inspected instead, converted with the same feel as egui's Ctrl+wheel
/// zoom. Both axes are summed because some platforms report a shifted
/// wheel as horizontal motion.
pub fn ui_scale_wheel_factor(events: &[eframe::egui::Event]) -> f32 {
    use eframe::egui::{Event, MouseWheelUnit};

    let mut factor = 1.0f32;
    for event in events {
        if let Event::MouseWheel {
            unit,
            delta,
            modifiers,
            ..
        } = event
        {
            if modifiers.ctrl && modifiers.shift {
                let points = match unit {
                    MouseWheelUnit::Point => delta.x + delta.y,
                    MouseWheelUnit::Line => WHEEL_LINE_POINTS * (delta.x + delta.y),
                    MouseWheelUnit::Page => 200.0 * (delta.x + delta.y),
                };
                factor *= (points / 200.0).exp();
            }
        }
    }
    factor
}

/// How far the wheel moved this frame, in points (positive is up). Not
/// smoothed, as egui's own scrolling is: a terminal moves by whole lines. As
/// in egui, Shift turns the wheel sideways, which does not count, and Alt
/// makes all travel vertical.
pub fn wheel_travel(input: &eframe::egui::InputState) -> f32 {
    use eframe::egui::{Event, MouseWheelUnit};

    input
        .events
        .iter()
        .map(|event| match event {
            Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } => {
                let travel = match (modifiers.shift, modifiers.alt) {
                    (true, false) => 0.0,
                    (false, true) => delta.x + delta.y,
                    _ => delta.y,
                };
                travel
                    * match unit {
                        MouseWheelUnit::Point => 1.0,
                        MouseWheelUnit::Line => WHEEL_LINE_POINTS,
                        MouseWheelUnit::Page => input.viewport_rect().height(),
                    }
            }
            _ => 0.0,
        })
        .sum()
}

/// What one line of wheel travel is in points: egui's own measure.
const WHEEL_LINE_POINTS: f32 = 40.0;

/// The UI scale after a wheel gesture: multiplicative, clamped to the
/// supported range, and snapped to whole percents so prefs.json stays
/// tidy and repeated gestures are reproducible.
pub fn apply_ui_scale_zoom(current: f32, factor: f32) -> f32 {
    let current = crate::ui_prefs::clamp_ui_scale(current);
    if !factor.is_finite() || factor <= 0.0 {
        return current;
    }
    let scaled = crate::ui_prefs::clamp_ui_scale(current * factor);
    (scaled * 100.0).round() / 100.0
}

pub(super) const GESTURE_PREFS_SAVE_DELAY: std::time::Duration =
    std::time::Duration::from_millis(250);

pub fn gesture_prefs_save_deadline(now: std::time::Instant) -> std::time::Instant {
    now + GESTURE_PREFS_SAVE_DELAY
}

pub fn prefs_save_is_due(deadline: std::time::Instant, now: std::time::Instant) -> bool {
    now >= deadline
}
