//! GPUI view for rendering an `alacritty_terminal` grid with Japanese/CJK IME support, mouse
//! selection, copy/paste, scrollback, desktop file-drop path insertion and live Atelier theme
//! integration.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point as TermPoint, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, CursorShape, NamedColor, Rgb};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
    ExternalPaths, FocusHandle, Focusable, Font, FontStyle, FontWeight, Hsla, IntoElement,
    KeyDownEvent, Modifiers, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Render, ScrollDelta, ScrollEvent, SharedString,
    StrikethroughStyle, TextRun, UTF16Selection, UnderlineStyle, Window, canvas, div, fill, point,
    prelude::*, px, size,
};

use super::input::{mouse_wheel_bytes, non_text_keystroke_to_bytes, paste_bytes};
use super::pty::{PtySession, TerminalPalette};
use super::url::{HoveredLink, link_at};
use super::{block_element_rects, cell_edge, format_dropped_path, is_block_element};
use crate::theme::{ActiveTheme, TerminalColors, lighten};

const PADDING_X: Pixels = px(8.0);
const PADDING_Y: Pixels = px(6.0);
const DEFAULT_FONT_SIZE: Pixels = px(13.0);
const LINE_HEIGHT_RATIO: f32 = 1.35;
const POLL_INTERVAL: Duration = Duration::from_millis(16);

type OpenUrlHandler = Box<dyn Fn(&str, &mut Window, &mut App) + 'static>;

#[derive(Clone)]
struct PaintedCell {
    col: usize,
    c: char,
    fg: Hsla,
    bg: Hsla,
    flags: Flags,
    selected: bool,
}

#[derive(Clone)]
struct PaintedRow {
    cells: Vec<PaintedCell>,
}

struct PaintedScreen {
    cols: usize,
    rows: usize,
    lines: Vec<PaintedRow>,
    cursor: Option<(usize, usize, CursorShape)>,
    default_bg: Hsla,
}

/// Self-contained GPUI view wrapping one [`PtySession`].
///
/// Reads [`crate::Colors::terminal`] and [`crate::Typography::mono`] from the active Atelier
/// theme automatically on every render, syncing the PTY's `OSC 10`/`11`/`12` colour replies
/// whenever the theme changes. Wrap it in [`super::TerminalFrame`] for a matching panel border
/// and session toolbar.
pub struct TerminalView {
    session: Arc<PtySession>,
    focus_handle: FocusHandle,
    font_size: Pixels,
    accept_file_drops: bool,
    last_palette: TerminalPalette,
    last_generation: u64,
    marked_text: Option<String>,
    marked_selected: Option<Range<usize>>,
    cursor_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    last_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    cell_metrics: Rc<Cell<(Pixels, Pixels)>>,
    dragging_selection: bool,
    hovered_link: Option<HoveredLink>,
    last_mouse_position: Option<Point<Pixels>>,
    link_modifier_held: bool,
    on_open_url: Option<OpenUrlHandler>,
    _poll_task: gpui::Task<()>,
}

impl TerminalView {
    /// Creates a GPUI terminal view driven by `session` and starts its repaint watcher.
    pub fn new(session: Arc<PtySession>, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let palette = TerminalPalette::from(&cx.theme().colors.terminal);
        session.set_palette(palette);
        let initial_gen = session.generation();
        let poll_session = Arc::clone(&session);
        let poll_task = cx.spawn(async move |this, cx| {
            let mut seen = initial_gen;
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                let current = poll_session.generation();
                if current != seen {
                    seen = current;
                    let alive = this
                        .update(cx, |view, cx| {
                            view.last_generation = current;
                            if view.link_modifier_held {
                                view.update_hovered_link(None, true, cx);
                            }
                            cx.notify();
                        })
                        .is_ok();
                    if !alive {
                        break;
                    }
                } else if this.upgrade().is_none() {
                    break;
                }
            }
        });
        Self {
            session,
            focus_handle,
            font_size: DEFAULT_FONT_SIZE,
            accept_file_drops: true,
            last_palette: palette,
            last_generation: initial_gen,
            marked_text: None,
            marked_selected: None,
            cursor_bounds: Rc::new(Cell::new(None)),
            last_bounds: Rc::new(Cell::new(None)),
            cell_metrics: Rc::new(Cell::new((px(8.0), px(18.0)))),
            dragging_selection: false,
            hovered_link: None,
            last_mouse_position: None,
            link_modifier_held: false,
            on_open_url: None,
            _poll_task: poll_task,
        }
    }

    /// Sets a custom handler invoked when the user Ctrl+clicks (Windows/Linux) or Cmd+clicks
    /// (macOS) a URL or OSC 8 hyperlink in the terminal. When unset, links open via
    /// [`App::open_url`].
    pub fn set_on_open_url(&mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) {
        self.on_open_url = Some(Box::new(handler));
    }

    /// Returns the URL currently highlighted under the pointer while the link modifier is held.
    pub fn hovered_url(&self) -> Option<&str> {
        self.hovered_link.as_ref().map(|link| link.url.as_str())
    }

    /// Sets the terminal cell font size (defaults to 13 px).
    pub fn set_font_size(&mut self, size: Pixels, cx: &mut Context<Self>) {
        self.font_size = size.max(px(8.0));
        cx.notify();
    }

    /// Enables or disables pasting dropped desktop file paths into the PTY (enabled by default).
    pub fn set_accept_file_drops(&mut self, accept: bool) {
        self.accept_file_drops = accept;
    }

    /// Returns whether this terminal currently owns keyboard focus.
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    /// Gives keyboard focus to this terminal view.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle, cx);
    }

    /// Returns the underlying [`PtySession`].
    pub fn session(&self) -> &Arc<PtySession> {
        &self.session
    }

    /// Pastes text into the running CLI session (honouring bracketed paste mode).
    pub fn paste_text(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        let mode = self
            .session
            .with_term(|term| *term.mode())
            .unwrap_or_else(TermMode::empty);
        let bytes = paste_bytes(text, mode);
        self.session.write_bytes(&bytes);
        self.scroll_to_bottom();
    }

    fn scroll_to_bottom(&self) {
        self.session.with_term_mut(|term| {
            term.scroll_display(Scroll::Bottom);
        });
    }

    fn copy_selection(&self, cx: &mut Context<Self>) -> bool {
        let selected = self
            .session
            .with_term(|term| term.selection_to_string())
            .flatten();
        if let Some(text) = selected
            && !text.is_empty()
        {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            return true;
        }
        false
    }

    fn clear_selection(&self) {
        self.session.with_term_mut(|term| {
            term.selection = None;
        });
    }

    fn point_to_cell(&self, position: Point<Pixels>) -> Option<(usize, usize, Side)> {
        let bounds = self.last_bounds.get()?;
        let (cell_w, cell_h) = self.cell_metrics.get();
        if cell_w <= px(0.0) || cell_h <= px(0.0) {
            return None;
        }
        let rel_x = (position.x - bounds.origin.x - PADDING_X).max(px(0.0));
        let rel_y = (position.y - bounds.origin.y - PADDING_Y).max(px(0.0));
        let col = (f32::from(rel_x) / f32::from(cell_w)).floor() as usize;
        let row = (f32::from(rel_y) / f32::from(cell_h)).floor() as usize;
        let frac_x = (f32::from(rel_x) / f32::from(cell_w)).fract();
        let side = if frac_x < 0.5 {
            Side::Left
        } else {
            Side::Right
        };
        Some((col, row, side))
    }

    fn link_at_point(&self, position: Point<Pixels>) -> Option<HoveredLink> {
        let (col, row, _) = self.point_to_cell(position)?;
        self.session.with_term(|term| link_at(term, col, row))?
    }

    fn update_hovered_link(
        &mut self,
        position: Option<Point<Pixels>>,
        modifier_held: bool,
        cx: &mut Context<Self>,
    ) {
        self.link_modifier_held = modifier_held;
        if let Some(pos) = position {
            self.last_mouse_position = Some(pos);
        }
        let next = if modifier_held && !self.dragging_selection {
            self.last_mouse_position
                .and_then(|pos| self.link_at_point(pos))
        } else {
            None
        };
        if self.hovered_link != next {
            self.hovered_link = next;
            cx.notify();
        }
    }

    fn open_url(&self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(handler) = self.on_open_url.as_ref() {
            handler(url, window, cx);
        } else {
            cx.open_url(url);
        }
    }

    fn on_hover(&mut self, hovered: &bool, _window: &mut Window, cx: &mut Context<Self>) {
        if !*hovered {
            self.last_mouse_position = None;
            if self.hovered_link.take().is_some() {
                cx.notify();
            }
        }
    }

    fn on_modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_hovered_link(None, is_link_modifier(&event.modifiers, cx), cx);
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        // While an IME composition is active, let the OS / EntityInputHandler handle key events.
        if self.marked_text.is_some() {
            return;
        }

        let ks = &event.keystroke;
        let key = ks.key.as_str();
        let secondary = ks.modifiers.secondary(cx);
        let shift = ks.modifiers.shift;
        let ctrl = ks.modifiers.control;
        let alt = ks.modifiers.alt;

        // Copy: Cmd+C on macOS, Ctrl+Shift+C on Windows/Linux, or Ctrl+C when a selection exists.
        let is_explicit_copy = key.eq_ignore_ascii_case("c")
            && ((cfg!(target_os = "macos") && secondary && !shift)
                || (!cfg!(target_os = "macos") && ctrl && shift && !alt));
        if is_explicit_copy {
            if self.copy_selection(cx) {
                self.clear_selection();
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        if !cfg!(target_os = "macos")
            && key.eq_ignore_ascii_case("c")
            && ctrl
            && !shift
            && !alt
            && self.copy_selection(cx)
        {
            self.clear_selection();
            cx.stop_propagation();
            cx.notify();
            return;
        }

        // Paste: Cmd+V on macOS, Ctrl+Shift+V or Ctrl+V on Windows/Linux.
        let is_paste = key.eq_ignore_ascii_case("v")
            && ((cfg!(target_os = "macos") && secondary && !shift)
                || (!cfg!(target_os = "macos") && ctrl && !alt));
        if is_paste {
            if let Some(item) = cx.read_from_clipboard()
                && let Some(text) = item.text()
            {
                self.paste_text(&text);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }

        // Scrollback shortcuts (Shift+PageUp / Shift+PageDown).
        if shift && !ctrl && !alt && matches!(key, "pageup" | "pagedown") {
            let delta = if key == "pageup" {
                Scroll::PageUp
            } else {
                Scroll::PageDown
            };
            self.session
                .with_term_mut(|term| term.scroll_display(delta));
            cx.stop_propagation();
            cx.notify();
            return;
        }

        let mode = self
            .session
            .with_term(|term| *term.mode())
            .unwrap_or_else(TermMode::empty);
        if let Some(bytes) = non_text_keystroke_to_bytes(ks, mode) {
            self.clear_selection();
            self.scroll_to_bottom();
            self.session.write_bytes(&bytes);
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        if event.button == MouseButton::Right {
            if self.copy_selection(cx) {
                self.clear_selection();
            } else if let Some(item) = cx.read_from_clipboard()
                && let Some(text) = item.text()
            {
                self.paste_text(&text);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if event.button != MouseButton::Left {
            return;
        }
        if event.click_count == 1
            && is_link_modifier(&event.modifiers, cx)
            && let Some(link) = self.link_at_point(event.position)
        {
            self.open_url(&link.url, window, cx);
            cx.stop_propagation();
            return;
        }
        if let Some((col, row, side)) = self.point_to_cell(event.position) {
            self.dragging_selection = true;
            self.hovered_link = None;
            self.session.with_term_mut(|term| {
                let display_offset = term.grid().display_offset() as i32;
                let max_col = term.columns().saturating_sub(1);
                let max_row = term.screen_lines().saturating_sub(1);
                let pt = TermPoint::new(
                    Line(row.min(max_row) as i32 - display_offset),
                    Column(col.min(max_col)),
                );
                let sel_type = match event.click_count {
                    2 => SelectionType::Semantic,
                    3 => SelectionType::Lines,
                    _ => SelectionType::Simple,
                };
                term.selection = Some(Selection::new(sel_type, pt, side));
            });
            cx.notify();
        }
        cx.stop_propagation();
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_mouse_position = Some(event.position);
        if !self.dragging_selection {
            self.update_hovered_link(
                Some(event.position),
                is_link_modifier(&event.modifiers, cx),
                cx,
            );
            return;
        }
        if let Some((col, row, side)) = self.point_to_cell(event.position) {
            self.session.with_term_mut(|term| {
                let display_offset = term.grid().display_offset() as i32;
                let max_col = term.columns().saturating_sub(1);
                let max_row = term.screen_lines().saturating_sub(1);
                let pt = TermPoint::new(
                    Line(row.min(max_row) as i32 - display_offset),
                    Column(col.min(max_col)),
                );
                if let Some(sel) = term.selection.as_mut() {
                    sel.update(pt, side);
                }
            });
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, _event: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.dragging_selection {
            self.dragging_selection = false;
            cx.notify();
        }
    }

    fn on_scroll_wheel(
        &mut self,
        event: &ScrollEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (_, cell_h) = self.cell_metrics.get();
        let line_delta = match event.delta {
            ScrollDelta::Lines(delta) => delta.y.round() as i32,
            ScrollDelta::Pixels(delta) => {
                let h = f32::from(cell_h).max(1.0);
                (f32::from(delta.y) / h).round() as i32
            }
        };
        if line_delta == 0 {
            return;
        }
        let mode = self
            .session
            .with_term(|term| *term.mode())
            .unwrap_or_else(TermMode::empty);
        if let Some((col, row, _)) = self.point_to_cell(event.position)
            && let Some(bytes) = mouse_wheel_bytes(col, row, line_delta > 0, mode)
        {
            for _ in 0..line_delta.unsigned_abs().min(5) {
                self.session.write_bytes(&bytes);
            }
            cx.stop_propagation();
            return;
        }
        self.session.with_term_mut(|term| {
            term.scroll_display(Scroll::Delta(line_delta));
        });
        if self.link_modifier_held {
            self.update_hovered_link(Some(event.position), true, cx);
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn on_drop_paths(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.accept_file_drops || paths.paths().is_empty() {
            return;
        }
        let formatted: Vec<String> = paths
            .paths()
            .iter()
            .map(|path| format_dropped_path(path))
            .collect();
        window.focus(&self.focus_handle, cx);
        self.paste_text(&formatted.join(" "));
        cx.notify();
    }
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let marked = self.marked_text.as_deref().unwrap_or("");
        let start = utf16_to_byte(marked, range_utf16.start);
        let end = utf16_to_byte(marked, range_utf16.end).max(start);
        *adjusted_range = Some(byte_to_utf16(marked, start)..byte_to_utf16(marked, end));
        Some(marked[start..end].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let marked = self.marked_text.as_deref().unwrap_or("");
        let range = match &self.marked_selected {
            Some(sel) => byte_to_utf16(marked, sel.start)..byte_to_utf16(marked, sel.end),
            None => {
                let len = marked.encode_utf16().count();
                len..len
            }
        };
        Some(UTF16Selection {
            range,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let marked = self.marked_text.as_deref()?;
        Some(0..marked.encode_utf16().count())
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_text.take().is_some() {
            self.marked_selected = None;
            cx.notify();
        }
    }

    fn replace_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_text = None;
        self.marked_selected = None;
        if !text.is_empty() {
            self.clear_selection();
            self.scroll_to_bottom();
            self.session.write_bytes(text.as_bytes());
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if new_text.is_empty() {
            self.marked_text = None;
            self.marked_selected = None;
        } else {
            self.marked_selected = new_selected_range_utf16.map(|range| {
                let start = utf16_to_byte(new_text, range.start);
                let end = utf16_to_byte(new_text, range.end).max(start);
                start..end
            });
            self.marked_text = Some(new_text.to_owned());
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let caret = self
            .cursor_bounds
            .get()
            .filter(|caret| element_bounds.contains(&caret.origin));
        Some(caret.unwrap_or(element_bounds))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let term_colors = theme.colors.terminal.clone();
        let is_dark = theme.appearance.is_dark();
        let font = theme.typography.mono.clone();
        let palette = TerminalPalette::from(&term_colors);
        if palette != self.last_palette {
            self.last_palette = palette;
            self.session.set_palette(palette);
        }

        let session = Arc::clone(&self.session);
        let focus = self.focus_handle.clone();
        let focused = focus.is_focused(window);
        let entity = cx.entity();
        let font_size = self.font_size;
        let marked_text = self.marked_text.clone();
        let cursor_bounds_slot = Rc::clone(&self.cursor_bounds);
        let last_bounds_slot = Rc::clone(&self.last_bounds);
        let cell_metrics_slot = Rc::clone(&self.cell_metrics);
        let hovered_link = self.hovered_link.clone();
        let has_hovered_link = hovered_link.is_some();
        let bg = term_colors.background;

        div()
            .id("atelier-terminal-viewport")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(bg)
            .overflow_hidden()
            .when(has_hovered_link, |el| el.cursor(CursorStyle::PointingHand))
            .on_key_down(cx.listener(Self::on_key_down))
            .on_hover(cx.listener(Self::on_hover))
            .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_scroll(cx.listener(Self::on_scroll_wheel))
            .on_drop(cx.listener(Self::on_drop_paths))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        last_bounds_slot.set(Some(bounds));
                        if focused {
                            window.handle_input(
                                &focus,
                                ElementInputHandler::new(bounds, entity.clone()),
                                cx,
                            );
                        }

                        let cell_w =
                            measure_cell_width(&font, font_size, term_colors.foreground, window);
                        let cell_h = px((f32::from(font_size) * LINE_HEIGHT_RATIO).ceil());
                        cell_metrics_slot.set((cell_w, cell_h));

                        let inner_w = (bounds.size.width - PADDING_X * 2.0).max(cell_w * 20.0);
                        let inner_h = (bounds.size.height - PADDING_Y * 2.0).max(cell_h * 4.0);
                        let cols =
                            (f32::from(inner_w) / f32::from(cell_w)).floor().max(20.0) as usize;
                        let rows =
                            (f32::from(inner_h) / f32::from(cell_h)).floor().max(4.0) as usize;
                        session.resize(cols, rows);

                        let Some(screen) =
                            snapshot_screen(&session, &term_colors, hovered_link.as_ref())
                        else {
                            return;
                        };
                        let caret = paint_screen(
                            window,
                            cx,
                            bounds,
                            &font,
                            font_size,
                            cell_w,
                            cell_h,
                            &screen,
                            &term_colors,
                            is_dark,
                            focused,
                            marked_text.as_deref(),
                        );
                        cursor_bounds_slot.set(caret);
                    },
                )
                .size_full(),
            )
    }
}

fn is_link_modifier(modifiers: &Modifiers, cx: &App) -> bool {
    modifiers.secondary(cx) && !modifiers.alt
}

fn measure_cell_width(font: &Font, font_size: Pixels, fg: Hsla, window: &Window) -> Pixels {
    let run = TextRun {
        len: 1,
        font: font.clone(),
        color: fg,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window
        .text_system()
        .shape_line(SharedString::from("M"), font_size, &[run], None);
    shaped.width.max(px(6.0))
}

fn snapshot_screen(
    session: &PtySession,
    colors: &TerminalColors,
    hovered_link: Option<&HoveredLink>,
) -> Option<PaintedScreen> {
    session.with_term(|term| {
        let content = term.renderable_content();
        let cols = term.columns();
        let rows = term.screen_lines();
        let display_offset = content.display_offset as i32;
        let selection = content.selection;
        let mut lines: Vec<PaintedRow> = (0..rows)
            .map(|_| PaintedRow {
                cells: Vec::with_capacity(cols),
            })
            .collect();

        for indexed in content.display_iter {
            let row_idx = indexed.point.line.0 + display_offset;
            if row_idx < 0 || row_idx as usize >= rows {
                continue;
            }
            let col = indexed.point.column.0;
            if col >= cols {
                continue;
            }
            let cell = indexed.cell;
            let mut flags = cell.flags;
            if flags.contains(Flags::WIDE_CHAR_SPACER)
                || flags.contains(Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            if hovered_link.is_some_and(|link| link.contains_cell(row_idx as usize, col)) {
                flags |= Flags::UNDERLINE;
            }
            let mut fg = resolve_ansi_color(cell.fg, colors, true);
            let mut bg = resolve_ansi_color(cell.bg, colors, false);
            if flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if flags.contains(Flags::DIM) {
                fg.a *= 0.65;
            }
            let selected = selection.is_some_and(|sel| sel.contains(indexed.point));
            lines[row_idx as usize].cells.push(PaintedCell {
                col,
                c: if flags.contains(Flags::HIDDEN) {
                    ' '
                } else {
                    cell.c
                },
                fg,
                bg,
                flags,
                selected,
            });
        }

        let cursor_visible = content.mode.contains(TermMode::SHOW_CURSOR)
            && content.cursor.shape != CursorShape::Hidden;
        let cursor = if cursor_visible {
            let cy = content.cursor.point.line.0 + display_offset;
            if cy >= 0 && (cy as usize) < rows {
                Some((
                    content.cursor.point.column.0.min(cols.saturating_sub(1)),
                    cy as usize,
                    content.cursor.shape,
                ))
            } else {
                None
            }
        } else {
            None
        };

        PaintedScreen {
            cols,
            rows,
            lines,
            cursor,
            default_bg: colors.background,
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn paint_screen(
    window: &mut Window,
    cx: &mut gpui::App,
    bounds: Bounds<Pixels>,
    font: &Font,
    font_size: Pixels,
    cell_w: Pixels,
    cell_h: Pixels,
    screen: &PaintedScreen,
    colors: &TerminalColors,
    is_dark: bool,
    focused: bool,
    marked_text: Option<&str>,
) -> Option<Bounds<Pixels>> {
    let origin_x = bounds.origin.x + PADDING_X;
    let origin_y = bounds.origin.y + PADDING_Y;

    // 1. Background quads (coalesced per contiguous span) and selection highlights.
    for (row_idx, row) in screen.lines.iter().enumerate() {
        let y0 = cell_edge(origin_y, cell_h, row_idx);
        let y1 = cell_edge(origin_y, cell_h, row_idx + 1);
        let row_h = y1 - y0;
        let mut span: Option<(usize, usize, Hsla)> = None;
        for cell in &row.cells {
            let width_cells = if cell.flags.contains(Flags::WIDE_CHAR) {
                2
            } else {
                1
            };
            let cell_bg = if cell.selected {
                colors.selection
            } else if cell.bg != screen.default_bg {
                cell.bg
            } else {
                if let Some((start, end, bg)) = span.take() {
                    paint_cell_bg(window, origin_x, y0, cell_w, row_h, start, end, bg);
                }
                continue;
            };
            match span {
                Some((start, end, bg)) if end == cell.col && bg == cell_bg => {
                    span = Some((start, cell.col + width_cells, bg));
                }
                Some((start, end, bg)) => {
                    paint_cell_bg(window, origin_x, y0, cell_w, row_h, start, end, bg);
                    span = Some((cell.col, cell.col + width_cells, cell_bg));
                }
                None => {
                    span = Some((cell.col, cell.col + width_cells, cell_bg));
                }
            }
        }
        if let Some((start, end, bg)) = span {
            paint_cell_bg(window, origin_x, y0, cell_w, row_h, start, end, bg);
        }
    }

    // 2. Text runs per row (coalescing single-width runs; geometric Unicode Block Elements).
    for (row_idx, row) in screen.lines.iter().enumerate() {
        let y = origin_y + cell_h * row_idx as f32;
        let y0 = cell_edge(origin_y, cell_h, row_idx);
        let y1 = cell_edge(origin_y, cell_h, row_idx + 1);
        let mut run_text = String::new();
        let mut run_start_col: usize = 0;
        let mut run_next_col: usize = 0;
        let mut run_style: Option<(Hsla, Flags)> = None;

        let flush_run = |window: &mut Window,
                         cx: &mut gpui::App,
                         text: &mut String,
                         start_col: usize,
                         style: &mut Option<(Hsla, Flags)>| {
            let Some((fg, flags)) = style.take() else {
                text.clear();
                return;
            };
            if text.is_empty() {
                return;
            }
            let shaped_run = make_text_run(text.len(), font, fg, flags);
            let shaped = window.text_system().shape_line(
                SharedString::from(std::mem::take(text)),
                font_size,
                &[shaped_run],
                Some(cell_w),
            );
            let _ = shaped.paint(
                point(origin_x + cell_w * start_col as f32, y),
                cell_h,
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            );
        };

        for cell in &row.cells {
            let is_wide = cell.flags.contains(Flags::WIDE_CHAR);
            let has_decoration = cell.flags.intersects(
                Flags::UNDERLINE | Flags::DOUBLE_UNDERLINE | Flags::UNDERCURL | Flags::STRIKEOUT,
            );
            if cell.c == ' ' && !has_decoration {
                flush_run(window, cx, &mut run_text, run_start_col, &mut run_style);
                continue;
            }

            if !has_decoration && is_block_element(cell.c) {
                flush_run(window, cx, &mut run_text, run_start_col, &mut run_style);
                let x0 = cell_edge(origin_x, cell_w, cell.col);
                let x1 = cell_edge(origin_x, cell_w, cell.col + if is_wide { 2 } else { 1 });
                paint_block_element(window, x0, y0, x1 - x0, y1 - y0, cell.c, cell.fg);
                continue;
            }

            if is_wide {
                flush_run(window, cx, &mut run_text, run_start_col, &mut run_style);
                let s = cell.c.to_string();
                let shaped_run = make_text_run(s.len(), font, cell.fg, cell.flags);
                let shaped = window.text_system().shape_line(
                    SharedString::from(s),
                    font_size,
                    &[shaped_run],
                    None,
                );
                let _ = shaped.paint(
                    point(origin_x + cell_w * cell.col as f32, y),
                    cell_h,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
                continue;
            }

            let style_key = (
                cell.fg,
                cell.flags
                    & (Flags::BOLD
                        | Flags::ITALIC
                        | Flags::UNDERLINE
                        | Flags::DOUBLE_UNDERLINE
                        | Flags::UNDERCURL
                        | Flags::STRIKEOUT),
            );
            if run_style == Some(style_key) && run_next_col == cell.col {
                run_text.push(cell.c);
                run_next_col = cell.col + 1;
            } else {
                flush_run(window, cx, &mut run_text, run_start_col, &mut run_style);
                run_start_col = cell.col;
                run_next_col = cell.col + 1;
                run_style = Some(style_key);
                run_text.push(cell.c);
            }
        }
        flush_run(window, cx, &mut run_text, run_start_col, &mut run_style);
    }

    // 3. Cursor + IME preedit overlay.
    let mut caret_bounds = None;
    if let Some((col, row, shape)) = screen.cursor {
        let cx_pos = origin_x + cell_w * col as f32;
        let cy_pos = origin_y + cell_h * row as f32;
        let cell_rect = Bounds {
            origin: point(cx_pos, cy_pos),
            size: size(cell_w, cell_h),
        };
        caret_bounds = Some(cell_rect);

        let cursor_color = colors.cursor.opacity(if focused { 0.85 } else { 0.35 });
        match shape {
            CursorShape::Beam => {
                window.paint_quad(fill(
                    Bounds {
                        origin: point(cx_pos, cy_pos),
                        size: size(px(2.0), cell_h),
                    },
                    cursor_color,
                ));
            }
            CursorShape::Underline => {
                window.paint_quad(fill(
                    Bounds {
                        origin: point(cx_pos, cy_pos + cell_h - px(2.0)),
                        size: size(cell_w, px(2.0)),
                    },
                    cursor_color,
                ));
            }
            _ => {
                let block_color = colors.cursor.opacity(if focused { 0.35 } else { 0.18 });
                window.paint_quad(fill(cell_rect, block_color));
                window.paint_quad(fill(
                    Bounds {
                        origin: point(cx_pos, cy_pos + cell_h - px(2.0)),
                        size: size(cell_w, px(2.0)),
                    },
                    cursor_color,
                ));
            }
        }

        if let Some(preedit) = marked_text
            && !preedit.is_empty()
        {
            let run = TextRun {
                len: preedit.len(),
                font: font.clone(),
                color: colors.foreground,
                background_color: None,
                underline: Some(UnderlineStyle {
                    thickness: px(1.5),
                    color: Some(colors.cursor),
                    wavy: false,
                }),
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(
                SharedString::from(preedit.to_owned()),
                font_size,
                &[run],
                None,
            );
            let max_w = (bounds.origin.x + bounds.size.width - cx_pos - PADDING_X).max(cell_w);
            let overlay_w = shaped.width.min(max_w) + px(4.0);
            let overlay_bg = lighten(colors.background, if is_dark { 0.08 } else { -0.06 });
            window.paint_quad(fill(
                Bounds {
                    origin: point(cx_pos, cy_pos),
                    size: size(overlay_w, cell_h),
                },
                overlay_bg,
            ));
            let _ = shaped.paint(
                point(cx_pos + px(2.0), cy_pos),
                cell_h,
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            );
            caret_bounds = Some(Bounds {
                origin: point(cx_pos + shaped.width.min(max_w), cy_pos),
                size: size(px(2.0), cell_h),
            });
        }
    } else if screen.cols > 0 && screen.rows > 0 {
        caret_bounds = Some(Bounds {
            origin: point(origin_x, origin_y),
            size: size(cell_w, cell_h),
        });
    }

    caret_bounds
}

#[allow(clippy::too_many_arguments)]
fn paint_block_element(
    window: &mut Window,
    x: Pixels,
    y: Pixels,
    w: Pixels,
    h: Pixels,
    ch: char,
    fg: Hsla,
) {
    let (rects, alpha) = block_element_rects(ch);
    let mut color = fg;
    color.a *= alpha;
    let bx = f32::from(x);
    let by = f32::from(y);
    let bw = f32::from(w);
    let bh = f32::from(h);
    for (rx0, ry0, rx1, ry1) in rects {
        let qx0 = (bx + bw * rx0).round();
        let qy0 = (by + bh * ry0).round();
        let qx1 = (bx + bw * rx1).round();
        let qy1 = (by + bh * ry1).round();
        if qx1 > qx0 && qy1 > qy0 {
            window.paint_quad(fill(
                Bounds {
                    origin: point(px(qx0), px(qy0)),
                    size: size(px(qx1 - qx0), px(qy1 - qy0)),
                },
                color,
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_cell_bg(
    window: &mut Window,
    origin_x: Pixels,
    y: Pixels,
    cell_w: Pixels,
    cell_h: Pixels,
    start_col: usize,
    end_col: usize,
    bg: Hsla,
) {
    let x0 = cell_edge(origin_x, cell_w, start_col);
    let x1 = cell_edge(origin_x, cell_w, end_col);
    window.paint_quad(fill(
        Bounds {
            origin: point(x0, y),
            size: size(x1 - x0, cell_h),
        },
        bg,
    ));
}

fn make_text_run(len: usize, base_font: &Font, fg: Hsla, flags: Flags) -> TextRun {
    let mut font = base_font.clone();
    if flags.contains(Flags::BOLD) {
        font.weight = FontWeight::BOLD;
    }
    if flags.contains(Flags::ITALIC) {
        font.style = FontStyle::Italic;
    }
    let underline =
        if flags.intersects(Flags::UNDERLINE | Flags::DOUBLE_UNDERLINE | Flags::UNDERCURL) {
            Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(fg),
                wavy: flags.contains(Flags::UNDERCURL),
            })
        } else {
            None
        };
    let strikethrough = flags
        .contains(Flags::STRIKEOUT)
        .then(|| StrikethroughStyle {
            thickness: px(1.0),
            color: Some(fg),
        });
    TextRun {
        len,
        font,
        color: fg,
        background_color: None,
        underline,
        strikethrough,
    }
}

fn resolve_ansi_color(color: AnsiColor, colors: &TerminalColors, is_fg: bool) -> Hsla {
    match color {
        AnsiColor::Spec(rgb_val) => rgb_to_hsla(rgb_val),
        AnsiColor::Named(named) => named_color_to_hsla(named, colors, is_fg),
        AnsiColor::Indexed(idx) => indexed_color_to_hsla(idx, colors),
    }
}

fn named_color_to_hsla(named: NamedColor, colors: &TerminalColors, is_fg: bool) -> Hsla {
    match named {
        NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::DimForeground => {
            colors.foreground
        }
        NamedColor::Background => colors.background,
        NamedColor::Cursor => colors.cursor,
        NamedColor::Black | NamedColor::DimBlack => colors.ansi[0],
        NamedColor::Red | NamedColor::DimRed => colors.ansi[1],
        NamedColor::Green | NamedColor::DimGreen => colors.ansi[2],
        NamedColor::Yellow | NamedColor::DimYellow => colors.ansi[3],
        NamedColor::Blue | NamedColor::DimBlue => colors.ansi[4],
        NamedColor::Magenta | NamedColor::DimMagenta => colors.ansi[5],
        NamedColor::Cyan | NamedColor::DimCyan => colors.ansi[6],
        NamedColor::White | NamedColor::DimWhite => colors.ansi[7],
        NamedColor::BrightBlack => colors.ansi[8],
        NamedColor::BrightRed => colors.ansi[9],
        NamedColor::BrightGreen => colors.ansi[10],
        NamedColor::BrightYellow => colors.ansi[11],
        NamedColor::BrightBlue => colors.ansi[12],
        NamedColor::BrightMagenta => colors.ansi[13],
        NamedColor::BrightCyan => colors.ansi[14],
        NamedColor::BrightWhite => colors.ansi[15],
        #[allow(unreachable_patterns)]
        _ => {
            if is_fg {
                colors.foreground
            } else {
                colors.background
            }
        }
    }
}

fn indexed_color_to_hsla(idx: u8, colors: &TerminalColors) -> Hsla {
    match idx {
        0..=15 => colors.ansi[idx as usize],
        16..=231 => {
            let v = idx - 16;
            let b = v % 6;
            let g = (v / 6) % 6;
            let r = v / 36;
            let level = |c: u8| if c == 0 { 0 } else { 55 + c * 40 };
            rgb_to_hsla(Rgb {
                r: level(r),
                g: level(g),
                b: level(b),
            })
        }
        232..=255 => {
            let gray = 8 + (idx - 232) * 10;
            rgb_to_hsla(Rgb {
                r: gray,
                g: gray,
                b: gray,
            })
        }
    }
}

fn rgb_to_hsla(c: Rgb) -> Hsla {
    let rgba = atelier_tokens::Rgba {
        r: c.r as f32 / 255.0,
        g: c.g as f32 / 255.0,
        b: c.b as f32 / 255.0,
        a: 1.0,
    };
    let color = atelier_tokens::Color::from_rgba(rgba);
    gpui::hsla(color.h, color.s, color.l, color.a)
}

fn utf16_to_byte(text: &str, utf16_offset: usize) -> usize {
    let mut units = 0;
    for (byte_idx, ch) in text.char_indices() {
        if units >= utf16_offset {
            return byte_idx;
        }
        units += ch.len_utf16();
    }
    text.len()
}

fn byte_to_utf16(text: &str, byte_offset: usize) -> usize {
    text[..byte_offset.min(text.len())].encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::Mutex;

    struct VecSink(Arc<Mutex<Vec<u8>>>);
    impl Write for VecSink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            if let Ok(mut out) = self.0.lock() {
                out.extend_from_slice(buf);
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[gpui::test]
    fn ime_composition_overlays_preedit_and_commits_utf8_to_pty(cx: &mut gpui::TestAppContext) {
        let sink = Arc::new(Mutex::new(Vec::<u8>::new()));
        let session = Arc::new(PtySession::headless(
            80,
            24,
            Box::new(VecSink(Arc::clone(&sink))),
        ));
        session.feed_bytes(b"prompt> ");

        let (view, cx) = cx.add_window_view(|_window, cx| TerminalView::new(session, cx));
        cx.run_until_parked();

        // 1. IME preedit must NOT write to the PTY yet, and must expose marked_text_range.
        view.update_in(cx, |this, window, cx| {
            this.replace_and_mark_text_in_range(None, "さっきょく", Some(0..5), window, cx);
            assert_eq!(this.marked_text_range(window, cx), Some(0..5));
        });
        assert!(sink.lock().unwrap().is_empty());

        // 2. Committing Japanese text clears marked range and sends UTF-8 bytes to the PTY.
        view.update_in(cx, |this, window, cx| {
            this.replace_text_in_range(None, "作曲して", window, cx);
            assert_eq!(this.marked_text_range(window, cx), None);
        });
        assert_eq!(sink.lock().unwrap().as_slice(), "作曲して".as_bytes());
    }

    #[gpui::test]
    fn modifier_hover_and_click_opens_terminal_url(cx: &mut gpui::TestAppContext) {
        let sink = Arc::new(Mutex::new(Vec::<u8>::new()));
        let session = Arc::new(PtySession::headless(
            80,
            24,
            Box::new(VecSink(Arc::clone(&sink))),
        ));
        session.feed_bytes(b"Visit https://example.com/docs for details");

        let opened = Arc::new(Mutex::new(Vec::<String>::new()));
        let opened_cb = Arc::clone(&opened);
        let (view, cx) = cx.add_window_view(|_window, cx| {
            let mut tv = TerminalView::new(session, cx);
            tv.set_on_open_url(move |url, _window, _cx| {
                opened_cb.lock().unwrap().push(url.to_owned());
            });
            tv
        });
        cx.run_until_parked();

        // Compute the pixel position of column 10 on row 0 ("Visit http..." -> inside the URL).
        let url_pos = view.read_with(cx, |this, _cx| {
            let bounds = this.last_bounds.get().expect("viewport should be painted");
            let (cell_w, cell_h) = this.cell_metrics.get();
            point(
                bounds.origin.x + PADDING_X + cell_w * 10.5,
                bounds.origin.y + PADDING_Y + cell_h * 0.5,
            )
        });

        // Hovering without the link modifier must not highlight a link.
        view.update_in(cx, |this, window, cx| {
            this.on_mouse_move(
                &MouseMoveEvent {
                    position: url_pos,
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                },
                window,
                cx,
            );
            assert_eq!(this.hovered_url(), None);
        });

        // Holding the secondary modifier (Ctrl on Windows/Linux, Cmd on macOS) highlights the URL.
        let link_mod = view.update_in(cx, |this, window, cx| {
            let link_mod = Modifiers::secondary_key(cx);
            this.on_modifiers_changed(
                &ModifiersChangedEvent {
                    modifiers: link_mod,
                    capslock: Default::default(),
                },
                window,
                cx,
            );
            assert_eq!(this.hovered_url(), Some("https://example.com/docs"));
            link_mod
        });

        // Clicking with the link modifier opens the URL without starting a selection drag.
        view.update_in(cx, |this, window, cx| {
            this.on_mouse_down(
                &MouseDownEvent {
                    button: MouseButton::Left,
                    position: url_pos,
                    modifiers: link_mod,
                    click_count: 1,
                    first_mouse: false,
                },
                window,
                cx,
            );
            assert!(!this.dragging_selection);
        });
        assert_eq!(
            opened.lock().unwrap().as_slice(),
            &["https://example.com/docs".to_owned()]
        );

        // Plain left-click does NOT open the URL and starts a normal selection drag.
        view.update_in(cx, |this, window, cx| {
            this.on_mouse_down(
                &MouseDownEvent {
                    button: MouseButton::Left,
                    position: url_pos,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                },
                window,
                cx,
            );
            assert!(this.dragging_selection);
        });
        assert_eq!(opened.lock().unwrap().len(), 1);
    }
}
