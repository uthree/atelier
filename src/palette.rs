//! Command palette: find any command by typing, and run it from the keyboard.
//!
//! Every [`PaletteEntry`] carries a command value `C`, a group heading, a localized label, an
//! optional formatted shortcut, and an optional English (or alternate-language) alias so users can
//! search in either their interface language or English without switching locale.
//!
//! Matching, scoring, selection stepping, and visible-window slicing are pure functions testable
//! without opening a window. [`CommandPalette`] wires them to an IME-safe [`crate::TextInput`]
//! (`completing(true)`) and renders the modal sheet.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, SharedString, Styled, Window, deferred, div,
    prelude::FluentBuilder, px,
};

use crate::controls::TextField;
use crate::display::{Divider, Kbd};
use crate::icon::{Icon, IconName};
use crate::input::{TextInput, TextInputEvent};
use crate::strings::ActiveStrings;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

/// Default number of command rows shown at once in the palette list.
pub const DEFAULT_VISIBLE_ROWS: usize = 9;

/// One row of a [`CommandPalette`], carrying everything needed to match and render it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteEntry<C> {
    /// Command value returned when this row is chosen.
    pub command: C,
    /// Section heading shown before the command label (for example `"File"` or `"View"`).
    pub group: SharedString,
    /// Command label in the active UI language.
    pub label: SharedString,
    /// Optional platform-formatted shortcut hint (for example `"Ctrl+S"` or `"⌘S"`).
    pub shortcut: Option<SharedString>,
    /// Optional alternate-language haystack (typically English `"{group} {label}"`) for
    /// bilingual search when the UI is not in English.
    pub alias: Option<SharedString>,
    /// Whether this command can currently be executed.
    pub enabled: bool,
}

impl<C> PaletteEntry<C> {
    /// Creates an enabled entry with `command`, `group`, and `label`.
    pub fn new(command: C, group: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            command,
            group: group.into(),
            label: label.into(),
            shortcut: None,
            alias: None,
            enabled: true,
        }
    }

    /// Attaches a formatted shortcut hint. Empty strings are ignored.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        let shortcut = shortcut.into();
        self.shortcut = (!shortcut.is_empty()).then_some(shortcut);
        self
    }

    /// Attaches an alternate-language haystack (such as English `"{group} {label}"`) for
    /// bilingual matching. Empty strings are ignored.
    pub fn alias(mut self, alias: impl Into<SharedString>) -> Self {
        let alias = alias.into();
        self.alias = (!alias.is_empty()).then_some(alias);
        self
    }

    /// Enables or disables execution of this entry.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Marks this entry as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.enabled = !disabled;
        self
    }

    /// Combined search text (`"{group} {label}"`).
    pub fn haystack(&self) -> String {
        if self.group.is_empty() {
            self.label.to_string()
        } else {
            format!("{} {}", self.group, self.label)
        }
    }

    /// Match score against `query` in either the displayed language or the optional alias.
    pub fn score(&self, query: &str) -> Option<i32> {
        best_score(query, &self.haystack(), self.alias.as_deref())
    }
}

/// Scores how well a single word matches `text` as a case-insensitive subsequence.
///
/// Rewards word-start matches (+8), consecutive character matches (+5), and prefix matches (+6),
/// with a small penalty for longer targets so tighter matches rank first.
fn word_score(word: &str, text: &str) -> Option<i32> {
    let needle: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return Some(0);
    }
    let hay: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();

    let mut score: i32 = 0;
    let mut prev_match: Option<usize> = None;
    let mut search_from = 0usize;

    for &ch in &needle {
        let found = hay[search_from..].iter().position(|&h| h == ch)?;
        let idx = search_from + found;
        score += 1;
        if idx == 0 {
            score += 6;
        }
        if idx == 0 || is_word_boundary(hay[idx - 1]) {
            score += 8;
        }
        if prev_match == Some(idx.saturating_sub(1)) && prev_match.is_some() {
            score += 5;
        }
        prev_match = Some(idx);
        search_from = idx + 1;
    }

    score -= (hay.len() as i32) / 4;
    Some(score)
}

fn is_word_boundary(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '/' | '-' | '_' | ':' | '.' | '·' | '(' | '[' | '「' | '（'
        )
}

/// Scores how well a multi-word `query` matches `text`.
///
/// Every whitespace-separated word in `query` must match `text`; their scores are summed. An
/// empty/whitespace-only query matches everything with score `0`.
pub fn match_score(query: &str, text: &str) -> Option<i32> {
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return Some(0);
    }
    let mut total = 0i32;
    for word in words {
        total += word_score(word, text)?;
    }
    Some(total)
}

/// Scores `query` against `drawn` and an optional alternate-language `alias`, returning the higher
/// score so neither language penalizes or double-counts the other.
pub fn best_score(query: &str, drawn: &str, alias: Option<&str>) -> Option<i32> {
    let primary = match_score(query, drawn);
    let secondary = alias.and_then(|text| match_score(query, text));
    match (primary, secondary) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (found, other) => found.or(other),
    }
}

/// Returns indices of matching entries sorted by descending score, preserving original order on
/// ties. When `query` is blank, returns all indices in original order.
pub fn filter_entries<C>(entries: &[PaletteEntry<C>], query: &str) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..entries.len()).collect();
    }
    let mut scored: Vec<(usize, i32)> = entries
        .iter()
        .enumerate()
        .filter_map(|(idx, entry)| entry.score(query).map(|score| (idx, score)))
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scored.into_iter().map(|(idx, _)| idx).collect()
}

/// Computes the slice of rows to render so `selected` stays inside a window of at most `max_rows`.
pub fn visible_window(selected: usize, len: usize, max_rows: usize) -> Range<usize> {
    if len == 0 || max_rows == 0 {
        return 0..0;
    }
    if len <= max_rows {
        return 0..len;
    }
    let clamped = selected.min(len - 1);
    let half = max_rows / 2;
    let start = clamped.saturating_sub(half).min(len - max_rows);
    start..(start + max_rows)
}

/// Moves `current` by `delta` with wrap-around across `len` rows.
pub fn step_selection(current: usize, len: usize, delta: isize) -> usize {
    if len == 0 {
        return 0;
    }
    let len_isize = len as isize;
    ((current as isize + delta).rem_euclid(len_isize)) as usize
}

/// Stateful host for an Atelier command palette backed by an IME-safe [`TextInput`].
///
/// Subscribe to `palette.input()` for [`TextInputEvent`] in your view and forward events to
/// [`CommandPalette::handle_input_event`], or call [`CommandPalette::render`] to draw the modal
/// sheet when open.
pub struct CommandPalette<C> {
    input: Entity<TextInput>,
    open: bool,
    entries: Vec<PaletteEntry<C>>,
    selected: usize,
    previous_focus: Option<FocusHandle>,
    visible_rows: usize,
}

impl<C: Clone + 'static> CommandPalette<C> {
    /// Creates a closed command palette with its own [`TextInput`] configured with
    /// `completing(true)` so arrow keys, Enter, and Escape route through [`TextInputEvent`] only
    /// when IME composition is not active.
    pub fn new(cx: &mut App) -> Self {
        let input = cx.new(|cx| TextInput::new(cx).completing(true));
        Self {
            input,
            open: false,
            entries: Vec::new(),
            selected: 0,
            previous_focus: None,
            visible_rows: DEFAULT_VISIBLE_ROWS,
        }
    }

    /// Sets the maximum number of visible result rows.
    pub fn visible_rows(mut self, rows: usize) -> Self {
        self.visible_rows = rows.max(1);
        self
    }

    /// The underlying [`TextInput`] entity; subscribe to it for [`TextInputEvent`].
    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    /// Whether the palette is currently open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the palette with `entries`, clears the query, records the current focus handle, and
    /// focuses the palette search input.
    pub fn open(&mut self, entries: Vec<PaletteEntry<C>>, window: &mut Window, cx: &mut App) {
        self.previous_focus = window.focused(cx);
        self.entries = entries;
        self.selected = 0;
        self.open = true;
        self.input.update(cx, |input, cx| {
            input.set_text("", cx);
            input.focus(window, cx);
        });
    }

    /// Closes the palette and restores focus to the handle that was focused before opening.
    pub fn close(&mut self, window: &mut Window, cx: &mut App) {
        if !self.open {
            return;
        }
        self.open = false;
        self.entries.clear();
        self.selected = 0;
        if let Some(prev) = self.previous_focus.take() {
            window.focus(&prev, cx);
        }
    }

    /// Current query text in the palette input.
    pub fn query(&self, cx: &App) -> String {
        self.input.read(cx).text().to_string()
    }

    /// Indices of entries matching the current query.
    pub fn filtered_indices(&self, cx: &App) -> Vec<usize> {
        filter_entries(&self.entries, self.input.read(cx).text())
    }

    /// Handles a [`TextInputEvent`] emitted by [`CommandPalette::input`].
    ///
    /// Returns `Some(command)` when the user confirms an enabled command, closing the palette.
    pub fn handle_input_event(
        &mut self,
        event: &TextInputEvent,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<C> {
        if !self.open {
            return None;
        }
        match event {
            TextInputEvent::Changed => {
                self.selected = 0;
                None
            }
            TextInputEvent::PreviousCompletion => {
                let len = self.filtered_indices(cx).len();
                self.selected = step_selection(self.selected, len, -1);
                None
            }
            TextInputEvent::NextCompletion => {
                let len = self.filtered_indices(cx).len();
                self.selected = step_selection(self.selected, len, 1);
                None
            }
            TextInputEvent::Cancel => {
                self.close(window, cx);
                None
            }
            TextInputEvent::Submit => {
                let matches = self.filtered_indices(cx);
                let chosen = matches
                    .get(self.selected)
                    .and_then(|&idx| self.entries.get(idx))
                    .filter(|entry| entry.enabled)
                    .map(|entry| entry.command.clone());
                if chosen.is_some() {
                    self.close(window, cx);
                }
                chosen
            }
            _ => None,
        }
    }

    /// Renders the modal command palette overlay when open, or `None` when closed.
    pub fn render<FRun, FDismiss>(
        &self,
        id: impl Into<ElementId>,
        on_run: FRun,
        on_dismiss: FDismiss,
        _window: &Window,
        cx: &App,
    ) -> Option<AnyElement>
    where
        FRun: Fn(C, &mut Window, &mut App) + 'static,
        FDismiss: Fn(&mut Window, &mut App) + 'static,
    {
        if !self.open {
            return None;
        }

        let theme = cx.theme();
        let strings = cx.strings();
        let query = self.query(cx);
        let matches = filter_entries(&self.entries, &query);
        let selected = if matches.is_empty() {
            0
        } else {
            self.selected.min(matches.len() - 1)
        };
        let window_range = visible_window(selected, matches.len(), self.visible_rows);

        let on_run = Rc::new(on_run);
        let on_dismiss = Rc::new(on_dismiss);
        let dismiss_backdrop = on_dismiss.clone();

        let id_base = id.into();

        let mut list = div().flex().flex_col().py(px(4.));
        if matches.is_empty() {
            let empty_msg = strings.palette_no_matches(&query);
            list = list.child(
                div()
                    .px(px(14.))
                    .py(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Label::new(empty_msg)
                            .size(TextSize::Small)
                            .color(TextColor::Muted),
                    ),
            );
        } else {
            for (row_offset, &entry_idx) in matches[window_range.clone()].iter().enumerate() {
                let match_pos = window_range.start + row_offset;
                let entry = &self.entries[entry_idx];
                let is_selected = match_pos == selected;
                let enabled = entry.enabled;
                let cmd = entry.command.clone();
                let run_cb = on_run.clone();

                let row_bg = if is_selected {
                    theme.colors.selected
                } else {
                    gpui::transparent_black()
                };

                let row = div()
                    .id(ElementId::Name(format!("{id_base}-row-{match_pos}").into()))
                    .mx(px(4.))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(theme.shape.radius_sm)
                    .bg(row_bg)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .when(enabled, |row| {
                        row.cursor_pointer()
                            .hover(|style| style.bg(theme.colors.hover))
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                cx.stop_propagation();
                                run_cb(cmd.clone(), window, cx);
                            })
                    })
                    .when(!enabled, |row| row.opacity(0.45))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .min_w_0()
                            .flex_1()
                            .when(!entry.group.is_empty(), |el| {
                                el.child(
                                    Label::new(entry.group.clone())
                                        .size(TextSize::XSmall)
                                        .color(TextColor::Muted),
                                )
                            })
                            .child(Label::new(entry.label.clone()).size(TextSize::Small).color(
                                if enabled {
                                    TextColor::Default
                                } else {
                                    TextColor::Muted
                                },
                            )),
                    )
                    .when_some(entry.shortcut.clone(), |row, ks| row.child(Kbd::new(ks)));

                list = list.child(row);
            }
        }

        let count_label: SharedString =
            format!("{} / {}", matches.len(), self.entries.len()).into();
        let input_focused = self.input.read(cx).is_focused(_window);

        let sheet = div()
            .id(ElementId::Name(format!("{id_base}-sheet").into()))
            .w(px(540.))
            .max_w(px(640.))
            .bg(theme.colors.overlay)
            .border_1()
            .border_color(theme.colors.border)
            .rounded(theme.shape.radius_lg)
            .shadow(theme.elevation.high.clone())
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Icon::new(IconName::Search)
                            .size(px(15.))
                            .color(theme.colors.text_muted),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            TextField::new()
                                .placeholder(strings.palette_placeholder.clone())
                                .empty(query.is_empty())
                                .focused(input_focused)
                                .child(self.input.clone()),
                        ),
                    ),
            )
            .child(Divider::horizontal())
            .child(list)
            .child(Divider::horizontal())
            .child(
                div()
                    .px(px(12.))
                    .py(px(7.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        Label::new(strings.palette_hint.clone())
                            .size(TextSize::XSmall)
                            .color(TextColor::Muted),
                    )
                    .child(
                        Label::new(count_label)
                            .size(TextSize::XSmall)
                            .color(TextColor::Muted),
                    ),
            );

        let overlay = deferred(
            div()
                .id(id_base)
                .occlude()
                .absolute()
                .inset_0()
                .bg(theme.colors.scrim)
                .flex()
                .items_start()
                .justify_center()
                .pt(px(72.))
                .px(px(16.))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    dismiss_backdrop(window, cx);
                })
                .child(sheet),
        )
        .with_priority(2);

        Some(overlay.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bilingual_best_score_picks_max_without_double_counting() {
        let ja = "ファイル 書き出し";
        let en = Some("File Export Video");
        assert!(best_score("export", ja, en).is_some());
        assert!(best_score("書き出し", ja, en).is_some());
        assert!(best_score("file vid", ja, en).is_some());
        assert_eq!(best_score("zzz", ja, en), None);

        // Matching both English and Japanese must not sum the two scores.
        let both = best_score("export", "File Export", Some("File Export")).unwrap();
        let single = match_score("export", "File Export").unwrap();
        assert_eq!(both, single);
    }

    #[test]
    fn filter_entries_ranks_tighter_and_word_start_matches_higher() {
        let entries = vec![
            PaletteEntry::new(0, "Timeline", "Zoom Out"),
            PaletteEntry::new(1, "File", "Save Project"),
            PaletteEntry::new(2, "File", "Save"),
        ];
        let matched = filter_entries(&entries, "save");
        assert_eq!(matched, vec![2, 1]);
    }

    #[test]
    fn visible_window_centers_around_selection_and_clamps() {
        assert_eq!(visible_window(0, 20, 9), 0..9);
        assert_eq!(visible_window(10, 20, 9), 6..15);
        assert_eq!(visible_window(19, 20, 9), 11..20);
        assert_eq!(visible_window(2, 5, 9), 0..5);
        assert_eq!(visible_window(0, 0, 9), 0..0);
    }

    #[test]
    fn step_selection_wraps_both_directions() {
        assert_eq!(step_selection(0, 4, -1), 3);
        assert_eq!(step_selection(3, 4, 1), 0);
        assert_eq!(step_selection(1, 4, 1), 2);
        assert_eq!(step_selection(0, 0, 1), 0);
    }
}
