//! Small app-wide actions (sidebar mode, font).

use super::*;

impl NativeWorkstationApp {
    pub(super) fn select_sidebar_mode(&mut self, mode: SidebarMode) {
        if self.prefs.sidebar_mode != mode || self.prefs.sidebar_collapsed {
            self.prefs.sidebar_mode = mode;
            // Selecting a mode is a request to see it, so a collapsed
            // sidebar reopens.
            self.prefs.sidebar_collapsed = false;
            let _ = self.prefs.save();
        }
    }

    /// Install the terminal font for the current `terminal_font_family`
    /// preference: load the chosen discovered font (if any and still
    /// present) and rebuild the egui monospace stack. A missing or unset
    /// family falls back to the bundled default. Recorded in
    /// `render.applied_font_family` so callers can skip redundant rebuilds.
    pub(super) fn apply_terminal_font(&mut self, ctx: &eframe::egui::Context) {
        let read = |name: &str| {
            self.render
                .available_fonts
                .iter()
                .find(|font| font.name == name)
                .and_then(|font| std::fs::read(&font.path).ok())
        };
        let primary = self
            .prefs
            .terminal_font_family
            .as_deref()
            .and_then(|name| read(name).map(|bytes| (name.to_string(), bytes)));
        // A profile font that is not installed is left out, and its tabs
        // draw in the terminal font.
        let profile_fonts: Vec<(String, Vec<u8>)> = self
            .prefs
            .profile_font_families()
            .into_iter()
            .filter_map(|name| read(&name).map(|bytes| (name, bytes)))
            .collect();
        ctx.set_fonts(crate::terminal_fonts::with_interface_font(
            crate::terminal_fonts::with_profile_fonts(
                crate::terminal_fonts::with_fallback_fonts(
                    crate::terminal_fonts::terminal_font_definitions_with(
                        primary
                            .as_ref()
                            .map(|(name, bytes)| (name.as_str(), bytes.clone())),
                    ),
                    crate::terminal_fonts::system_fallback_fonts(),
                ),
                &profile_fonts,
            ),
            self.prefs.look() == crate::controllers::look::Look::Modern,
        ));
        self.render.applied_font_family = Some(self.terminal_font_key());
    }

    /// What the installed fonts were built from: the global family, the
    /// families profiles name, and the look. A change to any rebuilds them.
    pub(super) fn terminal_font_key(&self) -> FontKey {
        (
            self.prefs.terminal_font_family.clone(),
            self.prefs.profile_font_families(),
            self.prefs.look(),
        )
    }
}
