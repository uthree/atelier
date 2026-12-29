//! URL and OSC 8 hyperlink detection over an `alacritty_terminal` grid.

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;

use super::pty::TerminalEventProxy;

/// Maximum number of wrapped rows scanned in each direction when reconstructing a logical line.
const MAX_WRAP_SCAN_ROWS: i32 = 32;

/// One contiguous horizontal span of a detected link in 0-based visible viewport coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinkSpan {
    /// 0-based visible screen row (`0..screen_lines`).
    pub row: usize,
    /// 0-based inclusive starting column.
    pub start_col: usize,
    /// 0-based exclusive ending column.
    pub end_col: usize,
}

/// A link detected under a viewport cell, together with the visible cell spans to underline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HoveredLink {
    /// Target URL or URI to open.
    pub url: String,
    /// Visible cell spans belonging to this link.
    pub spans: Vec<LinkSpan>,
}

impl HoveredLink {
    /// Returns whether the visible cell `(row, col)` falls inside this link.
    pub(crate) fn contains_cell(&self, row: usize, col: usize) -> bool {
        self.spans
            .iter()
            .any(|span| span.row == row && col >= span.start_col && col < span.end_col)
    }
}

/// Detects an OSC 8 hyperlink or plain-text URL at 0-based visible viewport coordinates `(col, row)`.
pub(crate) fn link_at(
    term: &Term<TerminalEventProxy>,
    col: usize,
    row: usize,
) -> Option<HoveredLink> {
    let cols = term.columns();
    let screen_lines = term.screen_lines();
    if cols == 0 || screen_lines == 0 || col >= cols || row >= screen_lines {
        return None;
    }

    let grid = term.grid();
    let display_offset = grid.display_offset() as i32;
    let line = Line(row as i32 - display_offset);
    if line < grid.topmost_line() || line > grid.bottommost_line() {
        return None;
    }

    // If the pointer is on the trailing spacer of a wide character, snap to its leading cell.
    let col = if grid[line][Column(col)]
        .flags
        .contains(Flags::WIDE_CHAR_SPACER)
        && col > 0
    {
        col - 1
    } else {
        col
    };

    if let Some(link) = osc8_link_at(term, line, col, display_offset) {
        return Some(link);
    }

    plain_url_at(term, line, col, display_offset)
}

fn osc8_link_at(
    term: &Term<TerminalEventProxy>,
    start_line: Line,
    start_col: usize,
    display_offset: i32,
) -> Option<HoveredLink> {
    let grid = term.grid();
    let cols = term.columns();
    let screen_lines = term.screen_lines();
    let topmost = grid.topmost_line();
    let bottommost = grid.bottommost_line();

    let target = grid[start_line][Column(start_col)].hyperlink()?;
    let uri = target.uri().trim();
    if !is_allowed_osc8_uri(uri) {
        return None;
    }
    let target_id = target.id();

    let same_link = |line: Line, col: usize| -> bool {
        grid[line][Column(col)]
            .hyperlink()
            .is_some_and(|h| h.uri() == target.uri() && h.id() == target_id)
    };

    // Walk backward across wrapped lines while cells share the same hyperlink.
    let (mut cur_line, mut cur_col) = (start_line, start_col);
    let mut steps = 0usize;
    let max_steps = cols.saturating_mul(MAX_WRAP_SCAN_ROWS as usize * 2);
    while steps < max_steps {
        let prev = if cur_col > 0 {
            Some((cur_line, cur_col - 1))
        } else if cur_line > topmost
            && grid[Line(cur_line.0 - 1)][Column(cols - 1)]
                .flags
                .contains(Flags::WRAPLINE)
        {
            Some((Line(cur_line.0 - 1), cols - 1))
        } else {
            None
        };
        let Some((pl, pc)) = prev else {
            break;
        };
        if !same_link(pl, pc) {
            break;
        }
        cur_line = pl;
        cur_col = pc;
        steps += 1;
    }

    // Walk forward from the link start and collect visible cell spans.
    let mut spans: Vec<LinkSpan> = Vec::new();
    let mut fwd_steps = 0usize;
    loop {
        if !same_link(cur_line, cur_col) {
            break;
        }
        let cell = &grid[cur_line][Column(cur_col)];
        let width = if cell.flags.contains(Flags::WIDE_CHAR) {
            2
        } else {
            1
        };
        if let Some(screen_row) = grid_line_to_screen_row(cur_line, display_offset, screen_lines) {
            push_span(&mut spans, screen_row, cur_col, (cur_col + width).min(cols));
        }

        fwd_steps += 1;
        if fwd_steps >= max_steps {
            break;
        }
        if cur_col + 1 < cols {
            cur_col += 1;
        } else if cur_line < bottommost
            && grid[cur_line][Column(cols - 1)]
                .flags
                .contains(Flags::WRAPLINE)
        {
            cur_line += 1;
            cur_col = 0;
        } else {
            break;
        }
    }

    if spans.is_empty() {
        return None;
    }
    Some(HoveredLink {
        url: uri.to_owned(),
        spans,
    })
}

fn plain_url_at(
    term: &Term<TerminalEventProxy>,
    target_line: Line,
    target_col: usize,
    display_offset: i32,
) -> Option<HoveredLink> {
    let grid = term.grid();
    let cols = term.columns();
    let screen_lines = term.screen_lines();
    let topmost = grid.topmost_line();
    let bottommost = grid.bottommost_line();

    // Expand to the full soft-wrapped logical line.
    let mut first_line = target_line;
    let mut scanned = 0;
    while first_line > topmost
        && scanned < MAX_WRAP_SCAN_ROWS
        && grid[Line(first_line.0 - 1)][Column(cols - 1)]
            .flags
            .contains(Flags::WRAPLINE)
    {
        first_line = Line(first_line.0 - 1);
        scanned += 1;
    }

    let mut last_line = target_line;
    scanned = 0;
    while last_line < bottommost
        && scanned < MAX_WRAP_SCAN_ROWS
        && grid[last_line][Column(cols - 1)]
            .flags
            .contains(Flags::WRAPLINE)
    {
        last_line += 1;
        scanned += 1;
    }

    // Build the logical line string and a parallel map from char index to grid cell.
    let mut text = String::new();
    let mut char_cells: Vec<(Line, usize, usize)> = Vec::new();
    let mut target_char_idx: Option<usize> = None;

    let mut line = first_line;
    while line <= last_line {
        let row = &grid[line];
        for col in 0..cols {
            let cell = &row[Column(col)];
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let width = if cell.flags.contains(Flags::WIDE_CHAR) {
                2
            } else {
                1
            };
            let idx = char_cells.len();
            if line == target_line && target_col >= col && target_col < col + width {
                target_char_idx = Some(idx);
            }
            text.push(cell.c);
            char_cells.push((line, col, width));
        }
        line += 1;
    }

    let target_char_idx = target_char_idx?;
    let (url, char_start, char_end) = find_url_containing_char(&text, target_char_idx)?;

    let mut spans: Vec<LinkSpan> = Vec::new();
    for &(cell_line, col, width) in &char_cells[char_start..char_end] {
        if let Some(screen_row) = grid_line_to_screen_row(cell_line, display_offset, screen_lines) {
            push_span(&mut spans, screen_row, col, (col + width).min(cols));
        }
    }
    if spans.is_empty() {
        return None;
    }
    Some(HoveredLink { url, spans })
}

fn grid_line_to_screen_row(line: Line, display_offset: i32, screen_lines: usize) -> Option<usize> {
    let row = line.0 + display_offset;
    if row >= 0 && (row as usize) < screen_lines {
        Some(row as usize)
    } else {
        None
    }
}

fn push_span(spans: &mut Vec<LinkSpan>, row: usize, start_col: usize, end_col: usize) {
    if let Some(last) = spans.last_mut()
        && last.row == row
        && start_col <= last.end_col
    {
        last.end_col = last.end_col.max(end_col);
        return;
    }
    spans.push(LinkSpan {
        row,
        start_col,
        end_col,
    });
}

fn is_allowed_osc8_uri(uri: &str) -> bool {
    if uri.is_empty() || uri.chars().any(char::is_control) {
        return false;
    }
    let lower = uri.to_ascii_lowercase();
    lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("file://")
        || lower.starts_with("mailto:")
}

/// Scans `text` for plain-text URLs and returns `(url, start_char_idx, end_char_idx)` for the
/// match covering `target_char_idx`.
pub(crate) fn find_url_containing_char(
    text: &str,
    target_char_idx: usize,
) -> Option<(String, usize, usize)> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    if target_char_idx >= chars.len() {
        return None;
    }

    let mut i = 0;
    while i < chars.len() {
        let byte_pos = chars[i].0;
        let rest = &text[byte_pos..];
        let scheme_len = if rest.starts_with("https://") {
            Some("https://".len())
        } else if rest.starts_with("http://") {
            Some("http://".len())
        } else if rest.starts_with("file://") {
            Some("file://".len())
        } else {
            None
        };

        let Some(scheme_len) = scheme_len else {
            i += 1;
            continue;
        };

        // Ignore schemes embedded immediately after an identifier character (e.g. `foohttps://`).
        if i > 0 && chars[i - 1].1.is_ascii_alphanumeric() {
            i += 1;
            continue;
        }

        let scheme_chars = scheme_len; // ASCII schemes: bytes == chars
        let mut end = i + scheme_chars;
        while end < chars.len() && is_url_char(chars[end].1) {
            end += 1;
        }

        // Trim trailing sentence punctuation and unmatched closing delimiters.
        end = trim_url_end(&chars, i, end);

        if end > i + scheme_chars {
            if target_char_idx >= i && target_char_idx < end {
                let end_byte = if end < chars.len() {
                    chars[end].0
                } else {
                    text.len()
                };
                return Some((text[byte_pos..end_byte].to_owned(), i, end));
            }
            i = end;
        } else {
            i += 1;
        }
    }

    None
}

fn is_url_char(ch: char) -> bool {
    if ch.is_whitespace() || ch.is_control() {
        return false;
    }
    !matches!(
        ch,
        '<' | '>'
            | '"'
            | '`'
            | '\u{3000}'
            | '、'
            | '。'
            | '「'
            | '」'
            | '『'
            | '』'
            | '（'
            | '）'
            | '【'
            | '】'
            | '〈'
            | '〉'
            | '《'
            | '》'
    )
}

fn trim_url_end(chars: &[(usize, char)], start: usize, mut end: usize) -> usize {
    while end > start {
        let last = chars[end - 1].1;
        let should_trim = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' => true,
            ')' => unmatched_closer(chars, start, end, '(', ')'),
            ']' => unmatched_closer(chars, start, end, '[', ']'),
            '}' => unmatched_closer(chars, start, end, '{', '}'),
            _ => false,
        };
        if should_trim {
            end -= 1;
        } else {
            break;
        }
    }
    end
}

fn unmatched_closer(
    chars: &[(usize, char)],
    start: usize,
    end: usize,
    open: char,
    close: char,
) -> bool {
    let mut opens = 0usize;
    let mut closes = 0usize;
    for &(_, ch) in &chars[start..end] {
        if ch == open {
            opens += 1;
        } else if ch == close {
            closes += 1;
        }
    }
    closes > opens
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::PtySession;
    use std::io::Write;

    struct NullSink;
    impl Write for NullSink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn plain_url_trims_punctuation_and_keeps_balanced_parens() {
        let line = "See (https://en.wikipedia.org/wiki/Rust_(programming_language)), ok.";
        let hit = find_url_containing_char(line, 10).unwrap();
        assert_eq!(
            hit.0,
            "https://en.wikipedia.org/wiki/Rust_(programming_language)"
        );
        // Clicking the surrounding '(' or trailing '),' must not match.
        assert!(find_url_containing_char(line, 4).is_none());
        assert!(find_url_containing_char(line, line.len() - 4).is_none());
    }

    #[test]
    fn plain_url_in_wrapped_terminal_rows_resolves_full_url_and_spans() {
        let session = PtySession::headless(20, 6, Box::new(NullSink));
        // 34 chars total -> wraps across row 0 (cols 0..20) and row 1 (cols 0..14).
        session.feed_bytes(b"https://example.com/very/long/path");

        let link = session
            .with_term(|term| link_at(term, 5, 1))
            .flatten()
            .expect("wrapped URL should be detected on continuation row");
        assert_eq!(link.url, "https://example.com/very/long/path");
        assert_eq!(
            link.spans,
            vec![
                LinkSpan {
                    row: 0,
                    start_col: 0,
                    end_col: 20,
                },
                LinkSpan {
                    row: 1,
                    start_col: 0,
                    end_col: 14,
                },
            ]
        );
    }

    #[test]
    fn plain_url_after_wide_cjk_characters_maps_columns_accurately() {
        let session = PtySession::headless(60, 4, Box::new(NullSink));
        // "参照: " -> 2 wide chars (4 cols) + ": " (2 cols) = URL starts at col 6.
        session.feed_bytes("参照: https://example.com/ja".as_bytes());

        let link = session
            .with_term(|term| link_at(term, 8, 0))
            .flatten()
            .expect("URL after CJK text should be detected");
        assert_eq!(link.url, "https://example.com/ja");
        assert_eq!(
            link.spans,
            vec![LinkSpan {
                row: 0,
                start_col: 6,
                end_col: 28,
            }]
        );
        // Clicking on the Japanese prefix must not match.
        assert!(
            session
                .with_term(|term| link_at(term, 2, 0))
                .flatten()
                .is_none()
        );
    }

    #[test]
    fn osc8_hyperlink_returns_uri_and_visible_span() {
        let session = PtySession::headless(60, 4, Box::new(NullSink));
        session.feed_bytes(
            b"Open \x1b]8;;https://github.com/uthree/atelier\x1b\\Atelier\x1b]8;;\x1b\\ now",
        );

        let link = session
            .with_term(|term| link_at(term, 7, 0))
            .flatten()
            .expect("OSC 8 hyperlink should be detected");
        assert_eq!(link.url, "https://github.com/uthree/atelier");
        assert_eq!(
            link.spans,
            vec![LinkSpan {
                row: 0,
                start_col: 5,
                end_col: 12,
            }]
        );
        assert!(
            session
                .with_term(|term| link_at(term, 2, 0))
                .flatten()
                .is_none()
        );
        assert!(
            session
                .with_term(|term| link_at(term, 14, 0))
                .flatten()
                .is_none()
        );
    }
}
