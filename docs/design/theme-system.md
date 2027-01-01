# Theme System

OpenXterm should support readable defaults plus custom terminal and UI themes.

## MVP Theme Requirements

- Light and dark UI modes where supported by the toolkit.
- Terminal color schemes.
- Font family and size settings.
- High-contrast accessibility considerations.

## Later Theme Features

- ~~Import/export terminal color schemes.~~ Done - see "Import and export" below.
- ~~Per-session terminal profiles.~~ Done: `ui_prefs::TerminalProfileConfig`.
- Syncable non-secret theme configuration.

## The two looks

A *scheme* is a set of colors. A *look* is how the window is drawn with them,
and there are two: the modern look, the default, and the **Legacy look**
(`UiPrefs::legacy_look`, Settings > Appearance), which is how OpenXterm was
drawn up to 0.6. Every scheme works in both.

- **Legacy is kept exactly.** Drawing code asks `native_window::skin(ctx)` for
  the modern look's surfaces. `None` means Legacy, and the code that was there
  before runs unchanged. When a part of the window is restyled, its Legacy
  branch stays as it is. `apply_look` resets spacing and text sizes before it
  sets either look, so switching at run time leaves nothing behind
  (`switching_back_to_the_legacy_look_leaves_nothing_of_the_modern_one`).
- **The modern look's colors are worked out, not listed.**
  `controllers::look::surfaces` blends the scheme's panel color toward its own
  text color, so a warm scheme gets warm greys. `readable` then moves text,
  links, error and warning to 4.5:1 and marks to 3:1 where they fall short; the
  surfaces never move. A scheme with strong outlines (High contrast) keeps them.
  A scheme the user made is drawn with the colors they picked
  (`chosen_surfaces`).
- **A scheme is drawn on its background.** `look::palette` gives the palette a
  built-in scheme has in the modern look. The Legacy look fills the window with
  a scheme's panel shade; the modern one uses the background the scheme is known
  by. The terminal scheme of the same name has that background too, so window
  and terminal are one surface.
- **Readable, and still itself.** `controllers::oklch::with_contrast` moves a
  color's lightness and keeps its hue and strength. Blending with white, which
  is what `ensure_contrast` does, washes an accent out. An accent is therefore
  two colors: `accent` for marks (a switch, a checkbox, the main button, the
  focus ring), which need 3:1 and so mostly stay as published, and `link` for
  the accent as text.
- **Color carries meaning.** Controls are neutral. The accent marks what is
  selected, focused or on, and the one main button of a dialog. A session's own
  color marks its icon and tints its tab, only as strongly as its title allows.
- **Flat.** No gradients, blur or transparency: shades and hairlines tell
  surfaces apart, which is also what keeps a frame cheap. `UiPrefs::gradients`
  shades the Legacy look only (`UiPrefs::shaded`).
- **Compact.** A list row is 26 points, a file row 18. The terminal starts at
  the window's edge, and must not have fewer rows or columns than in Legacy.
- **The font** is Geist, regular and medium, in front of egui's own in the
  interface only. The terminal's fonts are the same in both looks.

Sizes and radii are constants in `controllers::look`; the shared parts (rows,
bars, the main button, checkboxes) are in `native_window/skin.rs`.

## How a scheme is picked

Both pickers - application chrome and terminal colors - are **galleries of
preview cards**, not lists of names. A name is not a preview, and at
forty-one chrome schemes and thirty-nine terminal ones a flat list is a
haystack: `Dawn` and `Mostly Bright` sound alike and only one of them is light,
and nothing short of selecting a scheme and looking at the window told you
which.

In Settings the galleries, like the scheme and profile forms, start closed: the
row shows the scheme in use and its colors, and its button opens the gallery
under it. One is open at a time, and the page scrolls it - a gallery that
scrolled inside the page took the wheel or not depending on where the pointer
was.

Each card previews the scheme in the scheme's own colors - a chrome card as a
miniature window (panel band, widget, accent, text), a terminal card as its
background carrying all sixteen ANSI slots and a line of sample text. Above the
cards are a filter box (matching name, author *and* section, so typing
`whatyouhide` or `ported` both work) and an **All / Dark / Light** filter. The
line under them says what the filter did, and names the filter when nothing
matched - a gallery that silently shows nothing is indistinguishable from one
that failed.

`controllers::theme_gallery` decides the contents, the filtering and that line;
`native_window::ui_theme_cards` and `terminal_scheme_cards` build the cards, and
`theme_card_ui` paints one. The card is *painted* rather than composed from
widgets because every pixel in it has to be one of the scheme's colors - a
`Frame` of `Label`s would inherit the running theme's text color, which is the
one thing a preview must not do. The scheme's *name*, though, is drawn in the
running theme's color: it is a label in this window, and a scheme whose
foreground happens to match the gallery background must still be selectable.

## Readability is measured, not guessed

Every open scheme gallery and both scheme forms show a **WCAG contrast readout**:
the ratio of the scheme's text against each of the three surfaces most of the
window is covered by (window, panels, widgets) for a chrome scheme, and
text-on-background plus the ANSI slots that fall under 3:1 for a terminal
scheme. Below AA it is drawn in the same warning amber a bad settings value
uses, and the hover explains what the grade means.

This exists because ten colors picked by eye is exactly where a 2.4:1 panel gets
saved and selected without anyone noticing until they try to read something on
it. It also surfaces a fact about the bundled set rather than hiding it:
**`Mostly Bright` reaches 4.46:1 on the window and 3.79:1 on widgets**, which
misses AA by a hair. It is an imported scheme and stays faithful to what its
author published - `no_built_in_palette_is_illegible` in `tests/theme_palette.rs`
holds the floor at "not `Fail`", not at AA, for that reason.

`controllers::theme_palette` has the math: `relative_luminance` (WCAG's
linearized luminance, deliberately distinct from the Rec. 601 `perceived_luma`
used for light-or-dark and for label text), `contrast_ratio`, and
`ContrastGrade`.

## Customizing without building a scheme

Three routes, in increasing order of effort:

- **Accent override** (`UiPrefs::ui_accent`). Replaces the selected scheme's
  highlight color and nothing else - "I like Nord but not that blue" was
  otherwise a ten-picker job. The pressed-widget fill is pulled along with it,
  because an accent that changed the selection and the links but not the button
  you just pressed reads as a bug rather than a setting. Applied by
  `native_window::with_accent_override` after the visuals are built, so it
  reaches the three stock themes too, which have no palette to override.
- **Derive a chrome scheme from a terminal scheme.** The derivation that builds
  the nineteen imported schemes' chrome works on *any* scheme, so
  **Appearance ▸ Custom chrome schemes ▸ Start from '<scheme>'** runs it on the
  selected terminal scheme and loads the result into the editor - named after
  its source, made unique, and not saved, so it can be adjusted first. There is
  also **Start from the current window**, which loads the scheme on screen as a
  base.
- **The editors.** Ten pickers for chrome, eighteen for a terminal scheme, both
  with the live contrast readout. **Terminal ▸ Custom color schemes ▸ Start
  from '<scheme>'** copies a built-in into the form under a new name, so a
  built-in can be used as a base without being changed.

## Import and export

**Terminal ▸ Custom color schemes ▸ Import or export a scheme** is a text area,
not a file dialog: there is no file picker in this application, a scheme is
almost always *pasted* from a web page or a dotfile, and one buffer serving both
directions means the box that just showed you a scheme is the box you paste the
next one into.

`controllers::scheme_io` reads three formats, detected from the text rather than
asked for:

| Format | Shape | Why |
| --- | --- | --- |
| terminal.sexy JSON | `{"name", "author", "background", "foreground", "color": [16]}` | what the bundled collection is published in, and what export writes |
| Windows Terminal JSON | named slots (`black`, `brightPurple`) | the other format schemes are commonly published in; `magenta` is accepted for `purple` |
| Xresources | `*.color0: #073642` | every `.Xresources` and `.Xdefaults` on the internet |

Colors are read as `#rrggbb`, `#rgb`, bare hex, and X11's own `rgb:rr/gg/bb`.
Export writes terminal.sexy JSON, so export and import are inverses -
`every_bundled_scheme_survives_a_round_trip` checks that against all nineteen -
and an exported scheme can be pasted straight into terminal.sexy's own editor.

Three decisions worth not re-litigating:

- **A colliding name is renamed, never overwritten.** Half the schemes on the
  internet are called Solarized Dark and one of them is already built in.
  `unique_name` suffixes a counter, compares case-insensitively, and is checked
  against the built-ins *and* the custom schemes - a custom scheme shadowing a
  built-in name would make the built-in unreachable, since both pickers resolve
  a scheme by name.
- **Nothing is invented.** A format that carries no name imports with an empty
  one for the caller to fill in; a scheme called `Untitled` that the user then
  saves is worse than a field they have to complete.
- **Errors are written for whoever pasted the text.** "A scheme needs 16 ANSI
  colors; `color` has 8" rather than a parser state. An unparseable *line* in an
  Xresources paste is skipped (`*background: black` is legal and not something
  to guess at) but a missing slot fails the import and says which.

## Finding a setting at all

Six Settings pages fixed "the clipboard controls are midway down a twelve-row
Terminal list". They did not fix having to guess *which* page, so the Settings
window has a search box over `controllers::settings_catalog`: every setting on
every page, with its description, the words people actually use for it
(`right-click` finds Mouse paste), and the keyboard gesture that does the same
thing (`ctrl+shift+b` finds the sidebar toggle). The results take the page's
place while there is something in the box; opening one shows its page with that
setting's row outlined and scrolled into view.

A page draws each row's title, sentence and shortcut from the catalog
(`settings_rows::setting_row` looks the entry up by page and label), so the
words on the page and the words the search matches cannot drift apart. Tests
hold the rest together: every setting's group exists for its page, every group
has a setting, no page uses a label twice, and
`every_setting_the_search_offers_has_a_row_to_land_on` draws each page with no
display and checks that the jump found its row.

## A settings row

A row is the setting's name, one plain sentence, and its control lined up on the
right; an on/off setting is a switch. `controllers::settings_layout` decides the
shape: when the window is too narrow for the words to stay readable beside the
control, the control goes under them, and the pages list keeps only its icons.
A new setting is an entry in the catalog and one `setting_row` (or `toggle_row`,
`choice_row`) with the same label.

## Bundled scheme credits

The entire [terminal.sexy](https://terminal.sexy) collection
([stayradiated/terminal.sexy](https://github.com/stayradiated/terminal.sexy),
`dist/schemes/collection`) ships with OpenXterm, as **both** terminal color
schemes and application UI themes. terminal.sexy is MIT licensed, Copyright (c)
2014 George Czabania; each scheme is credited to the author it is published
under.

| Scheme | Author |
| --- | --- |
| Dawn | Escapist |
| Gotham | whatyouhide |
| hund | hund |
| Hybrid | w0ng |
| Invisibone | Baskerville |
| jmbi | jmbi |
| Kasugano | Kori Ayakashi |
| Monokai | Cacodaimon |
| Mostly Bright | m83 |
| Navy and Ivory | hal |
| Pretty and Pastel | IWAFU |
| s3r0 modified | earsplit |
| Sweet Love | Boroshlawa |
| Trim Yer Beard | franksn |
| Vacuous 2 | hal |
| Visibone Alt. 2 | Gutterslob |
| X::DotShare | crshd |
| X::Erosion | earsplit |
| Yousai | Kori |

The theme picker shows the author beside the name, under a
`terminal.sexy collection` heading.

### How they are stored

`src/collection_schemes.rs` holds each scheme exactly as published - name,
author, background, foreground, sixteen ANSI slots - and nothing else. Both
consumers derive from that one table:

- **Terminal**: a direct copy. `CollectionScheme::term_theme` maps the scheme
  onto a `TermTheme`, because a terminal theme *is* a background, a foreground
  and sixteen ANSI slots. `term_render::builtin_themes()` is the full built-in
  list; do not enumerate `BUILTIN_THEMES` directly, it is only the hand-written
  few.
- **UI chrome**: derived. `controllers::theme_palette::derive_chrome` lifts a
  surface ramp from the scheme's background toward its foreground and takes the
  accent from its most chromatic bright ANSI slot. See §9 of
  `docs/development/ui-polish-handoff.md` for why the ramp is lifted rather than
  read out of the scheme's own greys. `CollectionScheme::rgb_colors` is how it
  reads a published scheme without naming a graphics type.

**Adding a scheme** is a row in `COLLECTION_SCHEMES`, a `UiTheme` variant whose
`label()` is the scheme's published name, and a row in the table above. Nothing
else - do not hand-write a palette for a scheme that has a published one. Both
pickers and the contrast readout pick it up from there.

`Monokai` used to be a hand-written port in both places and now comes from the
collection under the same name, so saved preferences naming it keep resolving.

The remaining named UI schemes (Nord, Solarized, Gruvbox, Dracula, Tokyo Night,
One Dark) are hand-written ports of their upstream published values and should
stay faithful to them. `Espresso`, `OpenXterm Dark` and `High Contrast` are ours.
Their palettes are `ChromePalette` literals in
`controllers::theme_palette::palette_for`, not in the shell: adding one is a
literal there plus the `UiTheme` bookkeeping in `ui_prefs`, and no drawing code
changes.

## OpenXterm's own schemes

Graphite, Ink, Ember and Moss, each dark and light. A scheme is three colors in
`theme_palette::own_scheme`: a page, the text on it, and one accent. The rest is
the ramp every scheme gets.

- **Near-grey surfaces.** People look at them for hours, and what is in the
  terminal has to carry the color. `openxterms_own_schemes_have_quiet_surfaces`
  holds them to it.
- **One accent per scheme**, from what the scheme is named after. Graphite's is
  a light or dark grey: no color at all in the window.
- **Light and dark are each composed**, not one turned around.

## Terminal schemes that match a window scheme

`src/window_schemes.rs` has a terminal scheme for every OpenXterm and ported
window scheme, under the same name and with the same background
(`every_named_window_scheme_has_a_terminal_scheme_of_that_name`). Choosing one
does not choose the other.

- In OpenXterm's eight the hues are close to one lightness, apart from red,
  which is deeper in the dark ones so that white shows on it. Every slot
  programs print text in is at 4.5:1 or better, slot 8 (comments) at 3.5:1. In
  the light ones "white" is a grey and "bright white" a darker one, since
  programs print text in both; white text on a colored bar is faint there.
- The ported ones are the published values, from
  [Nord](https://github.com/nordtheme/alacritty),
  [Solarized](https://github.com/altercation/solarized),
  [Gruvbox](https://github.com/morhetz/gruvbox-contrib),
  [Dracula](https://github.com/dracula/xresources),
  [Tokyo Night](https://github.com/folke/tokyonight.nvim) and
  [One Dark](https://github.com/joshdick/onedark.vim). Two differ where the
  published file leaves text that cannot be read; the module says which.
- A name added here may be one a user's own scheme already has. Theirs wins
  (`term_render::available_themes`).
- Bold text has no bold font, so its color moves a third further from what it is
  on: lighter on dark, darker on light.
