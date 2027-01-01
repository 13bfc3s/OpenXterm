use eframe::egui::{Color32, FontId};
use eframe::epaint::text::ByteRangeExt;
use openxterm::term_render::{builtin_themes, effective_colors, line_layout, url_at, TermTheme};
use openxterm::term_screen::TerminalBuffer;

#[test]
fn url_at_finds_the_span_covering_a_column() {
    let line = "see https://example.com/path for details";
    let start = line.find("https").unwrap(); // char index == byte index here (ASCII)

    // A column inside the URL returns the whole span up to whitespace.
    assert_eq!(
        url_at(line, start).as_deref(),
        Some("https://example.com/path")
    );
    assert_eq!(
        url_at(line, start + 5).as_deref(),
        Some("https://example.com/path")
    );

    // Columns before and after the URL match nothing.
    assert_eq!(url_at(line, 0), None);
    assert_eq!(url_at(line, start + 40), None);

    // http and https both match; a bare word does not.
    assert_eq!(url_at("x http://a.b c", 2).as_deref(), Some("http://a.b"));
    assert_eq!(url_at("not a link here", 4), None);
}

#[test]
fn url_at_is_indexed_by_cell_column_not_extracted_char_offset() {
    // The Ctrl+click handler passes a grid cell column, so it feeds url_at a
    // string with exactly one base glyph per cell. Combining marks and wide
    // characters to the left of a link must not shift that mapping.
    for (source, link_col) in [
        ("e\u{0301} http://x.com", 2), // a combining mark occupies no column
        ("中 http://x.com", 3),        // a wide char occupies two columns
    ] {
        let mut buffer = TerminalBuffer::new(40, 1);
        buffer.feed(source.as_bytes());
        let row = &buffer.screen().styled_lines()[0];
        // One base glyph per cell means the char index equals the cell column.
        let column_text: String = row.iter().map(|c| c.character).collect();
        assert_eq!(column_text.chars().nth(link_col), Some('h'));
        assert_eq!(
            url_at(&column_text, link_col).as_deref(),
            Some("http://x.com"),
            "link at cell column {link_col} in {source:?}"
        );
    }

    // Regression guard: the copy/extraction string interleaves the combining
    // mark, so indexing it by the cell column lands before the link and fails
    // to detect it -- exactly the drift the cell-column path above avoids.
    let mut buffer = TerminalBuffer::new(40, 1);
    buffer.feed("e\u{0301} http://x.com".as_bytes());
    assert_eq!(url_at(&buffer.screen().screen_lines()[0], 2), None);
}

const FG: Color32 = Color32::from_rgb(220, 220, 220);
const BG: Color32 = Color32::from_rgb(20, 20, 20);

fn test_theme() -> TermTheme {
    TermTheme {
        foreground: FG,
        background: BG,
        ..builtin_themes().swap_remove(0)
    }
}

#[test]
fn layout_merges_equal_style_runs_into_single_sections() {
    let mut buffer = TerminalBuffer::new(40, 2);
    buffer.feed(b"plain \x1b[31mred red\x1b[0m plain");

    let cells = &buffer.screen().styled_lines()[0];
    let job = line_layout(cells, FontId::monospace(12.0), &test_theme());

    // Three runs: default, red, default.
    assert_eq!(job.sections.len(), 3);
    assert_eq!(job.text, "plain red red plain");
    assert_eq!(job.sections[0].format.color, FG);
    assert_ne!(job.sections[1].format.color, FG);
    assert_eq!(job.sections[2].format.color, FG);
}

#[test]
fn empty_lines_render_a_placeholder_space() {
    let job = line_layout(&[], FontId::monospace(12.0), &test_theme());
    assert_eq!(job.text, " ");
}

#[test]
fn split_pane_rows_stack_vertically_inside_the_horizontal_layout() {
    // Regression guard for a "terminal shows no line breaks" report: panes
    // are laid out inside a horizontal row (the Right split, also the
    // single-pane default), so each pane must force a top-down layout or its
    // line_layout row labels flow left-to-right onto one visual line. This
    // renders rows the way render_terminal_pane does and asserts they stack.
    let mut buffer = TerminalBuffer::new(40, 6);
    buffer.feed(b"line one\r\nsecond line\r\nthird line\r\nfourth");

    let ctx = eframe::egui::Context::default();
    // Match the real app: the bundled symbol font is appended to the
    // Monospace family, which is what fonts.row_height() measures.
    ctx.set_fonts(openxterm::terminal_fonts::terminal_font_definitions());
    let input = eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(800.0, 600.0),
        )),
        ..Default::default()
    };

    let theme = test_theme();
    let mut rects: Vec<eframe::egui::Rect> = Vec::new();
    ctx.run_ui(input, |ui| {
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            let font = FontId::monospace(14.0);
            let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
            let lines = buffer.screen().styled_lines();
            let total = lines.len();
            // Replicate the split-pane nesting: a horizontal row wraps each
            // pane via allocate_ui, so the pane ui inherits a horizontal layout.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // The fix render_terminal_pane uses: allocate the pane with an
                // explicit top-down layout so rows stack despite the horizontal
                // parent. Without it (plain allocate_ui) the rows flow sideways.
                ui.allocate_ui_with_layout(
                    eframe::egui::vec2(400.0, 500.0),
                    eframe::egui::Layout::top_down(eframe::egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        eframe::egui::ScrollArea::vertical().show_rows(
                            ui,
                            line_height,
                            total,
                            |ui, range| {
                                for index in range {
                                    let response =
                                        ui.label(line_layout(&lines[index], font.clone(), &theme));
                                    rects.push(response.rect);
                                }
                            },
                        );
                    },
                );
            });
        });
    })
    .textures_delta
    .clear();

    assert!(rects.len() >= 4, "expected a rect per rendered row");
    // Each row must begin at or below the previous row's bottom.
    for pair in rects.windows(2) {
        assert!(
            pair[1].top() >= pair[0].bottom() - 0.5,
            "rows collapsed onto one line: {:?} then {:?}",
            pair[0],
            pair[1]
        );
    }
    // And rows must have real height, not zero.
    assert!(rects[0].height() > 1.0, "row height collapsed to zero");
}

#[test]
fn layout_emits_combining_marks_with_their_base_glyph() {
    let mut buffer = TerminalBuffer::new(20, 1);
    // "café" with a decomposed accent, plus a wide CJK base carrying a mark.
    buffer.feed("cafe\u{0301} 中\u{0301}".as_bytes());

    let cells = &buffer.screen().styled_lines()[0];
    let job = line_layout(cells, FontId::monospace(12.0), &test_theme());

    // The rendered text carries the marks and skips the wide continuation
    // cell (no interior NUL), so the grapheme count matches the source.
    assert_eq!(job.text, "cafe\u{0301} 中\u{0301}");
    assert!(!job.text.contains('\u{0}'));
}

#[test]
fn inverse_swaps_foreground_and_background() {
    let mut buffer = TerminalBuffer::new(10, 1);
    buffer.feed(b"\x1b[7mx");

    let style = buffer.screen().styled_lines()[0][0].style;
    let (fg, bg) = effective_colors(&style, &test_theme());
    assert_eq!(fg, BG);
    assert_eq!(bg, FG);
}

#[test]
fn bold_brightens_the_foreground() {
    let mut buffer = TerminalBuffer::new(10, 1);
    buffer.feed(b"\x1b[1mx");

    let style = buffer.screen().styled_lines()[0][0].style;
    let (fg, _) = effective_colors(&style, &test_theme());
    assert!(fg.r() > FG.r());
}

/// Bold stands out from what it is on. Made lighter on a light background, it
/// was the faintest text on the screen.
#[test]
fn bold_darkens_the_foreground_on_a_light_background() {
    let light = TermTheme {
        foreground: BG,
        background: FG,
        ..test_theme()
    };
    let bold = |bytes: &[u8], theme: &TermTheme| {
        let mut buffer = TerminalBuffer::new(10, 1);
        buffer.feed(bytes);
        effective_colors(&buffer.screen().styled_lines()[0][0].style, theme).0
    };
    let green = light.ansi[2];
    assert!(bold(b"\x1b[1;32mx", &light).g() < green.g());
    // By the cell's own background, not the scheme's: here it is the other way
    // around in each.
    assert!(bold(b"\x1b[1;7mx", &light).r() > FG.r());
    assert!(bold(b"\x1b[1;7mx", &test_theme()).r() < BG.r());
}

#[test]
fn themes_recolor_the_named_ansi_slots() {
    use openxterm::term_render::{theme_by_name, themed_color};
    use openxterm::term_screen::TermColor;

    let slate = theme_by_name("Slate Dark", &[]);
    assert_ne!(slate.ansi[1], theme_by_name("Dark", &[]).ansi[1]);
    assert_eq!(themed_color(TermColor::Indexed(1), &slate), slate.ansi[1]);
    // The 256-color cube stays theme-independent.
    assert_eq!(
        themed_color(TermColor::Indexed(196), &slate),
        Color32::from_rgb(255, 0, 0)
    );
    // Unknown names fall back to the default theme.
    assert_eq!(theme_by_name("nope", &[]).name, "Dark");
}

#[test]
fn highlighting_marks_urls_ips_and_keywords_in_uncolored_text() {
    use openxterm::term_render::highlight_cells;
    use openxterm::term_screen::TermColor;

    let mut buffer = TerminalBuffer::new(80, 2);
    buffer.feed(b"ERROR at 10.0.0.7 see https://example.com/x now");
    let mut cells = buffer.screen().styled_lines()[0].clone();
    highlight_cells(&mut cells);

    let text: String = cells.iter().map(|c| c.character).collect();
    let at = |needle: &str| text.find(needle).unwrap();

    assert_eq!(cells[at("ERROR")].style.fg, Some(TermColor::Indexed(9)));
    assert_eq!(cells[at("10.0.0.7")].style.fg, Some(TermColor::Indexed(14)));
    let url = at("https://");
    assert_eq!(cells[url].style.fg, Some(TermColor::Indexed(12)));
    assert!(cells[url].style.underline);
    // The URL span stops at whitespace: "now" stays unstyled.
    assert_eq!(cells[at("now")].style.fg, None);
    // Plain words are untouched.
    assert_eq!(cells[at("see")].style.fg, None);
}

#[test]
fn highlighting_leaves_application_colored_cells_alone() {
    use openxterm::term_render::highlight_cells;
    use openxterm::term_screen::TermColor;

    let mut buffer = TerminalBuffer::new(40, 2);
    buffer.feed(b"\x1b[32merror\x1b[0m error");
    let mut cells = buffer.screen().styled_lines()[0].clone();
    highlight_cells(&mut cells);

    // The green "error" keeps its color; the plain one is highlighted.
    assert_eq!(cells[0].style.fg, Some(TermColor::Indexed(2)));
    assert_eq!(cells[6].style.fg, Some(TermColor::Indexed(9)));
}

/// A glyph from a fallback font is drawn at its own width; on the grid what
/// it is short of (or over) its cells is made up before the next section, so
/// the text after it stays where the mouse maps columns. ASCII stays in
/// ordinary runs.
#[test]
fn off_grid_glyphs_are_spaced_onto_the_cell_grid() {
    use openxterm::term_render::{line_layout_on_grid, CellGrid};

    let mut buffer = TerminalBuffer::new(20, 1);
    buffer.feed("ab日c\u{2192}d".as_bytes());
    let cells = &buffer.screen().styled_lines()[0];

    // Cells are 6 wide; the CJK glyph draws 10 (two cells want 12) and the
    // arrow 7 (one cell wants 6).
    let advance = |text: &str| match text {
        "日" => 10.0,
        "\u{2192}" => 7.0,
        _ => 6.0,
    };
    let grid = CellGrid {
        cell_width: 6.0,
        advance: &advance,
    };
    let job = line_layout_on_grid(cells, FontId::monospace(12.0), &test_theme(), Some(&grid));

    let spaced: Vec<(String, f32)> = job
        .sections
        .iter()
        .map(|section| {
            (
                job.text[section.byte_range.as_usize()].to_string(),
                section.leading_space,
            )
        })
        .collect();
    assert_eq!(
        spaced,
        vec![
            ("ab".to_string(), 0.0),
            // egui itself puts the run's own spacing (2.0 and -1.0) in front.
            ("日".to_string(), -2.0),
            ("c".to_string(), 2.0),
            ("\u{2192}".to_string(), 1.0),
            ("d".to_string(), -1.0),
        ]
    );
}

/// Glyphs that miss their cells by the same amount share a section, so a row
/// of Chinese or of braille is one run and not one section a character.
#[test]
fn alike_off_grid_glyphs_share_a_run() {
    use openxterm::term_render::{line_layout_on_grid, CellGrid};

    let mut buffer = TerminalBuffer::new(20, 1);
    buffer.feed("\u{65e5}\u{672c}\u{8a9e}ab".as_bytes());
    let cells = &buffer.screen().styled_lines()[0];
    let advance = |text: &str| if text.is_ascii() { 6.0 } else { 10.0 };
    let grid = CellGrid {
        cell_width: 6.0,
        advance: &advance,
    };
    let job = line_layout_on_grid(cells, FontId::monospace(12.0), &test_theme(), Some(&grid));
    assert_eq!(job.sections.len(), 2);
    assert_eq!(job.sections[0].format.extra_letter_spacing, 2.0);
    assert_eq!(job.sections[1].leading_space, 2.0);
}

/// A combining mark takes no room, so the spacing that keeps a run on the grid
/// must not be added for it: the cell gets a section of its own.
#[test]
fn a_combining_mark_does_not_push_the_row_off_the_grid() {
    use openxterm::term_render::{line_layout_on_grid, CellGrid};

    let mut buffer = TerminalBuffer::new(20, 1);
    buffer.feed("abe\u{0301}cd".as_bytes());
    let cells = &buffer.screen().styled_lines()[0];
    let advance = |_: &str| 6.25;
    let grid = CellGrid {
        cell_width: 6.0,
        advance: &advance,
    };
    let job = line_layout_on_grid(cells, FontId::monospace(12.0), &test_theme(), Some(&grid));
    let laid: Vec<(String, f32, f32)> = job
        .sections
        .iter()
        .map(|section| {
            (
                job.text[section.byte_range.as_usize()].to_string(),
                section.leading_space,
                section.format.extra_letter_spacing,
            )
        })
        .collect();
    assert_eq!(
        laid,
        vec![
            ("ab".to_string(), 0.0, -0.25),
            ("e\u{0301}".to_string(), -0.25, 0.0),
            // The quarter the mark's cell is over is what egui puts here.
            ("cd".to_string(), 0.0, -0.25),
        ]
    );
}

/// With the fonts the terminal really uses, every character of a long row is
/// drawn in the cell the mouse, the cursor and the selection think it is in.
/// The font's own advance is a fraction of a pixel off a cell, which over a
/// row adds up to whole columns.
#[test]
fn every_column_of_a_long_row_is_drawn_on_the_cell_grid() {
    use openxterm::native_window::terminal_cell_width;
    use openxterm::term_render::{line_layout_on_grid, CellGrid, DrawnWidths};

    let mut buffer = TerminalBuffer::new(120, 1);
    buffer.feed("drwxr-xr-x \x1b[1;34msrc\x1b[0m \u{2502}\u{2500}\u{2588} \u{28ff} ".as_bytes());
    buffer.feed(
        "cafe\u{0301} \x1b[7mselected\x1b[0m \u{2192} \u{65e5}\u{672c} "
            .repeat(4)
            .as_bytes(),
    );
    let cells = buffer.screen().styled_lines()[0].clone();
    assert!(cells.len() > 80, "a short row would hide the drift");

    for pixels_per_point in [1.0_f32, 1.25, 1.5, 2.0] {
        for size in [11.0, 13.0, 14.0, 15.0, 18.0] {
            let ctx = eframe::egui::Context::default();
            ctx.set_fonts(openxterm::terminal_fonts::terminal_font_definitions());
            ctx.set_pixels_per_point(pixels_per_point);
            let mut worst = (0.0_f32, 0);
            // The scale takes effect from the second frame.
            for _ in 0..2 {
                ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                    let font = FontId::monospace(size);
                    let scale = ui.pixels_per_point();
                    worst = ui.fonts_mut(|fonts| {
                        let cell_width = terminal_cell_width(fonts.glyph_width(&font, 'm'), scale);
                        let shared = std::cell::RefCell::new(fonts);
                        let widths = std::cell::RefCell::new(DrawnWidths::new(font.clone()));
                        let grid = CellGrid {
                            cell_width,
                            advance: &|text| widths.borrow_mut().of(&mut shared.borrow_mut(), text),
                        };
                        let job =
                            line_layout_on_grid(&cells, font.clone(), &test_theme(), Some(&grid));
                        let galley = shared.borrow_mut().layout_job(job);
                        let mut columns = cells
                            .iter()
                            .enumerate()
                            .filter(|(_, cell)| !cell.is_wide_continuation())
                            .map(|(column, _)| column);
                        let mut worst = (0.0_f32, 0);
                        for glyph in &galley.rows[0].glyphs {
                            if glyph.chr == '\u{0301}' {
                                continue;
                            }
                            let column = columns.next().expect("a glyph per cell");
                            let off = (glyph.pos.x - column as f32 * cell_width).abs() * scale;
                            if off > worst.0 {
                                worst = (off, column);
                            }
                        }
                        assert_eq!(columns.next(), None);
                        worst
                    });
                })
                .textures_delta
                .clear();
            }
            assert_eq!(ctx.pixels_per_point(), pixels_per_point);
            assert!(
                worst.0 < 0.1,
                "at {size} pt and {pixels_per_point}x, column {} is {} pixels off",
                worst.1,
                worst.0
            );
        }
    }
}

/// Without a grid, or when every glyph is already cell-wide, the layout is
/// exactly what it was.
#[test]
fn glyphs_already_on_the_grid_are_left_in_their_runs() {
    use openxterm::term_render::{line_layout_on_grid, CellGrid};

    let mut buffer = TerminalBuffer::new(20, 1);
    buffer.feed("ab\u{2192}cd".as_bytes());
    let cells = &buffer.screen().styled_lines()[0];
    let advance = |_: &str| 6.0;
    let grid = CellGrid {
        cell_width: 6.0,
        advance: &advance,
    };
    let job = line_layout_on_grid(cells, FontId::monospace(12.0), &test_theme(), Some(&grid));
    assert_eq!(job.sections.len(), 1);
    assert_eq!(job.text, "ab\u{2192}cd");
}

/// Joiners and variation selectors steer how characters are shown but are
/// never drawn themselves: a font without them drew a box that pushed the
/// next cell's character aside. They stay in the copied text.
#[test]
fn invisible_format_characters_are_not_drawn_but_are_kept() {
    let mut buffer = TerminalBuffer::new(20, 1);
    buffer.feed("\u{2764}\u{fe0f}|a\u{200d}b".as_bytes());
    let cells = &buffer.screen().styled_lines()[0];
    let job = line_layout(cells, FontId::monospace(14.0), &test_theme());
    assert!(!job.text.contains('\u{fe0f}'), "{:?}", job.text);
    assert!(!job.text.contains('\u{200d}'), "{:?}", job.text);
    assert_eq!(job.text, "\u{2764}|ab");
    assert_eq!(
        buffer.screen().screen_lines()[0],
        "\u{2764}\u{fe0f}|a\u{200d}b"
    );
    assert!(!openxterm::term_render::drawn_glyph('\u{fe0f}'));
    assert!(openxterm::term_render::drawn_glyph('\u{301}'));
}

/// A Hangul syllable sent as conjoining jamo is drawn as the precomposed
/// syllable: drawn as three glyphs it was wider than its two cells and
/// covered the next one (seen live: the "|" after 한글 sent as jamo
/// disappeared). The cell keeps the jamo; only drawing composes them.
#[test]
fn conjoining_jamo_are_drawn_as_their_syllable() {
    use openxterm::term_render::composed_glyphs;
    // ᄒ + ᅡ + ᆫ = 한, ᄀ + ᅳ + ᆯ = 글.
    assert_eq!(
        composed_glyphs(&['\u{1112}', '\u{1161}', '\u{11ab}']),
        ['\u{d55c}']
    );
    assert_eq!(
        composed_glyphs(&['\u{1100}', '\u{1173}', '\u{11af}']),
        ['\u{ae00}']
    );
    // No trailing consonant: ᄀ + ᅡ = 가.
    assert_eq!(composed_glyphs(&['\u{1100}', '\u{1161}']), ['\u{ac00}']);
    // A lone leading consonant, or anything else, is drawn as it is.
    assert_eq!(composed_glyphs(&['\u{1112}']), ['\u{1112}']);
    assert_eq!(composed_glyphs(&['e', '\u{301}']), ['e', '\u{301}']);
    assert_eq!(composed_glyphs(&['\u{d55c}']), ['\u{d55c}']);
    // A following mark that is not a trailing consonant is kept after it.
    assert_eq!(
        composed_glyphs(&['\u{1100}', '\u{1161}', '\u{302e}']),
        ['\u{ac00}', '\u{302e}']
    );
}

/// The screen keeps what was sent: copying a jamo syllable gives the jamo.
#[test]
fn jamo_cells_keep_their_jamo_for_copy() {
    let mut buffer = openxterm::term_screen::TerminalBuffer::new(40, 3);
    buffer.feed("\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}|".as_bytes());
    assert_eq!(
        buffer.screen().all_lines()[0],
        "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}|"
    );
    // Two wide cells and the bar in the fifth column.
    let row = &buffer.screen().styled_lines()[0];
    assert_eq!(row[4].character, '|');
}

fn cells(text: &str) -> Vec<openxterm::term_screen::Cell> {
    text.chars()
        .map(|character| {
            let mut cell = openxterm::term_screen::Cell::default();
            cell.character = character;
            cell
        })
        .collect()
}

fn inverted(line: &[openxterm::term_screen::Cell]) -> Vec<bool> {
    line.iter().map(|cell| cell.style.inverse).collect()
}

#[test]
fn the_block_cursor_inverts_its_cell_and_pads_a_short_line() {
    use openxterm::term_render::invert_cursor_cell;
    let mut line = cells("ab");
    invert_cursor_cell(&mut line, 4, Some((4, 1)));
    assert_eq!(inverted(&line), [false, true]);
    invert_cursor_cell(&mut line, 4, Some((4, 3)));
    assert_eq!(inverted(&line), [false, true, false, true]);
    invert_cursor_cell(&mut line, 5, Some((4, 0)));
    assert_eq!(inverted(&line), [false, true, false, true]);
    invert_cursor_cell(&mut line, 4, None);
    assert_eq!(inverted(&line), [false, true, false, true]);
}

#[test]
fn a_selection_inverts_from_its_start_column_to_its_end_column() {
    use openxterm::term_render::invert_selected_cells;
    let range = Some(((2, 1), (4, 2)));
    let mut first = cells("abcd");
    invert_selected_cells(&mut first, 2, range);
    assert_eq!(inverted(&first), [false, true, true, true]);
    let mut middle = cells("abcd");
    invert_selected_cells(&mut middle, 3, range);
    assert_eq!(inverted(&middle), [true, true, true, true]);
    let mut last = cells("abcd");
    invert_selected_cells(&mut last, 4, range);
    assert_eq!(inverted(&last), [true, true, true, false]);
    let mut outside = cells("abcd");
    invert_selected_cells(&mut outside, 5, range);
    assert_eq!(inverted(&outside), [false; 4]);
    let mut short = cells("ab");
    invert_selected_cells(&mut short, 4, Some(((4, 0), (4, 9))));
    assert_eq!(inverted(&short), [true, true]);
}

/// How a row is drawn on the grid: each character and the column it is at, in
/// the order drawn. Marks, which take no room, are left out.
fn drawn_on_grid(text: &str) -> Vec<(char, f32)> {
    use openxterm::native_window::terminal_cell_width;
    use openxterm::term_render::{line_layout_on_grid, CellGrid, DrawnWidths};

    thread_local! {
        static CTX: eframe::egui::Context = {
            let ctx = eframe::egui::Context::default();
            ctx.set_fonts(openxterm::terminal_fonts::terminal_font_definitions());
            ctx.run_ui(eframe::egui::RawInput::default(), |_| {}).textures_delta.clear();
            ctx
        };
    }
    let mut buffer = TerminalBuffer::new(300, 1);
    buffer.feed(text.as_bytes());
    let cells = buffer.screen().styled_lines()[0].clone();
    CTX.with(|ctx| {
        ctx.fonts_mut(|fonts| {
            let font = FontId::monospace(14.0);
            let cell_width = terminal_cell_width(fonts.glyph_width(&font, 'm'), 1.0);
            let shared = std::cell::RefCell::new(fonts);
            let widths = std::cell::RefCell::new(DrawnWidths::new(font.clone()));
            let grid = CellGrid {
                cell_width,
                advance: &|text| widths.borrow_mut().of(&mut shared.borrow_mut(), text),
            };
            let job = line_layout_on_grid(&cells, font.clone(), &test_theme(), Some(&grid));
            let galley = shared.borrow_mut().layout_job(job);
            galley.rows[0]
                .glyphs
                .iter()
                .filter(|glyph| glyph.advance_width > 0.0)
                .map(|glyph| (glyph.chr, glyph.pos.x / cell_width))
                .collect()
        })
    })
}

/// A terminal draws what is in each cell. A text engine draws Hebrew and Arabic
/// from right to left and joins the letters of many scripts; the cells then no
/// longer hold what the program put there.
#[test]
fn every_character_stays_in_its_own_cell() {
    use unicode_width::UnicodeWidthChar;

    let ranges = [
        0x21..0x3400,
        0xA000..0xAC00,
        0xD7B0..0xD800,
        0xF900..0x1_2000,
        0x1_6100..0x1_6140,
        0x1_E000..0x1_FB00,
    ];
    let all: Vec<(char, usize)> = ranges
        .into_iter()
        .flatten()
        .filter_map(char::from_u32)
        .filter_map(|ch| Some((ch, ch.width().filter(|width| matches!(width, 1 | 2))?)))
        .collect();
    assert!(all.len() > 20_000);

    // Four at a time: it is a lot of text to lay out.
    std::thread::scope(|scope| {
        for part in all.chunks(all.len().div_ceil(4)) {
            scope.spawn(move || part.chunks(20).for_each(assert_in_their_cells));
        }
    });
}

/// Each character beside itself, beside a letter, and beside the next one.
fn assert_in_their_cells(some: &[(char, usize)]) {
    let mut text = String::new();
    let mut expected = Vec::new();
    let mut column = 0;
    for &(ch, width) in some {
        for (ch, width) in [(ch, width), (ch, width), ('b', 1), (ch, width)] {
            text.push(ch);
            expected.push((ch, column));
            column += width;
        }
    }
    let drawn = drawn_on_grid(&text);
    for (at, &(ch, column)) in expected.iter().enumerate() {
        let found = drawn.get(at);
        assert!(
            found.is_some_and(|found| found.0 == ch && (found.1 - column as f32).abs() < 0.2),
            "{ch:?} (U+{:04X}) belongs in column {column}, drawn: {found:?}",
            ch as u32,
        );
    }
}
