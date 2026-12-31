//! The Settings window: open page, search, theme gallery filters, and the
//! draft forms for custom themes, profiles and snippets. View state; the saved
//! preferences are `NativeWorkstationApp::prefs`.

/// Something that opens under its row in Settings. They start closed: a page
/// is for reading what is set, and a gallery of thirty schemes or an empty form
/// is only in the way until it is asked for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SettingsDrawer {
    WindowSchemes,
    WindowSchemeForm,
    TerminalSchemes,
    TerminalSchemeForm,
    SchemeTransfer,
    ProfileForm,
    SnippetForm,
}

#[derive(Default)]
pub(super) struct SettingsView {
    /// Which Settings page is showing.
    pub(super) page: crate::controllers::settings_catalog::SettingsPage,
    /// The Settings search box. Empty means the pages are shown as they are.
    pub(super) query: String,
    /// Settings just opened: its search field takes the keyboard.
    pub(super) focus_search: bool,
    /// The search result Up/Down has reached, which Enter opens.
    pub(super) result: Option<usize>,
    /// The setting the search has just jumped to, outlined for one visit so
    /// the eye lands on it. Cleared by the next page change.
    pub(super) focus: Option<&'static crate::controllers::settings_catalog::SettingEntry>,
    /// Keeps the open window above the main one; `None` while it is closed,
    /// and on native Wayland.
    pub(super) above: Option<crate::x11_stacking::KeepAbove>,
    /// The gallery or form that is open under its row.
    pub(super) drawer: Option<SettingsDrawer>,
    /// Filter box and lightness filter over the chrome theme gallery.
    pub(super) ui_theme_query: String,
    pub(super) ui_theme_tone: crate::controllers::theme_gallery::Tone,
    /// Filter box and lightness filter over the terminal scheme gallery.
    pub(super) term_theme_query: String,
    pub(super) term_theme_tone: crate::controllers::theme_gallery::Tone,
    /// The import/export text area. One buffer for both directions: exporting
    /// fills it, importing reads it, so the same box that showed you a scheme
    /// is the one you paste the next one into.
    pub(super) scheme_transfer: String,
    pub(super) theme_form: crate::ui_prefs::CustomThemeConfig,
    /// Draft custom UI (application-chrome) color scheme in the editor.
    pub(super) ui_theme_form: crate::ui_prefs::CustomUiThemeConfig,
    pub(super) profile_form: crate::ui_prefs::TerminalProfileConfig,
    pub(super) snippet_form: crate::ui_prefs::SnippetConfig,
    pub(super) selected_profile: Option<String>,
    /// The scale slider's percent while it is being dragged. Nothing is
    /// rescaled until it is let go.
    pub(super) scale_drag: Option<f32>,
    /// A scale applied on trial, waiting for Yes or No.
    pub(super) scale_trial: Option<crate::controllers::scale_trial::ScaleTrial>,
}
