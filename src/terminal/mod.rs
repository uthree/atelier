//! Embedded terminal presentation primitives and (with the `terminal` feature) a full
//! interactive GPUI PTY terminal emulator.
//!
//! Without the `terminal` feature, this module has zero extra dependencies and provides
//! [`TerminalFrame`] plus geometric helpers ([`is_block_element`], [`block_element_rects`],
//! [`cell_edge`], [`format_dropped_path`]) for applications rendering their own grid.
//!
//! With the `terminal` feature enabled (`alacritty_terminal` + `portable-pty`), [`PtySession`]
//! manages the OS pseudo-terminal (`ConPTY` on Windows, `openpty` on macOS/Linux) and
//! [`TerminalView`] renders it inside any GPUI view with live theme sync
//! ([`crate::Colors::terminal`]), Japanese/CJK IME (`EntityInputHandler`), geometric Unicode
//! Block Elements (`U+2580..=U+259F`), mouse selection, copy/paste, scrollback, Ctrl/Cmd+click
//! URL & OSC 8 hyperlink opening, and desktop file-drop path insertion.

#[cfg(feature = "terminal")]
mod input;
#[cfg(feature = "terminal")]
mod pty;
#[cfg(feature = "terminal")]
mod url;
#[cfg(feature = "terminal")]
mod view;

#[cfg(feature = "terminal")]
pub use input::{mouse_wheel_bytes, non_text_keystroke_to_bytes, paste_bytes};
#[cfg(feature = "terminal")]
pub use pty::{PtySession, TermSize, TerminalEventProxy, TerminalPalette};
#[cfg(feature = "terminal")]
pub use view::TerminalView;

use std::path::Path;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::focus::selector;
use crate::theme::ActiveTheme;

/// A themed container for an embedded terminal emulator, with an optional compact toolbar strip
/// above the viewport and focus ring styling aligned with [`crate::Colors::terminal`].
///
/// ```ignore
/// TerminalFrame::new("agent-terminal")
///     .focused(terminal_focused)
///     .toolbar(toolbar_row)
///     .child(terminal_view)
/// ```
#[derive(IntoElement)]
pub struct TerminalFrame {
    id: ElementId,
    focused: bool,
    flush: bool,
    toolbar: Option<AnyElement>,
    content: Option<AnyElement>,
}

impl TerminalFrame {
    /// An empty terminal frame.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            focused: false,
            flush: false,
            toolbar: None,
            content: None,
        }
    }

    /// Whether the terminal currently owns keyboard focus; highlights the frame border when not
    /// [`Self::flush`].
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Draws the terminal edge-to-edge without outer rounding or border.
    ///
    /// Use this inside a [`crate::workspace::DetachedWindowFrame`] or when filling a
    /// [`crate::workspace::DockPanel`] so the terminal does not add a redundant inner frame
    /// inside the window or dock border.
    pub fn flush(mut self, flush: bool) -> Self {
        self.flush = flush;
        self
    }

    /// Compact session toolbar rendered above the terminal viewport (CLI picker, effort picker,
    /// new session, pop-out).
    pub fn toolbar(mut self, toolbar: impl IntoElement) -> Self {
        self.toolbar = Some(toolbar.into_any_element());
        self
    }

    /// The terminal canvas or empty-state launcher inside the frame.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.content = Some(child.into_any_element());
        self
    }
}

impl RenderOnce for TerminalFrame {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let term = &colors.terminal;
        selector(div().id(self.id.clone()), &self.id)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(term.background)
            .text_color(term.foreground)
            .font(theme.typography.mono.clone())
            .when(!self.flush, |frame| {
                frame
                    .rounded(theme.shape.radius_md)
                    .border_1()
                    .border_color(if self.focused {
                        colors.focus_ring
                    } else {
                        colors.border
                    })
            })
            .when_some(self.toolbar, |frame, toolbar| {
                frame.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(theme.spacing.xs)
                        .min_w_0()
                        .px(theme.spacing.sm)
                        .py(theme.spacing.xs)
                        .bg(colors.chrome)
                        .border_b_1()
                        .border_color(colors.separator)
                        .font(theme.typography.ui.clone())
                        .child(toolbar),
                )
            })
            .when_some(self.content, |frame, content| {
                frame.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .child(content),
                )
            })
    }
}

/// Quotes a local file path for pasting into a CLI agent prompt without breaking on whitespace.
pub fn format_dropped_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if raw.chars().any(char::is_whitespace) {
        format!("\"{raw}\"")
    } else {
        raw.into_owned()
    }
}

/// Pixel-snapped coordinate for a terminal cell boundary so adjacent backgrounds and block
/// elements share identical edges without subpixel seams.
pub fn cell_edge(origin: Pixels, step: Pixels, index: usize) -> Pixels {
    px((f32::from(origin) + f32::from(step) * index as f32).round())
}

/// Returns whether `ch` lies in the Unicode Block Elements block (`U+2580..=U+259F`).
pub fn is_block_element(ch: char) -> bool {
    ('\u{2580}'..='\u{259F}').contains(&ch)
}

/// Decomposes a Unicode Block Element (`U+2580..=U+259F`) into normalized cell-space rectangles
/// `(x0, y0, x1, y1)` in `[0.0, 1.0]` plus an opacity multiplier (for shade blocks `░▒▓`).
///
/// Returns an empty list for characters outside `U+2580..=U+259F`.
pub fn block_element_rects(ch: char) -> (Vec<(f32, f32, f32, f32)>, f32) {
    let mut rects = Vec::new();
    let alpha = match ch {
        '\u{2580}' => {
            rects.push((0.0, 0.0, 1.0, 0.5)); // ▀ upper half
            1.0
        }
        '\u{2581}'..='\u{2588}' => {
            let eighths = (ch as u32 - 0x2580) as f32 / 8.0; // ▁..█ lower 1/8..8/8
            rects.push((0.0, 1.0 - eighths, 1.0, 1.0));
            1.0
        }
        '\u{2589}'..='\u{258F}' => {
            let eighths = (0x2590 - ch as u32) as f32 / 8.0; // ▉..▏ left 7/8..1/8
            rects.push((0.0, 0.0, eighths, 1.0));
            1.0
        }
        '\u{2590}' => {
            rects.push((0.5, 0.0, 1.0, 1.0)); // ▐ right half
            1.0
        }
        '\u{2591}' => {
            rects.push((0.0, 0.0, 1.0, 1.0)); // ░ light shade
            0.25
        }
        '\u{2592}' => {
            rects.push((0.0, 0.0, 1.0, 1.0)); // ▒ medium shade
            0.50
        }
        '\u{2593}' => {
            rects.push((0.0, 0.0, 1.0, 1.0)); // ▓ dark shade
            0.75
        }
        '\u{2594}' => {
            rects.push((0.0, 0.0, 1.0, 0.125)); // ▔ upper one eighth
            1.0
        }
        '\u{2595}' => {
            rects.push((0.875, 0.0, 1.0, 1.0)); // ▕ right one eighth
            1.0
        }
        // Quadrants: TL = bit 0, TR = bit 1, BL = bit 2, BR = bit 3.
        '\u{2596}'..='\u{259F}' => {
            let mask: u8 = match ch {
                '\u{2596}' => 0b0100, // ▖ BL
                '\u{2597}' => 0b1000, // ▗ BR
                '\u{2598}' => 0b0001, // ▘ TL
                '\u{2599}' => 0b1101, // ▙ TL+BL+BR
                '\u{259A}' => 0b1001, // ▚ TL+BR
                '\u{259B}' => 0b0111, // ▛ TL+TR+BL
                '\u{259C}' => 0b1011, // ▜ TL+TR+BR
                '\u{259D}' => 0b0010, // ▝ TR
                '\u{259E}' => 0b0110, // ▞ TR+BL
                '\u{259F}' => 0b1110, // ▟ TR+BL+BR
                _ => 0,
            };
            if mask & 0b0001 != 0 {
                rects.push((0.0, 0.0, 0.5, 0.5));
            }
            if mask & 0b0010 != 0 {
                rects.push((0.5, 0.0, 1.0, 0.5));
            }
            if mask & 0b0100 != 0 {
                rects.push((0.0, 0.5, 0.5, 1.0));
            }
            if mask & 0b1000 != 0 {
                rects.push((0.5, 0.5, 1.0, 1.0));
            }
            1.0
        }
        _ => 1.0,
    };
    (rects, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_unicode_block_element_decomposes_into_valid_unit_rects() {
        for code in 0x2580u32..=0x259Fu32 {
            let ch = char::from_u32(code).unwrap();
            assert!(is_block_element(ch));
            let (rects, alpha) = block_element_rects(ch);
            assert!(!rects.is_empty(), "U+{code:04X} produced no rects");
            assert!(alpha > 0.0 && alpha <= 1.0);
            for (x0, y0, x1, y1) in rects {
                assert!(x0 >= 0.0 && x1 <= 1.0 && x0 < x1);
                assert!(y0 >= 0.0 && y1 <= 1.0 && y0 < y1);
            }
        }
        assert!(!is_block_element('A'));
        assert!(block_element_rects('A').0.is_empty());
    }

    #[test]
    fn cell_edge_snaps_to_whole_pixels() {
        assert_eq!(cell_edge(px(8.0), px(7.6), 0), px(8.0));
        assert_eq!(cell_edge(px(8.0), px(7.6), 1), px(16.0));
        assert_eq!(cell_edge(px(8.0), px(7.6), 2), px(23.0));
    }

    #[test]
    fn dropped_paths_quote_only_when_containing_whitespace() {
        assert_eq!(
            format_dropped_path(Path::new("/tmp/song.wav")),
            "/tmp/song.wav"
        );
        assert_eq!(
            format_dropped_path(Path::new("/tmp/my song.wav")),
            "\"/tmp/my song.wav\""
        );
    }
}
