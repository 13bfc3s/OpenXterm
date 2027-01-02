//! A minimal in-memory terminal screen driven by the `vte` ANSI parser.
//!
//! The screen models a fixed grid of styled cells plus scrollback. It
//! supports the escape sequences interactive shells rely on most (cursor
//! movement, line/screen erase, CR/LF/BS/TAB, SGR colors and attributes,
//! OSC window titles) and ignores the rest, so raw program output renders
//! as readable text without a full emulator.

use std::collections::VecDeque;

use unicode_width::UnicodeWidthChar;

/// Default number of scrollback lines retained above the live screen.
pub const DEFAULT_SCROLLBACK: usize = 2000;
/// Smallest scrollback a user may configure (keeps the live screen useful).
pub const MIN_SCROLLBACK: usize = 100;
/// Largest scrollback a user may configure (bounds per-pane memory use).
pub const MAX_SCROLLBACK: usize = 100_000;
/// Maximum decoded bytes accepted from one OSC 52 clipboard write.
pub const MAX_OSC52_DECODED_BYTES: usize = 512;
const MAX_OSC52_ENCODED_BYTES: usize = MAX_OSC52_DECODED_BYTES.div_ceil(3) * 4;
/// Maximum bytes accepted from one OSC 7 working-directory report.
///
/// The bound is this layer's job, not the parser's: with `std`, `vte` buffers an
/// OSC payload into an unbounded `Vec<u8>` - its `is_full()` cap only compiles
/// under `no_std` - so the far end decides how much it sends. Generous next to
/// any real path, and it is the far end that chose to be unreasonable.
pub const MAX_OSC7_BYTES: usize = 4096;
const TAB_WIDTH: usize = 8;

/// Clamp a scrollback line count to the supported range.
pub fn clamp_scrollback(limit: usize) -> usize {
    limit.clamp(MIN_SCROLLBACK, MAX_SCROLLBACK)
}

/// A color as expressed by SGR escape sequences.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TermColor {
    /// One of the 256 palette entries (0-15 named, 16-231 cube, 232-255 gray).
    Indexed(u8),
    /// A 24-bit truecolor value.
    Rgb(u8, u8, u8),
}

impl TermColor {
    /// Resolve to RGB using the standard xterm 256-color palette.
    pub fn to_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Rgb(r, g, b) => (r, g, b),
            Self::Indexed(index) => indexed_to_rgb(index),
        }
    }
}

/// The standard xterm 256-color palette.
pub fn indexed_to_rgb(index: u8) -> (u8, u8, u8) {
    const NAMED: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (205, 49, 49),
        (13, 188, 121),
        (229, 229, 16),
        (36, 114, 200),
        (188, 63, 188),
        (17, 168, 205),
        (229, 229, 229),
        (102, 102, 102),
        (241, 76, 76),
        (35, 209, 139),
        (245, 245, 67),
        (59, 142, 234),
        (214, 112, 214),
        (41, 184, 219),
        (255, 255, 255),
    ];
    match index {
        0..=15 => NAMED[index as usize],
        16..=231 => {
            let value = index - 16;
            let steps = [0u8, 95, 135, 175, 215, 255];
            (
                steps[(value / 36) as usize],
                steps[((value / 6) % 6) as usize],
                steps[(value % 6) as usize],
            )
        }
        232..=255 => {
            let gray = 8 + (index - 232) * 10;
            (gray, gray, gray)
        }
    }
}

/// Text attributes carried by each cell.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CellStyle {
    pub fg: Option<TermColor>,
    pub bg: Option<TermColor>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
    pub blink: bool,
}

/// Maximum zero-width combining marks retained on one cell's base glyph.
/// Bounds per-cell memory while covering real grapheme clusters (a base
/// plus stacked diacritics, or an emoji variation-selector/ZWJ mark);
/// marks beyond the cap are dropped rather than shifting the grid, which
/// also keeps pathological zero-width bursts from growing a cell without
/// limit.
pub const MAX_COMBINING_MARKS: usize = 3;

/// Sentinel filling unused combining slots. A genuine combining mark is
/// never NUL (control bytes never reach `print`), so it is unambiguous.
const NO_MARK: char = '\u{0}';

/// One character cell on the screen: a base glyph, any zero-width marks
/// combined onto it, and its style. Kept `Copy` and free of heap storage
/// so the grid stays a flat buffer that clones cheaply for rendering.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cell {
    pub character: char,
    /// Zero-width marks combined onto `character`, in arrival order;
    /// unused trailing slots hold [`NO_MARK`]. Empty in the common case.
    combining: [char; MAX_COMBINING_MARKS],
    pub style: CellStyle,
    /// Set on a row's last cell when output continued past it onto the next
    /// row by autowrap: the two rows are one line that was wider than the
    /// screen. Reflow joins and re-wraps such rows when the width changes.
    ///
    /// Kept on the cell rather than beside the row so it travels with the row
    /// through every scroll, insert and delete without separate bookkeeping,
    /// and so anything that rewrites the last cell (printing, erasing) also
    /// ends the wrap — a line edited in place is no longer the same line.
    wrapped: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            character: ' ',
            combining: [NO_MARK; MAX_COMBINING_MARKS],
            style: CellStyle::default(),
            wrapped: false,
        }
    }
}

/// Placeholder character stored in the trailing cell of a wide (two
/// column) character; renderers skip it.
pub const WIDE_CONTINUATION: char = '\u{0}';

impl Cell {
    /// A cell holding `character` with the given style and no combining
    /// marks.
    fn styled(character: char, style: CellStyle) -> Self {
        Self {
            character,
            combining: [NO_MARK; MAX_COMBINING_MARKS],
            style,
            wrapped: false,
        }
    }

    /// An unstyled space with nothing combined onto it and no wrap mark: a cell
    /// that can be trimmed without losing anything. A wrap-marked space is
    /// kept, because trimming it would also drop the mark that joins its row to
    /// the next.
    fn is_blank(&self) -> bool {
        self.character == ' '
            && !self.has_combining()
            && self.style == CellStyle::default()
            && !self.wrapped
    }

    /// Whether this cell is the hidden second column of a wide character.
    pub fn is_wide_continuation(&self) -> bool {
        self.character == WIDE_CONTINUATION
    }

    /// Whether any zero-width combining marks are attached to this cell.
    pub fn has_combining(&self) -> bool {
        self.combining[0] != NO_MARK
    }

    /// The zero-width combining marks attached to this cell's base glyph,
    /// in arrival order.
    pub fn combining_marks(&self) -> impl Iterator<Item = char> + '_ {
        self.combining
            .iter()
            .copied()
            .take_while(|&mark| mark != NO_MARK)
    }

    /// This cell's full grapheme: the base character followed by any
    /// combining marks. Text extraction (copy, search, history) and
    /// rendering use this so composed/accented text round-trips intact.
    pub fn glyph(&self) -> impl Iterator<Item = char> + '_ {
        std::iter::once(self.character).chain(self.combining_marks())
    }

    /// Attach a zero-width combining mark. Returns `false` (dropping the
    /// mark) once the cell's bounded combining capacity is full.
    fn push_combining(&mut self, mark: char) -> bool {
        for slot in &mut self.combining {
            if *slot == NO_MARK {
                *slot = mark;
                return true;
            }
        }
        false
    }

    /// Reset to a blank base glyph with no combining marks, leaving the
    /// style intact. Used when hiding a blinking cell for a frame.
    pub fn clear_glyph(&mut self) {
        self.character = ' ';
        self.combining = [NO_MARK; MAX_COMBINING_MARKS];
    }
}

/// Grid state implementing `vte::Perform`. Feed it bytes via [`TerminalBuffer`].
#[derive(Clone, Debug)]
pub struct TermScreen {
    cols: usize,
    rows: usize,
    grid: Vec<Vec<Cell>>,
    cursor_row: usize,
    cursor_col: usize,
    pen: CellStyle,
    scrollback: VecDeque<Vec<Cell>>,
    max_scrollback: usize,
    title: Option<String>,
    saved_primary: Option<SavedScreen>,
    /// DECSTBM top/bottom margins (inclusive); `None` means full screen.
    scroll_margins: Option<(usize, usize)>,
    /// DECTCEM: whether the cursor should be drawn.
    cursor_visible: bool,
    /// Whether the application enabled bracketed paste (`CSI ?2004h`).
    bracketed_paste: bool,
    /// DECAWM: wrap at the right margin (`CSI ?7h`, default on).
    autowrap: bool,
    /// DECCKM: cursor keys send SS3 (`ESC O A`) instead of CSI form.
    application_cursor_keys: bool,
    /// IRM (`CSI 4h`): printed characters shift the rest of the line right.
    insert_mode: bool,
    /// DECOM (`CSI ?6h`): cursor addressing is relative to the margins.
    origin_mode: bool,
    /// Last printed character, for REP (`CSI b`).
    last_printed: Option<char>,
    /// Tab stop columns (HTS/TBC); defaults to every eight columns.
    tab_stops: std::collections::BTreeSet<usize>,
    /// DECSCUSR cursor shape.
    cursor_style: CursorStyle,
    /// Mouse reporting requested by the application (`CSI ?1000/1002/1003h`).
    mouse_mode: MouseMode,
    /// Whether SGR mouse encoding is active (`CSI ?1006h`).
    sgr_mouse: bool,
    /// DECSC/DECRC and `CSI s`/`CSI u` cursor save slot.
    saved_cursor: Option<(usize, usize, CellStyle)>,
    /// Reply bytes queued for the application (DSR/CPR/DA answers); the
    /// host drains these with [`TermScreen::take_responses`] and writes
    /// them back to the PTY.
    pending_responses: Vec<u8>,
    /// The working directory a shell last reported through OSC 7, kept until
    /// taken. State rather than an event, but surfaced as a take so a follower
    /// acts on a *change* - re-issuing the same directory every prompt must not
    /// keep yanking a browser the user has since moved.
    pending_cwd: Option<ReportedCwd>,
    /// Text the application placed on the clipboard via OSC 52.
    pending_clipboard: Option<String>,
    /// Authorization snapshot applied when OSC 52 output is parsed.
    osc52_write_allowed: bool,
    /// Whether G0/G1 are designated as the DEC special graphics charset.
    g0_graphics: bool,
    g1_graphics: bool,
    /// Active charset slot: false = G0 (SI), true = G1 (SO).
    shift_out: bool,
    /// Lines dropped from the front of scrollback after hitting the cap;
    /// lets the UI translate stored line indexes across evictions.
    scrollback_evicted: u64,
    /// Number of times the application rang the terminal bell (BEL, 0x07).
    /// A monotonic generation the UI diffs to drive the visual bell.
    bell_count: u64,
    /// When set, finalized lines (those scrolling into scrollback) are
    /// captured as plain text into `pending_history` for on-disk logging.
    record_history: bool,
    /// Finalized plain-text lines awaiting a drain by the host, oldest
    /// first. Only populated while `record_history` is set.
    pending_history: Vec<String>,
}

/// DECSCUSR cursor shapes (blink variants map to their steady shape).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CursorStyle {
    #[default]
    Block,
    Underline,
    Bar,
}

/// Which pointer events the application asked to receive.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MouseMode {
    #[default]
    Off,
    /// `?1000`: button presses and releases.
    Clicks,
    /// `?1002`: presses, releases, and drag motion.
    Drag,
    /// `?1003`: all motion.
    Any,
}

/// The button code a motion report should carry, or `None` when the application
/// did not ask for motion.
///
/// `?1002` reports only while a button is held. `?1003` reports whenever the
/// pointer moves, using the no-button code 3 when nothing is down. `?1000` and
/// `?1000`-off never report motion at all.
pub fn mouse_motion_button(mode: MouseMode, held: Option<u8>) -> Option<u8> {
    match mode {
        MouseMode::Drag => held,
        MouseMode::Any => Some(held.unwrap_or(NO_BUTTON)),
        MouseMode::Off | MouseMode::Clicks => None,
    }
}

/// The xterm code for "no button", used by `?1003` motion and by X10 releases.
pub const NO_BUTTON: u8 = 3;

/// Added to a button code to mark an event as pointer motion. Bit 5 is the
/// motion flag in both the SGR and the legacy X10 encoding, so one offset
/// produces the right bytes for either.
pub const MOTION_FLAG: u8 = 32;

/// Encode a mouse event for the application. `button` uses xterm codes
/// (0 left, 1 middle, 2 right, 64 wheel up, 65 wheel down); `col`/`row`
/// are 0-based screen cells. Uses SGR encoding when `sgr` is set,
/// otherwise the legacy X10 byte encoding (with its coordinate limits).
pub fn encode_mouse_event(button: u8, col: usize, row: usize, pressed: bool, sgr: bool) -> Vec<u8> {
    if sgr {
        format!(
            "\x1b[<{button};{};{}{}",
            col + 1,
            row + 1,
            if pressed { 'M' } else { 'm' }
        )
        .into_bytes()
    } else {
        // X10 encoding cannot express releases per button; release is 3.
        let code = if pressed { button } else { NO_BUTTON };
        let clamp = |value: usize| (value + 33).min(255) as u8;
        vec![0x1b, b'[', b'M', 32 + code, clamp(col), clamp(row)]
    }
}

/// Primary-screen state stashed while the alternate screen is active.
#[derive(Clone, Debug)]
struct SavedScreen {
    grid: Vec<Vec<Cell>>,
    cursor_row: usize,
    cursor_col: usize,
    pen: CellStyle,
}

impl TermScreen {
    pub fn new(cols: usize, rows: usize) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        Self {
            cols,
            rows,
            grid: vec![vec![Cell::default(); cols]; rows],
            cursor_row: 0,
            cursor_col: 0,
            pen: CellStyle::default(),
            scrollback: VecDeque::new(),
            max_scrollback: DEFAULT_SCROLLBACK,
            title: None,
            saved_primary: None,
            scroll_margins: None,
            cursor_visible: true,
            bracketed_paste: false,
            autowrap: true,
            application_cursor_keys: false,
            insert_mode: false,
            origin_mode: false,
            last_printed: None,
            tab_stops: (0..cols).filter(|col| col % TAB_WIDTH == 0).collect(),
            cursor_style: CursorStyle::Block,
            mouse_mode: MouseMode::Off,
            sgr_mouse: false,
            saved_cursor: None,
            pending_responses: Vec::new(),
            pending_clipboard: None,
            pending_cwd: None,
            osc52_write_allowed: false,
            g0_graphics: false,
            g1_graphics: false,
            shift_out: false,
            scrollback_evicted: 0,
            bell_count: 0,
            record_history: false,
            pending_history: Vec::new(),
        }
    }

    /// Total lines evicted from scrollback so far; monotonically increases.
    pub fn scrollback_evicted(&self) -> u64 {
        self.scrollback_evicted
    }

    /// Set whether subsequently parsed OSC 52 writes may be queued.
    /// Denied writes are discarded at parse time and cannot replay after focus changes.
    pub fn set_osc52_write_allowed(&mut self, allowed: bool) {
        self.osc52_write_allowed = allowed;
    }

    /// Take the working directory reported since this was last called.
    pub fn take_reported_cwd(&mut self) -> Option<ReportedCwd> {
        self.pending_cwd.take()
    }

    /// Take text the application copied via OSC 52, if any.
    pub fn take_clipboard(&mut self) -> Option<String> {
        self.pending_clipboard.take()
    }

    pub fn mouse_mode(&self) -> MouseMode {
        self.mouse_mode
    }

    pub fn sgr_mouse(&self) -> bool {
        self.sgr_mouse
    }

    /// Drain reply bytes owed to the application (answers to cursor
    /// position and device attribute queries).
    pub fn take_responses(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.pending_responses)
    }

    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    pub fn bracketed_paste(&self) -> bool {
        self.bracketed_paste
    }

    pub fn application_cursor_keys(&self) -> bool {
        self.application_cursor_keys
    }

    /// Whether the alternate screen is active (a full-screen app is
    /// running).
    pub fn alternate_screen_active(&self) -> bool {
        self.saved_primary.is_some()
    }

    pub fn cursor_style(&self) -> CursorStyle {
        self.cursor_style
    }

    fn next_tab_stop(&self, col: usize) -> usize {
        self.tab_stops
            .range(col + 1..self.cols)
            .next()
            .copied()
            .unwrap_or(self.cols - 1)
    }

    fn previous_tab_stop(&self, col: usize) -> usize {
        self.tab_stops
            .range(..col)
            .next_back()
            .copied()
            .unwrap_or(0)
    }

    /// Cursor position as an index into [`TermScreen::all_lines`] /
    /// [`TermScreen::styled_lines`] output plus a column, for rendering.
    pub fn cursor_in_all_lines(&self) -> (usize, usize) {
        let (row, col) = self.cursor();
        (self.scrollback.len() + row, col)
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cursor(&self) -> (usize, usize) {
        // In the deferred-wrap state the active position is the last column.
        (self.cursor_row, self.cursor_col.min(self.cols - 1))
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// Current screen rows as plain strings with trailing blanks trimmed.
    pub fn screen_lines(&self) -> Vec<String> {
        self.grid.iter().map(|row| row_to_string(row)).collect()
    }

    /// Scrollback followed by the live screen as plain strings.
    pub fn all_lines(&self) -> Vec<String> {
        self.scrollback
            .iter()
            .map(|row| row_to_string(row))
            .chain(self.screen_lines())
            .collect()
    }

    /// Scrollback followed by the live screen as styled cell rows, with
    /// trailing blank cells trimmed from each row.
    pub fn styled_lines(&self) -> Vec<Vec<Cell>> {
        self.styled_lines_range(0..self.line_count())
    }

    /// Total number of lines in scrollback plus the live screen.
    pub fn line_count(&self) -> usize {
        self.scrollback.len() + self.rows
    }

    /// A slice of [`TermScreen::styled_lines`] without cloning the whole
    /// buffer; `range` is clamped to the available lines.
    pub fn styled_lines_range(&self, range: std::ops::Range<usize>) -> Vec<Vec<Cell>> {
        let end = range.end.min(self.line_count());
        let start = range.start.min(end);
        (start..end)
            .map(|index| {
                let row = if index < self.scrollback.len() {
                    &self.scrollback[index]
                } else {
                    &self.grid[index - self.scrollback.len()]
                };
                let trimmed_len = row
                    .iter()
                    .rposition(|cell| !cell.is_blank())
                    .map_or(0, |position| position + 1);
                row[..trimmed_len].to_vec()
            })
            .collect()
    }

    /// Plain text between two (line, column) positions (inclusive), with
    /// line indexes into [`TermScreen::all_lines`] output and trailing
    /// blanks trimmed per row. Endpoints may be given in either order.
    pub fn text_in_range(&self, start: (usize, usize), end: (usize, usize)) -> String {
        let (start, end) = if end < start {
            (end, start)
        } else {
            (start, end)
        };
        let rows = self.styled_lines_range(start.0..end.0 + 1);
        let mut text = String::new();
        for (offset, row) in rows.iter().enumerate() {
            let line_index = start.0 + offset;
            let mut from = if line_index == start.0 { start.1 } else { 0 }.min(row.len());
            // Starting on the right half of a wide character selects all of
            // it, as other terminals do; the continuation alone has no text,
            // so the character was dropped.
            if from > 0 && row.get(from).is_some_and(Cell::is_wide_continuation) {
                from -= 1;
            }
            let to = if line_index == end.0 {
                (end.1 + 1).min(row.len())
            } else {
                row.len()
            }
            .max(from);
            let piece: String = row[from..to]
                .iter()
                .filter(|cell| !cell.is_wide_continuation())
                .flat_map(|cell| cell.glyph())
                .collect();
            // A soft-wrapped row is the middle of one line that was wider
            // than the screen: copying it must not insert a line break, or a
            // long command pasted back runs as two.
            if line_index < end.0 && soft_wrapped(row) {
                text.push_str(&piece);
            } else {
                text.push_str(piece.trim_end());
                if line_index < end.0 {
                    text.push('\n');
                }
            }
        }
        text
    }

    /// Change the grid size, preserving existing content where possible.
    ///
    /// Shrinking gives back the *unused* rows first. Taking them off the top
    /// unconditionally — which is what this used to do — scrolled live content
    /// into history to make room for blank rows the screen was not using, and
    /// the shell then redrew its prompt at the cursor on `SIGWINCH`. The
    /// prompt was therefore in two places at once: once in scrollback, once
    /// live. That is the duplicated line a user sees on every resize, and
    /// during a divider drag it repeats for every frame of the drag.
    ///
    /// So: drop blank rows from the bottom while there are any below the
    /// cursor, and only scroll content off the top once the screen really is
    /// too full to fit. A shrink and a re-grow then round-trip losslessly in
    /// the ordinary case — a prompt with an empty screen under it — which is
    /// what binding a tab into a small pane and dragging a divider both do.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let cols = cols.max(1);
        let rows = rows.max(1);
        if cols == self.cols && rows == self.rows {
            return;
        }
        if cols != self.cols {
            self.reflow(cols, rows);
            return;
        }
        for row in &mut self.grid {
            row.resize(cols, Cell::default());
        }
        while self.grid.len() > rows {
            let last = self.grid.len() - 1;
            // Unused space, not content: nothing is lost by giving it back,
            // and the cursor keeps the row it is on.
            if last > self.cursor_row && self.grid[last].iter().all(Cell::is_blank) {
                self.grid.pop();
            } else {
                let removed = self.grid.remove(0);
                let _ = self.push_scrollback(removed);
                self.cursor_row = self.cursor_row.saturating_sub(1);
            }
        }
        while self.grid.len() < rows {
            self.grid.push(vec![Cell::default(); cols]);
        }
        let previous_cols = self.cols;
        self.cols = cols;
        self.rows = rows;
        self.cursor_row = self.cursor_row.min(rows - 1);
        self.cursor_col = self.cursor_col.min(cols - 1);
        self.scroll_margins = None;
        // Newly revealed columns get the default stops.
        for col in previous_cols..cols {
            if col % TAB_WIDTH == 0 {
                self.tab_stops.insert(col);
            }
        }
    }

    /// Change the width (and possibly height) by re-wrapping lines rather than
    /// truncating them.
    ///
    /// Rows joined by a soft wrap are one logical line; each logical line is
    /// cut again at the new width, never splitting a wide character. The
    /// cursor stays on the character it was on. On the primary screen the
    /// scrollback is reflowed with the grid, since a line can be half in each.
    /// While an application holds the alternate screen, its grid is only
    /// resized — it will redraw on `SIGWINCH` — and the stashed primary screen
    /// is the one reflowed, so returning from vim shows the shell's output at
    /// the new width.
    ///
    /// Every line number changes, so the eviction counter is advanced past all
    /// of them: stored selections and search hits are dropped instead of being
    /// moved onto different text.
    fn reflow(&mut self, cols: usize, rows: usize) {
        let old_cols = self.cols;
        let invalidated = (self.scrollback.len() + self.grid.len()) as u64;
        let scrollback = std::mem::take(&mut self.scrollback);

        if let Some(mut saved) = self.saved_primary.take() {
            let reflowed = reflow_lines(
                scrollback,
                saved.grid,
                (saved.cursor_row, saved.cursor_col),
                old_cols,
                cols,
                rows,
                self.max_scrollback,
            );
            self.scrollback = reflowed.scrollback;
            saved.grid = reflowed.grid;
            (saved.cursor_row, saved.cursor_col) = reflowed.cursor;
            self.saved_primary = Some(saved);
            for row in &mut self.grid {
                row.resize(cols, Cell::default());
                if let Some(last) = row.last_mut() {
                    last.wrapped = false;
                }
            }
            self.grid.resize(rows, vec![Cell::default(); cols]);
            self.cursor_row = self.cursor_row.min(rows - 1);
            self.cursor_col = self.cursor_col.min(cols - 1);
        } else {
            let grid = std::mem::take(&mut self.grid);
            let reflowed = reflow_lines(
                scrollback,
                grid,
                (self.cursor_row, self.cursor_col),
                old_cols,
                cols,
                rows,
                self.max_scrollback,
            );
            self.scrollback = reflowed.scrollback;
            self.grid = reflowed.grid;
            (self.cursor_row, self.cursor_col) = reflowed.cursor;
        }

        self.cols = cols;
        self.rows = rows;
        self.scroll_margins = None;
        self.scrollback_evicted += invalidated;
        for col in old_cols..cols {
            if col % TAB_WIDTH == 0 {
                self.tab_stops.insert(col);
            }
        }
        self.tab_stops.retain(|&col| col < cols);
    }

    /// Drop all scrollback, keeping the live screen. The evicted counter
    /// advances by the dropped line count so stored selection endpoints
    /// remap (or clear) exactly as they do when the cap evicts lines.
    pub fn clear_scrollback(&mut self) -> usize {
        let dropped = self.scrollback.len();
        self.scrollback_evicted += dropped as u64;
        self.scrollback.clear();
        dropped
    }

    /// How many scrollback lines are currently retained (the cap).
    pub fn max_scrollback(&self) -> usize {
        self.max_scrollback
    }

    /// Change the scrollback cap. The value is clamped to the supported
    /// range; lowering it below the retained line count evicts the oldest
    /// lines immediately, advancing the eviction counter so selections
    /// remap exactly as they do when the cap trims lines during output.
    pub fn set_max_scrollback(&mut self, limit: usize) {
        self.max_scrollback = clamp_scrollback(limit);
        while self.scrollback.len() > self.max_scrollback {
            self.scrollback.pop_front();
            self.scrollback_evicted += 1;
        }
    }

    /// Monotonic count of terminal-bell (BEL) rings seen so far. Diffing
    /// two readings tells the host whether the application rang the bell.
    pub fn bell_count(&self) -> u64 {
        self.bell_count
    }

    /// Enable or disable capturing finalized lines for on-disk history.
    /// Turning it off discards any lines not yet drained.
    pub fn set_record_history(&mut self, on: bool) {
        self.record_history = on;
        if !on {
            self.pending_history.clear();
        }
    }

    /// The primary screen's rows as plain text, top to bottom: what a shell
    /// session shows, even while a full-screen application holds the
    /// alternate screen over it. Session logs write these when the session
    /// ends, because they never scrolled into scrollback.
    pub fn primary_screen_text(&self) -> Vec<String> {
        let grid = match &self.saved_primary {
            Some(saved) => &saved.grid,
            None => &self.grid,
        };
        grid.iter().map(|row| row_to_string(row)).collect()
    }

    /// Drain finalized plain-text lines captured since the last call,
    /// oldest first. Empty unless history recording is enabled.
    pub fn take_pending_history(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_history)
    }

    /// Keep `row`'s content in scrollback and hand back a full-width row
    /// (`row` itself, its content now copied) so the caller can reuse its
    /// allocation rather than make a new one per line.
    fn push_scrollback(&mut self, row: Vec<Cell>) -> Option<Vec<Cell>> {
        // Alternate-screen content (vim, htop) never enters scrollback.
        if self.saved_primary.is_some() {
            return Some(row);
        }
        // A line scrolling into scrollback is finalized: capture its text
        // for on-disk history before the in-memory cap can evict it.
        if self.record_history {
            self.pending_history.push(row_to_string(&row));
        }
        let evicted = if self.scrollback.len() >= self.max_scrollback {
            self.scrollback_evicted += 1;
            self.scrollback.pop_front()
        } else {
            None
        };
        // Kept without its trailing blank cells. Every reader trims them
        // anyway and reflow takes history rows of any width, while a
        // 40-character line in a 200-column pane would otherwise hold 200
        // cells for as long as it stays in history. A blank with a colour or
        // a soft-wrap mark is not blank (`Cell::is_blank`), so nothing
        // visible or structural is dropped.
        //
        // Copied into an allocation of its own size rather than shrunk in
        // place: shrinking leaves a hole the next full-width row cannot use,
        // so memory stayed as high as before (measured in
        // examples/perf_budgets.rs). The full-width original goes back to the
        // caller, which reuses it as the next grid row.
        let kept = row
            .iter()
            .rposition(|cell| !cell.is_blank())
            .map_or(0, |last| last + 1);
        self.scrollback.push_back(row[..kept].to_vec());
        drop(evicted);
        Some(row)
    }

    /// Top and bottom rows (inclusive) of the active scroll region.
    fn scroll_region(&self) -> (usize, usize) {
        match self.scroll_margins {
            Some((top, bottom)) => (top.min(self.rows - 1), bottom.min(self.rows - 1)),
            None => (0, self.rows - 1),
        }
    }

    /// Scroll the region up by `count` lines (content moves toward the top).
    /// Rows leaving a full-screen region are kept in scrollback.
    fn scroll_up(&mut self, count: usize) {
        let (top, bottom) = self.scroll_region();
        let blank = self.blank_cell();
        for _ in 0..count.min(bottom - top + 1) {
            let scrolled = self.grid.remove(top);
            let spare = if self.scroll_margins.is_none() {
                self.push_scrollback(scrolled)
            } else {
                Some(scrolled)
            };
            // Output that scrolls does this once per line, so the row that
            // just left is blanked and reused instead of allocating another.
            let row = match spare {
                Some(mut row) => {
                    row.clear();
                    row.resize(self.cols, blank);
                    row
                }
                None => vec![blank; self.cols],
            };
            self.grid.insert(bottom, row);
        }
    }

    /// Scroll the region down by `count` lines (content moves toward the
    /// bottom); rows pushed past the bottom margin are discarded.
    fn scroll_down(&mut self, count: usize) {
        let (top, bottom) = self.scroll_region();
        let blank = self.blank_cell();
        for _ in 0..count.min(bottom - top + 1) {
            self.grid.remove(bottom);
            self.grid.insert(top, vec![blank; self.cols]);
        }
    }

    fn newline(&mut self) {
        let (_, bottom) = self.scroll_region();
        if self.cursor_row == bottom {
            self.scroll_up(1);
        } else if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
        }
    }

    /// DECSTR soft reset: modes, margins, charsets, pen, and the cursor
    /// save slot return to defaults; screen content is kept.
    fn soft_reset(&mut self) {
        self.pen = CellStyle::default();
        self.scroll_margins = None;
        self.cursor_visible = true;
        self.autowrap = true;
        self.application_cursor_keys = false;
        self.insert_mode = false;
        self.origin_mode = false;
        self.saved_cursor = None;
        self.cursor_style = CursorStyle::Block;
        self.g0_graphics = false;
        self.g1_graphics = false;
        self.shift_out = false;
        self.mouse_mode = MouseMode::Off;
        self.sgr_mouse = false;
        self.bracketed_paste = false;
    }

    /// RIS full reset: soft reset plus a cleared screen, home cursor,
    /// default tab stops, and leaving the alternate screen. Scrollback is
    /// preserved.
    fn full_reset(&mut self) {
        self.saved_primary = None;
        self.soft_reset();
        for row in &mut self.grid {
            row.fill(Cell::default());
        }
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.last_printed = None;
        self.tab_stops = (0..self.cols).filter(|col| col % TAB_WIDTH == 0).collect();
    }

    fn save_cursor(&mut self) {
        self.saved_cursor = Some((self.cursor_row, self.cursor_col, self.pen));
    }

    /// Restore the saved cursor position; DECRC (`ESC 8`) also restores
    /// the pen, `CSI u` only the position.
    fn restore_cursor(&mut self, restore_pen: bool) {
        let Some((row, col, pen)) = self.saved_cursor else {
            self.cursor_row = 0;
            self.cursor_col = 0;
            return;
        };
        self.cursor_row = row.min(self.rows - 1);
        self.cursor_col = col.min(self.cols - 1);
        if restore_pen {
            self.pen = pen;
        }
    }

    /// Reverse index (`ESC M`): move up, scrolling the region down at the
    /// top margin.
    fn reverse_index(&mut self) {
        let (top, _) = self.scroll_region();
        if self.cursor_row == top {
            self.scroll_down(1);
        } else {
            self.cursor_row = self.cursor_row.saturating_sub(1);
        }
    }

    /// Apply `CSI ? Pm h/l` (DECSET/DECRST). The parameter is a list;
    /// stacks like `?1002;1006h` set several modes in one sequence.
    fn set_private_modes(&mut self, params: &vte::Params, enable: bool) {
        for group in params.iter() {
            let mode = group.first().copied().unwrap_or(0);
            match mode {
                1 => self.application_cursor_keys = enable,
                6 => {
                    self.origin_mode = enable;
                    // Entering or leaving origin mode homes the cursor.
                    let (top, _) = self.scroll_region();
                    self.cursor_row = if enable { top } else { 0 };
                    self.cursor_col = 0;
                }
                7 => self.autowrap = enable,
                25 => self.cursor_visible = enable,
                2004 => self.bracketed_paste = enable,
                1000 | 1002 | 1003 => {
                    self.mouse_mode = if enable {
                        match mode {
                            1000 => MouseMode::Clicks,
                            1002 => MouseMode::Drag,
                            _ => MouseMode::Any,
                        }
                    } else {
                        MouseMode::Off
                    };
                }
                1006 => self.sgr_mouse = enable,
                47 | 1047 | 1049 => {
                    if enable {
                        self.enter_alternate_screen();
                    } else {
                        self.leave_alternate_screen();
                    }
                }
                _ => {}
            }
        }
    }

    /// Switch to the alternate screen (`CSI ?1049h` family): stash the
    /// primary grid and cursor and start from a cleared screen.
    fn enter_alternate_screen(&mut self) {
        if self.saved_primary.is_some() {
            return;
        }
        let grid = std::mem::replace(
            &mut self.grid,
            vec![vec![Cell::default(); self.cols]; self.rows],
        );
        self.saved_primary = Some(SavedScreen {
            grid,
            cursor_row: self.cursor_row,
            cursor_col: self.cursor_col,
            pen: self.pen,
        });
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.scroll_margins = None;
    }

    /// Return to the primary screen (`CSI ?1049l` family), restoring the
    /// stashed grid, cursor, and pen, adjusted to the current size.
    fn leave_alternate_screen(&mut self) {
        let Some(mut saved) = self.saved_primary.take() else {
            return;
        };
        for row in &mut saved.grid {
            row.resize(self.cols, Cell::default());
        }
        saved
            .grid
            .resize(self.rows, vec![Cell::default(); self.cols]);
        self.grid = saved.grid;
        self.cursor_row = saved.cursor_row.min(self.rows - 1);
        self.cursor_col = saved.cursor_col.min(self.cols - 1);
        self.pen = saved.pen;
        self.scroll_margins = None;
    }

    fn put_char(&mut self, character: char) {
        let graphics = if self.shift_out {
            self.g1_graphics
        } else {
            self.g0_graphics
        };
        let character = if graphics {
            dec_special_graphics(character)
        } else {
            character
        };
        self.last_printed = Some(character);
        // Printable ASCII is nearly all output and always one column; the
        // width table is only consulted for everything else.
        let width = if (' '..='~').contains(&character) {
            1
        } else {
            character.width().unwrap_or(0)
        };
        if width == 0 {
            // Zero-width marks (combining diacritics, variation selectors,
            // ZWJ) merge onto the base glyph already on the grid instead of
            // advancing the cursor, so the column layout never shifts.
            self.combine_with_previous(character);
            return;
        }
        if self.cursor_col >= self.cols || (width == 2 && self.cursor_col + 1 >= self.cols) {
            if self.autowrap {
                if let Some(last) = self.grid[self.cursor_row].last_mut() {
                    last.wrapped = true;
                }
                self.cursor_col = 0;
                self.newline();
            } else {
                // With autowrap off, keep overwriting the last column(s).
                self.cursor_col = self.cols.saturating_sub(width);
            }
        }
        if self.insert_mode {
            let row = &mut self.grid[self.cursor_row];
            for _ in 0..width.min(self.cols - self.cursor_col) {
                row.pop();
                row.insert(self.cursor_col, Cell::default());
            }
        }
        self.clear_wide_cell(self.cursor_row, self.cursor_col);
        if width == 2 {
            self.clear_wide_cell(self.cursor_row, self.cursor_col + 1);
        }
        self.grid[self.cursor_row][self.cursor_col] = Cell::styled(character, self.pen);
        if width == 2 {
            self.grid[self.cursor_row][self.cursor_col + 1] =
                Cell::styled(WIDE_CONTINUATION, self.pen);
        }
        self.cursor_col += width;
    }

    /// Merge a zero-width mark onto the most recently printed base cell,
    /// stepping back over a wide character's continuation to reach its
    /// lead cell. A mark with no base to its left (column 0, or a lone
    /// continuation cell) is dropped, matching common terminals rather
    /// than shifting the grid or spawning a spacing glyph.
    fn combine_with_previous(&mut self, mark: char) {
        if self.cursor_col == 0 {
            return;
        }
        // In the deferred-wrap state `cursor_col == cols`; the base still
        // occupies the last column, so `cursor_col - 1` is in range.
        let mut col = self.cursor_col - 1;
        if self.grid[self.cursor_row][col].is_wide_continuation() {
            if col == 0 {
                return;
            }
            col -= 1;
        }
        let cell = &mut self.grid[self.cursor_row][col];
        if cell.is_wide_continuation() {
            return;
        }
        cell.push_combining(mark);
    }

    /// Blank the partner cell when overwriting half of a wide character,
    /// so no orphaned lead or continuation cell survives.
    fn clear_wide_cell(&mut self, row: usize, col: usize) {
        let Some(cell) = self.grid[row].get(col).copied() else {
            return;
        };
        // An ASCII cell is never half of a wide character. (The continuation
        // marker is NUL, which is why it is checked first.)
        if cell.character.is_ascii() && !cell.is_wide_continuation() {
            return;
        }
        if cell.is_wide_continuation() && col > 0 {
            self.grid[row][col - 1] = self.blank_cell();
        } else if cell.character.width().unwrap_or(1) == 2 && col + 1 < self.cols {
            self.grid[row][col + 1] = self.blank_cell();
        }
    }

    /// Erased cells take the current background (back-color-erase), as
    /// xterm's EL/ED do.
    fn blank_cell(&self) -> Cell {
        Cell::styled(
            ' ',
            CellStyle {
                bg: self.pen.bg,
                ..CellStyle::default()
            },
        )
    }

    fn erase_in_line(&mut self, mode: u16) {
        let blank = self.blank_cell();
        // In the deferred-wrap state (cursor_col == cols) the active
        // position is still the last column.
        let col = self.cursor_col.min(self.cols - 1);
        let row = &mut self.grid[self.cursor_row];
        match mode {
            0 => row[col..].fill(blank),
            1 => row[..=col].fill(blank),
            2 => row.fill(blank),
            _ => {}
        }
    }

    fn erase_in_display(&mut self, mode: u16) {
        let blank = self.blank_cell();
        match mode {
            0 => {
                self.erase_in_line(0);
                for row in &mut self.grid[self.cursor_row + 1..] {
                    row.fill(blank);
                }
            }
            1 => {
                for row in &mut self.grid[..self.cursor_row] {
                    row.fill(blank);
                }
                self.erase_in_line(1);
            }
            2 | 3 => {
                for row in &mut self.grid {
                    row.fill(blank);
                }
            }
            _ => {}
        }
    }

    /// Apply one SGR parameter list (the payload of `ESC[...m`).
    ///
    /// Handles both the semicolon form (`38;5;N`, `38;2;R;G;B`), where the
    /// color spec spans several params, and the ITU-T colon form
    /// (`38:5:N`, `38:2::R:G:B`, `4:3`), where it arrives as subparameters
    /// of a single param group.
    fn apply_sgr(&mut self, params: &vte::Params) {
        let groups: Vec<&[u16]> = params.iter().collect();
        if groups.is_empty() {
            self.pen = CellStyle::default();
            return;
        }

        let mut index = 0;
        while index < groups.len() {
            let group = groups[index];
            let value = group.first().copied().unwrap_or(0);
            match value {
                0 => self.pen = CellStyle::default(),
                1 => self.pen.bold = true,
                3 => self.pen.italic = true,
                5 | 6 => self.pen.blink = true,
                // `4:x` selects an underline style; `4:0` turns it off.
                4 => self.pen.underline = group.get(1).is_none_or(|style| *style != 0),
                7 => self.pen.inverse = true,
                22 => self.pen.bold = false,
                23 => self.pen.italic = false,
                24 => self.pen.underline = false,
                25 => self.pen.blink = false,
                27 => self.pen.inverse = false,
                30..=37 => self.pen.fg = Some(TermColor::Indexed((value - 30) as u8)),
                39 => self.pen.fg = None,
                40..=47 => self.pen.bg = Some(TermColor::Indexed((value - 40) as u8)),
                49 => self.pen.bg = None,
                90..=97 => self.pen.fg = Some(TermColor::Indexed((value - 90 + 8) as u8)),
                100..=107 => self.pen.bg = Some(TermColor::Indexed((value - 100 + 8) as u8)),
                38 | 48 => {
                    let (color, consumed_groups) = if group.len() > 1 {
                        (parse_colon_color(&group[1..]), 0)
                    } else {
                        let tail: Vec<u16> = groups[index + 1..]
                            .iter()
                            .map(|next| next.first().copied().unwrap_or(0))
                            .collect();
                        parse_extended_color(&tail)
                    };
                    if let Some(color) = color {
                        if value == 38 {
                            self.pen.fg = Some(color);
                        } else {
                            self.pen.bg = Some(color);
                        }
                    }
                    index += consumed_groups;
                }
                _ => {}
            }
            index += 1;
        }
    }
}

/// Parse the tail of a semicolon-form 38/48 extended color: `5;N` or
/// `2;R;G;B`. Returns the color and how many values were consumed.
fn parse_extended_color(values: &[u16]) -> (Option<TermColor>, usize) {
    match values.first() {
        Some(5) if values.len() >= 2 => (Some(TermColor::Indexed(values[1] as u8)), 2),
        Some(2) if values.len() >= 4 => (
            Some(TermColor::Rgb(
                values[1] as u8,
                values[2] as u8,
                values[3] as u8,
            )),
            4,
        ),
        _ => (None, 0),
    }
}

/// Parse the subparameters of a colon-form 38/48 extended color: `5:N`,
/// `2:R:G:B`, or `2::R:G:B` (with the optional colorspace slot).
fn parse_colon_color(values: &[u16]) -> Option<TermColor> {
    match values.first() {
        Some(5) if values.len() >= 2 => Some(TermColor::Indexed(values[1] as u8)),
        Some(2) if values.len() == 4 => Some(TermColor::Rgb(
            values[1] as u8,
            values[2] as u8,
            values[3] as u8,
        )),
        Some(2) if values.len() >= 5 => Some(TermColor::Rgb(
            values[2] as u8,
            values[3] as u8,
            values[4] as u8,
        )),
        _ => None,
    }
}

/// Map a character through the DEC special graphics charset (the VT100
/// line-drawing set selected with `ESC ( 0`).
fn dec_special_graphics(character: char) -> char {
    match character {
        '`' => '◆',
        'a' => '▒',
        'f' => '°',
        'g' => '±',
        'j' => '┘',
        'k' => '┐',
        'l' => '┌',
        'm' => '└',
        'n' => '┼',
        'o' => '⎺',
        'p' => '⎻',
        'q' => '─',
        'r' => '⎼',
        's' => '⎽',
        't' => '├',
        'u' => '┤',
        'v' => '┴',
        'w' => '┬',
        'x' => '│',
        'y' => '≤',
        'z' => '≥',
        '{' => 'π',
        '|' => '≠',
        '}' => '£',
        '~' => '·',
        '_' => ' ',
        other => other,
    }
}

/// A working directory a shell reported through OSC 7.
///
/// The host is kept, not discarded. It is the only thing in the payload that says
/// *whose* filesystem the path belongs to, and that is the difference between a
/// local shell's directory and one on the far end of an ssh connection - applying
/// either to the other's file browser would silently point it somewhere the user
/// never went.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReportedCwd {
    /// The URI authority. Empty for `file:///path`, which means "this machine".
    pub host: String,
    /// The decoded absolute path.
    pub path: String,
}

/// Parse an OSC 7 payload: `file://HOST/PERCENT-ENCODED-PATH`.
///
/// Everything here is attacker-controlled - a shell on the far end emits it,
/// typically once per prompt - so the rules are deliberately narrow and the
/// return is `None` on anything unexpected rather than a best guess:
///
/// - the payload is bounded by [`MAX_OSC7_BYTES`] (see the note there);
/// - the scheme must be `file`, compared case-insensitively as RFC 3986 requires,
///   because a scheme we do not understand is not a path;
/// - percent escapes must be complete and well-formed hex;
/// - the decoded path must be valid UTF-8, start with `/`, and contain no control
///   characters, so it can never carry a newline into an sftp batch line or a
///   terminator into anything else.
///
/// Note that `..` is *not* resolved here. Callers hand the path to
/// [`crate::sftp::RemotePath::new`] or to a local `Path`, both of which normalize
/// it; doing it twice would only risk the two disagreeing.
/// The result of [`reflow_lines`].
struct Reflowed {
    scrollback: VecDeque<Vec<Cell>>,
    grid: Vec<Vec<Cell>>,
    /// Cursor (row, col) in the new grid. `col` may equal the width: the
    /// deferred-wrap state, as when the cursor was there before.
    cursor: (usize, usize),
}

/// Whether `row` continues onto the next row through a soft wrap.
fn soft_wrapped(row: &[Cell]) -> bool {
    row.last().is_some_and(|cell| cell.wrapped)
}

/// Re-wrap `scrollback` followed by `grid` at `cols` columns, keeping the
/// cursor on its character and fitting the result into `rows` live rows.
///
/// The grid keeps the rows it had: the first new row of the grid is the one
/// holding the old grid's first character, so a width change does not pull
/// history down into view or push the live screen up into it. Only when the
/// re-wrapped live content no longer fits are its oldest rows moved to
/// scrollback — the same "give back what is unused, scroll only what does
/// not fit" rule a height change follows.
fn reflow_lines(
    scrollback: VecDeque<Vec<Cell>>,
    mut grid: Vec<Vec<Cell>>,
    cursor: (usize, usize),
    old_cols: usize,
    cols: usize,
    rows: usize,
    max_scrollback: usize,
) -> Reflowed {
    // Rows below the cursor that hold nothing are padding, not content.
    while grid.len() > cursor.0 + 1
        && grid
            .last()
            .is_some_and(|row| row.iter().all(Cell::is_blank) && !soft_wrapped(row))
    {
        grid.pop();
    }
    let grid_start = scrollback.len();
    let cursor_row = grid_start + cursor.0;
    let mut old_rows: Vec<Vec<Cell>> = scrollback.into_iter().chain(grid).collect();

    let mut out: Vec<Vec<Cell>> = Vec::with_capacity(old_rows.len());
    let mut new_cursor = (0, 0);
    let mut new_grid_start = 0;
    let mut index = 0;
    while index < old_rows.len() {
        // Gather one logical line: rows joined by soft wraps.
        let first = index;
        while index + 1 < old_rows.len() && soft_wrapped(&old_rows[index]) {
            index += 1;
        }
        let last = index;
        index += 1;

        // Fast path, and the common case: a row that is a whole line on its
        // own and still fits. It moves across untouched — no cell is copied —
        // which is what keeps a divider drag over a long history interactive.
        // Only the cells past the new edge need looking at, and only when
        // narrowing. History rows may be shorter or longer than the screen;
        // the grid rows are made exactly `cols` wide when the grid is cut.
        if first == last && first != cursor_row {
            let row = &old_rows[first];
            let fits = row.len() <= cols || row[cols..].iter().all(Cell::is_blank);
            if fits {
                if first == grid_start {
                    new_grid_start = out.len();
                }
                let mut row = std::mem::take(&mut old_rows[first]);
                row.truncate(cols);
                out.push(row);
                continue;
            }
        }

        let mut cells: Vec<Cell> = Vec::new();
        // Offset of each old row's first cell within `cells`.
        let mut row_offsets = Vec::with_capacity(last - first + 1);
        let mut cursor_offset = None;
        for (row_index, row) in old_rows.iter().enumerate().take(last + 1).skip(first) {
            row_offsets.push((row_index, cells.len()));
            let mut kept = if row_index < last {
                // A soft-wrapped row is full by definition. A blank last cell
                // in front of a wide character on the next row is the gap the
                // wide character could not fit into, not content.
                let next_starts_wide = old_rows[row_index + 1]
                    .get(1)
                    .is_some_and(Cell::is_wide_continuation);
                let gap = next_starts_wide
                    && row.last().is_some_and(|cell| {
                        Cell {
                            wrapped: false,
                            ..*cell
                        }
                        .is_blank()
                    });
                row.len().min(old_cols) - usize::from(gap)
            } else {
                row.iter()
                    .rposition(|cell| !cell.is_blank())
                    .map_or(0, |position| position + 1)
            };
            if row_index == cursor_row {
                // The cursor's own column is content it depends on: a prompt's
                // trailing space, say.
                kept = kept.max(cursor.1.min(old_cols));
                cursor_offset = Some(cells.len() + cursor.1);
            }
            cells.extend(row.iter().take(kept).map(|cell| Cell {
                wrapped: false,
                ..*cell
            }));
            if row_index == cursor_row && cells.len() < cursor_offset.unwrap_or(0) {
                cells.resize(cursor_offset.unwrap_or(0), Cell::default());
            }
        }

        // Cut the logical line at the new width.
        let line_start = out.len();
        let mut breaks = Vec::new(); // index in `cells` where each new row starts
        let mut row: Vec<Cell> = Vec::with_capacity(cols);
        let mut position = 0;
        while position < cells.len() {
            let wide = cells
                .get(position + 1)
                .is_some_and(Cell::is_wide_continuation);
            let width = if wide { 2 } else { 1 };
            if row.len() + width > cols && !row.is_empty() {
                row.resize(cols, Cell::default());
                if let Some(end) = row.last_mut() {
                    end.wrapped = true;
                }
                out.push(std::mem::replace(&mut row, Vec::with_capacity(cols)));
            }
            if row.is_empty() {
                breaks.push(position);
            }
            row.extend_from_slice(&cells[position..(position + width).min(cells.len())]);
            position += width;
        }
        if row.is_empty() && breaks.is_empty() {
            breaks.push(0);
        }
        row.resize(cols.max(row.len()), Cell::default());
        row.truncate(cols);
        out.push(row);

        // Where a cell offset landed among the new rows.
        let locate = |offset: usize| -> (usize, usize) {
            let row = breaks
                .iter()
                .rposition(|&start| start <= offset)
                .unwrap_or(0);
            (line_start + row, offset - breaks[row])
        };
        if let Some(offset) = cursor_offset {
            let (row, col) = locate(offset);
            new_cursor = if col > cols {
                // Past the end of a full last row: the cursor belongs on a
                // row of its own below.
                out.push(vec![Cell::default(); cols]);
                (row + 1, col - cols)
            } else {
                (row, col)
            };
        }
        for (row_index, offset) in row_offsets {
            if row_index == grid_start {
                new_grid_start = locate(offset).0;
            }
        }
    }
    if grid_start >= old_rows.len() {
        new_grid_start = out.len();
    }

    // Fit the live rows: keep the cursor on screen, and scroll only what does
    // not fit into history.
    let mut start = new_grid_start.min(new_cursor.0);
    if out.len() - start > rows {
        start = (out.len() - rows).min(new_cursor.0);
    }
    start = start.max((new_cursor.0 + 1).saturating_sub(rows));
    let mut grid: Vec<Vec<Cell>> = out.drain(start..).take(rows).collect();
    for row in &mut grid {
        row.resize(cols, Cell::default());
    }
    grid.resize(rows, vec![Cell::default(); cols]);
    let mut scrollback: VecDeque<Vec<Cell>> = out.into();
    while scrollback.len() > max_scrollback {
        scrollback.pop_front();
    }
    Reflowed {
        scrollback,
        grid,
        cursor: (new_cursor.0 - start, new_cursor.1.min(cols)),
    }
}

pub fn parse_osc7_cwd(payload: &[u8]) -> Option<ReportedCwd> {
    if payload.is_empty() || payload.len() > MAX_OSC7_BYTES {
        return None;
    }
    let text = std::str::from_utf8(payload).ok()?;
    // Case-insensitive scheme, then the `//` that introduces an authority.
    let rest = text
        .split_once("://")
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("file"))
        .map(|(_, rest)| rest)?;
    // The authority runs to the first `/`, which also begins the path. A payload
    // with no `/` at all has no path, so there is nothing to report.
    let separator = rest.find('/')?;
    let (host, encoded_path) = (&rest[..separator], &rest[separator..]);
    let path = percent_decode_utf8(encoded_path)?;
    if !path.starts_with('/') || path.chars().any(char::is_control) {
        return None;
    }
    Some(ReportedCwd {
        host: host.to_string(),
        path,
    })
}

/// Percent-decode into a `String`, or `None` on a malformed escape or invalid
/// UTF-8. Strict: a lone `%`, a short escape, or a non-hex digit is a malformed
/// payload, not something to pass through.
fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                let hex = bytes.get(index + 1..index + 3)?;
                let digit = |byte: u8| (byte as char).to_digit(16);
                decoded.push((digit(hex[0])? * 16 + digit(hex[1])?) as u8);
                index += 3;
            }
            byte => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

/// Decode standard base64 (with optional padding), ignoring whitespace.
/// Returns `None` on any other invalid input.
fn base64_decode(input: &[u8]) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some((byte - b'A') as u32),
            b'a'..=b'z' => Some((byte - b'a') as u32 + 26),
            b'0'..=b'9' => Some((byte - b'0') as u32 + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let mut output = Vec::with_capacity(input.len() / 4 * 3);
    let mut accumulator = 0u32;
    let mut bits = 0u32;
    for &byte in input {
        if byte.is_ascii_whitespace() || byte == b'=' {
            continue;
        }
        accumulator = (accumulator << 6) | value(byte)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push((accumulator >> bits) as u8);
        }
    }
    Some(output)
}

/// A row's text for scrollback search, lowercased: each cell's full
/// grapheme, with wide characters' continuation cells left out. Joining
/// every cell's glyph put the continuation's NUL between the halves of a
/// wide character, so "中文" on screen was searched as "中\0文" and never
/// matched.
pub fn search_text(row: &[Cell]) -> String {
    row.iter()
        .filter(|cell| !cell.is_wide_continuation())
        .flat_map(|cell| cell.glyph())
        .flat_map(char::to_lowercase)
        .collect()
}

fn row_to_string(row: &[Cell]) -> String {
    let mut line: String = row
        .iter()
        .filter(|cell| !cell.is_wide_continuation())
        .flat_map(|cell| cell.glyph())
        .collect();
    let trimmed_len = line.trim_end().len();
    line.truncate(trimmed_len);
    line
}

fn csi_param(params: &vte::Params, index: usize, default: u16) -> u16 {
    params
        .iter()
        .nth(index)
        .and_then(|sub| sub.first().copied())
        .filter(|value| *value != 0)
        .unwrap_or(default)
}

impl vte::Perform for TermScreen {
    fn print(&mut self, character: char) {
        self.put_char(character);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            // BEL: count the ring so the host can flash a visual bell.
            0x07 => self.bell_count += 1,
            b'\n' | 0x0b | 0x0c => self.newline(),
            b'\r' => self.cursor_col = 0,
            0x08 => self.cursor_col = self.cursor_col.saturating_sub(1),
            // SO/SI switch between the G1 and G0 charsets.
            0x0e => self.shift_out = true,
            0x0f => self.shift_out = false,
            b'\t' => {
                self.cursor_col = self.next_tab_stop(self.cursor_col.min(self.cols - 1));
            }
            _ => {}
        }
    }

    fn csi_dispatch(
        &mut self,
        params: &vte::Params,
        intermediates: &[u8],
        _ignore: bool,
        action: char,
    ) {
        // Private-marker sequences (CSI ? / > / = ...) must not fall
        // through to the plain arms: xterm's `CSI ?1000s` (XTSAVE) would
        // otherwise clobber the DECSC slot and `CSI ?1000r` would run
        // DECSTBM, homing the cursor mid-screen.
        if !intermediates.is_empty() {
            if intermediates == b"?" && matches!(action, 'h' | 'l') {
                self.set_private_modes(params, action == 'h');
            } else if intermediates == b"!" && action == 'p' {
                self.soft_reset();
            } else if intermediates == b" " && action == 'q' {
                // DECSCUSR: 0-2 block, 3-4 underline, 5-6 bar.
                self.cursor_style = match csi_param(params, 0, 1) {
                    3 | 4 => CursorStyle::Underline,
                    5 | 6 => CursorStyle::Bar,
                    _ => CursorStyle::Block,
                };
            }
            return;
        }
        match action {
            'A' => {
                let count = csi_param(params, 0, 1) as usize;
                self.cursor_row = self.cursor_row.saturating_sub(count);
            }
            'B' => {
                let count = csi_param(params, 0, 1) as usize;
                self.cursor_row = (self.cursor_row + count).min(self.rows - 1);
            }
            'C' => {
                let count = csi_param(params, 0, 1) as usize;
                self.cursor_col = (self.cursor_col + count).min(self.cols - 1);
            }
            'D' => {
                let count = csi_param(params, 0, 1) as usize;
                self.cursor_col = self.cursor_col.saturating_sub(count);
            }
            'G' => {
                self.cursor_col = (csi_param(params, 0, 1) as usize - 1).min(self.cols - 1);
            }
            'H' | 'f' => {
                let row = csi_param(params, 0, 1) as usize - 1;
                self.cursor_row = if self.origin_mode {
                    let (top, bottom) = self.scroll_region();
                    (top + row).min(bottom)
                } else {
                    row.min(self.rows - 1)
                };
                self.cursor_col = (csi_param(params, 1, 1) as usize - 1).min(self.cols - 1);
            }
            'J' => {
                let mode = params
                    .iter()
                    .next()
                    .and_then(|sub| sub.first().copied())
                    .unwrap_or(0);
                self.erase_in_display(mode);
            }
            'K' => {
                let mode = params
                    .iter()
                    .next()
                    .and_then(|sub| sub.first().copied())
                    .unwrap_or(0);
                self.erase_in_line(mode);
            }
            'm' => self.apply_sgr(params),
            // VPA: move to row, keeping the column.
            'd' => {
                let row = csi_param(params, 0, 1) as usize - 1;
                self.cursor_row = if self.origin_mode {
                    let (top, bottom) = self.scroll_region();
                    (top + row).min(bottom)
                } else {
                    row.min(self.rows - 1)
                };
            }
            // ICH: insert blank cells at the cursor, pushing the rest right.
            '@' => {
                let count = (csi_param(params, 0, 1) as usize).min(self.cols);
                let col = self.cursor_col.min(self.cols - 1);
                let blank = self.blank_cell();
                let row = &mut self.grid[self.cursor_row];
                row.truncate(self.cols - count.min(self.cols - col));
                for _ in 0..count.min(self.cols - col) {
                    row.insert(col, blank);
                }
            }
            // DCH: delete cells at the cursor, pulling the rest left.
            'P' => {
                let count = (csi_param(params, 0, 1) as usize).min(self.cols);
                let col = self.cursor_col.min(self.cols - 1);
                let blank = self.blank_cell();
                let row = &mut self.grid[self.cursor_row];
                for _ in 0..count.min(self.cols - col) {
                    row.remove(col);
                    row.push(blank);
                }
            }
            // ECH: blank cells at the cursor without shifting.
            'X' => {
                let count = (csi_param(params, 0, 1) as usize).max(1);
                let col = self.cursor_col.min(self.cols - 1);
                let end = (col + count).min(self.cols);
                let blank = self.blank_cell();
                self.grid[self.cursor_row][col..end].fill(blank);
            }
            's' => self.save_cursor(),
            'u' => self.restore_cursor(false),
            // SM/RM: only IRM (insert/replace) is modeled.
            'h' | 'l' => {
                for group in params.iter() {
                    if group.first() == Some(&4) {
                        self.insert_mode = action == 'h';
                    }
                }
            }
            // REP: repeat the last printed character.
            'b' => {
                if let Some(character) = self.last_printed {
                    for _ in 0..(csi_param(params, 0, 1) as usize).min(self.cols * self.rows) {
                        self.put_char(character);
                    }
                }
            }
            // CBT: move back to the previous tab stop.
            'Z' => {
                let count = csi_param(params, 0, 1) as usize;
                for _ in 0..count {
                    self.cursor_col = self.previous_tab_stop(self.cursor_col.min(self.cols - 1));
                }
            }
            // TBC: clear the stop at the cursor (0) or all stops (3).
            'g' => match csi_param(params, 0, 0) {
                0 => {
                    self.tab_stops.remove(&self.cursor_col);
                }
                3 => self.tab_stops.clear(),
                _ => {}
            },
            // DSR: status report (5) and cursor position report (6).
            'n' if intermediates.is_empty() => match csi_param(params, 0, 0) {
                5 => self.pending_responses.extend_from_slice(b"\x1b[0n"),
                6 => {
                    let (row, col) = self.cursor();
                    self.pending_responses
                        .extend_from_slice(format!("\x1b[{};{}R", row + 1, col + 1).as_bytes());
                }
                _ => {}
            },
            // DA: identify as a VT220-class terminal.
            'c' if intermediates.is_empty() => {
                self.pending_responses.extend_from_slice(b"\x1b[?62;22c");
            }
            // DECSTBM: set top/bottom scroll margins (1-based, inclusive).
            'r' => {
                let top = csi_param(params, 0, 1) as usize;
                let bottom = csi_param(params, 1, self.rows as u16) as usize;
                let top = top.saturating_sub(1);
                let bottom = bottom.saturating_sub(1).min(self.rows - 1);
                self.scroll_margins = if top < bottom && (top, bottom) != (0, self.rows - 1) {
                    Some((top, bottom))
                } else {
                    None
                };
                self.cursor_row = 0;
                self.cursor_col = 0;
            }
            'S' => self.scroll_up(csi_param(params, 0, 1) as usize),
            'T' => self.scroll_down(csi_param(params, 0, 1) as usize),
            // IL/DL insert or delete lines at the cursor within the region.
            'L' | 'M' => {
                let (top, bottom) = self.scroll_region();
                if self.cursor_row >= top && self.cursor_row <= bottom {
                    let count = csi_param(params, 0, 1) as usize;
                    let saved_margins = self.scroll_margins;
                    self.scroll_margins = Some((self.cursor_row, bottom));
                    if action == 'L' {
                        self.scroll_down(count);
                    } else {
                        self.scroll_up(count);
                    }
                    self.scroll_margins = saved_margins;
                    self.cursor_col = 0;
                }
            }
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        match intermediates {
            [] => match byte {
                b'D' => self.newline(),
                b'E' => {
                    self.newline();
                    self.cursor_col = 0;
                }
                b'M' => self.reverse_index(),
                // HTS: set a tab stop at the cursor column.
                b'H' => {
                    self.tab_stops.insert(self.cursor_col.min(self.cols - 1));
                }
                b'7' => self.save_cursor(),
                b'8' => self.restore_cursor(true),
                b'c' => self.full_reset(),
                _ => {}
            },
            // Charset designation: `ESC ( 0` selects DEC special graphics
            // for G0 (`ESC ) 0` for G1); anything else selects text.
            b"(" => self.g0_graphics = byte == b'0',
            b")" => self.g1_graphics = byte == b'0',
            _ => {}
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        if params.len() >= 2 && matches!(params[0], b"0" | b"2") {
            self.title = Some(String::from_utf8_lossy(params[1]).into_owned());
        }
        // OSC 7: the shell reporting its working directory. Unconditionally
        // accepted - unlike OSC 52 there is no authorization gate, because
        // nothing here reaches outside the application: the worst a hostile
        // payload achieves is a directory listing the session's own user could
        // already have asked for. Anything malformed is dropped outright.
        if params.len() >= 2 && params[0] == b"7" {
            if let Some(reported) = parse_osc7_cwd(params[1]) {
                self.pending_cwd = Some(reported);
            }
        }
        // OSC 52: set clipboard. Payload is base64 in params[2]; "?" is a
        // read query, which we deliberately do not answer (the application
        // must not be able to read the user's clipboard).
        if self.osc52_write_allowed
            && params.len() >= 3
            && params[0] == b"52"
            && params[2] != b"?"
            && params[2].len() <= MAX_OSC52_ENCODED_BYTES
        {
            if let Some(decoded) = base64_decode(params[2]) {
                if decoded.len() <= MAX_OSC52_DECODED_BYTES {
                    if let Ok(text) = String::from_utf8(decoded) {
                        self.pending_clipboard = Some(text);
                    }
                }
            }
        }
    }
}

/// Owns the `vte` parser state alongside the screen it drives.
pub struct TerminalBuffer {
    parser: vte::Parser,
    screen: TermScreen,
    osc_guard: OscGuard,
    utf8: Utf8Repair,
    /// What the parser is handed next; kept to reuse its memory.
    ready: Vec<u8>,
}

/// The most input repaired before the parser gets it. The repaired bytes are
/// held in memory, so a large paste or a restored session goes in pieces.
const FEED_PIECE: usize = 4 * 1024;

/// U+FFFD, the replacement character, in UTF-8.
const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];

/// Repairs the stream's UTF-8 before the parser sees it.
///
/// The parser's decoder, on a byte that breaks a sequence, printed U+FFFD
/// and then dropped that byte. Found driving vim in a session without a
/// UTF-8 locale: it writes raw Latin-1 bytes, and the escape right after one
/// was eaten, so `ESC[34m` came out as the text "[34m"; a printable
/// character there vanished outright. Here, as Unicode recommends and other
/// terminals do, each broken sequence becomes one U+FFFD and the byte that
/// broke it is read again from the start, so whatever it begins (an escape,
/// a letter, a new sequence) arrives intact. A lone continuation byte or an
/// impossible lead (C0, C1, F5-FF) is one U+FFFD; overlong forms and
/// surrogates are caught at their second byte. Sequences split across reads
/// are carried over.
#[derive(Clone, Copy, Debug, Default)]
pub struct Utf8Repair {
    pending: [u8; 4],
    len: u8,
    need: u8,
}

impl Utf8Repair {
    /// Take `byte` and hand on what the parser should see, through `out`.
    pub fn push(&mut self, byte: u8, mut out: impl FnMut(u8)) {
        if self.need > 0 {
            let fits = if self.len == 1 {
                second_byte_fits(self.pending[0], byte)
            } else {
                (0x80..=0xBF).contains(&byte)
            };
            if fits {
                self.pending[self.len as usize] = byte;
                self.len += 1;
                if self.len == self.need {
                    self.pending[..self.len as usize]
                        .iter()
                        .for_each(|&b| out(b));
                    *self = Self::default();
                }
                return;
            }
            // The sequence is broken: one replacement for what came, then
            // this byte afresh.
            REPLACEMENT.iter().for_each(|&b| out(b));
            *self = Self::default();
        }
        let need = match byte {
            0x00..=0x7F => {
                out(byte);
                return;
            }
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => {
                REPLACEMENT.iter().for_each(|&b| out(b));
                return;
            }
        };
        self.pending[0] = byte;
        self.len = 1;
        self.need = need;
    }
}

/// Whether `byte` may follow `lead` as the second byte: the narrower ranges
/// for E0, ED, F0 and F4 rule out overlong forms, surrogates and code points
/// past U+10FFFF.
fn second_byte_fits(lead: u8, byte: u8) -> bool {
    let range = match lead {
        0xE0 => 0xA0..=0xBF,
        0xED => 0x80..=0x9F,
        0xF0 => 0x90..=0xBF,
        0xF4 => 0x80..=0x8F,
        _ => 0x80..=0xBF,
    };
    range.contains(&byte)
}

/// The most bytes of one OSC string (a title, a working directory, a
/// clipboard write) passed to the parser. Far above any real one: OSC 7
/// paths top out at `PATH_MAX` (4096), and OSC 52 writes are capped lower
/// still. The parser keeps an OSC payload in a `Vec` that grows with every
/// byte until the string ends, so a stream that opens one and never closes
/// it would otherwise grow memory without limit.
pub const MAX_OSC_BYTES: usize = 8 * 1024;

/// Tracks whether the stream is inside an OSC string, to drop its bytes past
/// [`MAX_OSC_BYTES`]. Terminators always pass, so the string still ends
/// where the sender ended it, cut short. Mirrors the parser's own rules: an
/// OSC starts at `ESC ]` and ends at BEL, CAN, SUB or ESC (the start of ST).
#[derive(Clone, Copy, Debug, Default)]
pub struct OscGuard {
    state: OscState,
    length: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum OscState {
    #[default]
    Ground,
    Escape,
    Osc,
}

impl OscGuard {
    /// Whether `byte` should reach the parser.
    pub fn admit(&mut self, byte: u8) -> bool {
        match self.state {
            OscState::Ground => {
                if byte == 0x1b {
                    self.state = OscState::Escape;
                }
                true
            }
            OscState::Escape => {
                self.state = match byte {
                    b']' => {
                        self.length = 0;
                        OscState::Osc
                    }
                    0x1b => OscState::Escape,
                    _ => OscState::Ground,
                };
                true
            }
            OscState::Osc => match byte {
                0x07 | 0x18 | 0x1a => {
                    self.state = OscState::Ground;
                    true
                }
                0x1b => {
                    self.state = OscState::Escape;
                    true
                }
                _ => {
                    self.length += 1;
                    self.length <= MAX_OSC_BYTES
                }
            },
        }
    }
}

impl TerminalBuffer {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            parser: vte::Parser::new(),
            screen: TermScreen::new(cols, rows),
            osc_guard: OscGuard::default(),
            utf8: Utf8Repair::default(),
            ready: Vec::new(),
        }
    }

    /// The parser gets whole pieces, never single bytes: `vte` 0.15 drops the
    /// character after one that is split between two `advance` calls
    /// (alacritty/vte#159). [`Utf8Repair`] holds an unfinished character back
    /// until the rest arrives, so a piece never ends inside one.
    pub fn feed(&mut self, bytes: &[u8]) {
        let Self {
            parser,
            screen,
            osc_guard,
            utf8,
            ready,
        } = self;
        for piece in bytes.chunks(FEED_PIECE) {
            ready.clear();
            for &byte in piece {
                utf8.push(byte, |byte| {
                    if osc_guard.admit(byte) {
                        ready.push(byte);
                    }
                });
            }
            parser.advance(screen, ready);
        }
    }

    pub fn screen(&self) -> &TermScreen {
        &self.screen
    }

    pub fn screen_mut(&mut self) -> &mut TermScreen {
        &mut self.screen
    }
}
