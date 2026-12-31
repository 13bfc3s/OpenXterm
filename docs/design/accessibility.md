# Accessibility

Accessibility must be considered from the start.

## Requirements

- Keyboard navigation for all core workflows.
- High-contrast friendly UI.
- Configurable font size.
- Screen-reader-aware labels for controls where toolkit support allows.
- Avoid color-only status indicators.
- Respect desktop reduced-motion preferences where possible.

The sections below say what is held to which standard and where each rule is
enforced. The keyboard side is in [keyboard-shortcuts.md](keyboard-shortcuts.md).

## Contrast

Every built-in theme meets WCAG 2.1 AA:

| What | On | Minimum |
| --- | --- | --- |
| Body text, button text, text typed in a field | window, panels, fields, button fill | 4.5:1 |
| Weak (secondary) text | window, panels | 4.5:1 |
| Selected text | the selection fill, as it shows over the panels | 4.5:1 |
| Links, error and warning text | window, panels | 4.5:1 |
| The focus ring | panels | 3:1 |
| A terminal theme's text | its background | 4.5:1 |

Themes are designed by eye, and several (egui's own two among them) fell
short. Rather than editing each one, every built-in chrome theme passes
through `controllers::theme_palette::readable_chrome` when it is turned into
egui visuals:

- **Surfaces never change.** They are the theme's character. Text is what
  gives, and only as far as it must: `ensure_contrast` moves a color the
  shortest way toward white or black until it reaches the ratio.
- **Weak text** is drawn by egui halfway between the text color and a fade
  color, so the fade color is what is solved for.
- **Selected text and the focus ring** are one color in egui. When a mid-tone
  accent cannot be both a 3:1 ring and 4.5:1 text on its own fill, selected
  text takes the theme's text color and the accent stays in the fill.

The modern look works its surfaces out from the scheme, and holds the same
table on them with `controllers::look::readable`: text, weak text, links and
messages at 4.5:1 on every surface they are drawn on. A tab tinted with its
session's color uses less of it where the title would fall short, and the
active pane's border is kept 3:1 against the terminal it frames.
`tests/look.rs` measures all of it for every built-in theme.

Terminal themes imported from a published collection keep their published
colors, except a foreground that falls short of 4.5:1 on its background, which
is moved the least distance to it. ANSI slots are left as published: "black"
on a dark background is meant to be faint, and the scheme editor reports any
slot under 3:1 instead.

Custom schemes are not adjusted: the user chose those colors, and the scheme
editor shows their contrast readings as they are built.

`tests/theme_contrast.rs` measures every built-in theme against this table, so
a new or changed theme that falls short fails the build.

## Status and names

No state is shown by color alone. Each has a shape and a word as well,
from `controllers::status_cues`: a tab's dot is ● running, ⋯ new output or
⊗ exited, and a tunnel shows an icon and "up", "connecting", "down" or
"stopped". The word is also the state's name for a screen reader.

An icon-only button exposes a name through `native_window::accessible_name`;
without one, a screen reader reads the icon's private-use codepoint, which is
nothing. The same goes for a row that is painted rather than built from labels,
as the modern look's are; `every_control_of_the_modern_look_has_a_name_in_words`
reads the names of the main window back. The Remote files toolbar is drawn from one table
(`remote_files_toolbar::ToolbarButton`) holding each button's icon, name and
key, so the tooltip and the announced name cannot disagree.

## Motion

Settings › Terminal › Reduce motion is "As the desktop" by default. On GNOME
that reads `org.gnome.desktop.interface enable-animations` at startup; where
it cannot be read, motion stays on. With motion reduced:

- the bell, whether set to the border (the default) or the whole terminal, is a
  still border for 0.4 seconds instead of a fade;
- blinking text (SGR 5) stays lit;
- egui's own animations, such as a group opening or the scrollbar widening on
  hover, jump to their end.

The decisions are in `controllers::motion`.

## Validation

Accessibility should be reviewed before beta and before v1.0.
