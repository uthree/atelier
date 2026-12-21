//! Terminal presentation primitives: theme-derived frames and pixel-snapped geometric rendering
//! for Unicode Block Elements (`U+2580..=U+259F`).
//!
//! Applications embedding a PTY terminal emulator (such as `alacritty_terminal` + `portable-pty`
//! for an in-panel coding-agent CLI) read [`crate::Colors::terminal`] for theme-harmonised ANSI
//! colours, wrap their canvas in [`TerminalFrame`], and paint block characters with
//! [`block_element_rects`] and [`cell_edge`] so TUI borders, bars and sparklines never show
//! subpixel seams.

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
    toolbar: Option<AnyElement>,
    content: Option<AnyElement>,
}

impl TerminalFrame {
    /// An empty terminal frame.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            focused: false,
            toolbar: None,
            content: None,
        }
    }

    /// Whether the terminal currently owns keyboard focus; highlights the frame border.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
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
            .rounded(theme.shape.radius_md)
            .bg(term.background)
            .text_color(term.foreground)
            .font(theme.typography.mono.clone())
            .border_1()
            .border_color(if self.focused {
                colors.focus_ring
            } else {
                colors.border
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
}
