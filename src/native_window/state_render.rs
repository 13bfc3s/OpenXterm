//! What was last applied to egui (UI theme, terminal font), the desktop facts
//! it was derived from, the logo texture and the cached X11 pointer. Rebuilt
//! from preferences; never saved.

use super::*;

/// See [`NativeWorkstationApp::terminal_font_key`].
pub(super) type FontKey = (Option<String>, Vec<String>, crate::controllers::look::Look);

pub(super) struct RenderCache {
    /// The look, resolved scheme and resolved-dark whose visuals are
    /// currently applied, so the palette is rebuilt only when the choice,
    /// a selected custom scheme's colors, or the desktop mode actually
    /// changes rather than every frame.
    pub(super) applied_ui_theme: Option<(
        crate::controllers::look::Look,
        ResolvedUiScheme,
        bool,
        Option<[u8; 3]>,
    )>,
    /// Whether the desktop is in dark mode, as of the last frame.
    ///
    /// Read from the frame each update and kept, because the theme gallery has
    /// to preview the `System` card as whatever the desktop actually is, and it
    /// draws from a method that is handed no frame.
    pub(super) system_dark: bool,
    /// Monospace fonts discovered on the system at startup, offered as
    /// terminal font choices.
    pub(super) available_fonts: Vec<crate::terminal_fonts::SystemFont>,
    /// The terminal font family whose glyphs are currently installed, so
    /// `set_fonts` runs only when the choice changes rather than per frame.
    pub(super) applied_font_family: Option<FontKey>,
    /// The application icon as a texture, uploaded on first use.
    pub(super) logo: Option<eframe::egui::TextureHandle>,
    /// What the desktop said about reduced motion at startup; `None` when it
    /// could not say. See [`Self::reduce_motion`].
    pub(super) desktop_reduces_motion: Option<bool>,
    /// The X server connection used to find the pointer during a desktop
    /// drag; `Some(None)` once it is known there is none (not X11).
    pub(super) window_pointer: Option<Option<crate::x11_pointer::WindowPointer>>,
}

impl Default for RenderCache {
    fn default() -> Self {
        Self {
            applied_ui_theme: None,
            system_dark: true,
            available_fonts: crate::terminal_fonts::discover_system_monospace_fonts(),
            applied_font_family: None,
            logo: None,
            desktop_reduces_motion: None,
            window_pointer: None,
        }
    }
}
