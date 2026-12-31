//! Version history: the document's past, listed so a person can look at what changed and go back.
//!
//! Undo answers "what did I just do"; a history answers "what was it like before": before the
//! agent's request, at yesterday's save, at the version somebody named. Both kinds of past go in
//! one [`VersionList`], because a person does not think of them as two systems: the edits an Undo
//! walked back from first, as they are the newest, then the versions, newest first.
//!
//! Choosing a version opens its row on what has changed since and its actions. When restoring is
//! itself an edit that Undo takes back, it needs no confirmation: a dialog guards a step that is
//! final, and this one is not.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::focus::focusable;
use crate::icon::IconName;
use crate::layout::EmptyState;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// One version, or one walked-back run of edits, in a [`VersionList`].
#[derive(IntoElement)]
pub struct VersionRow {
    id: ElementId,
    title: SharedString,
    when: Option<SharedString>,
    detail: Option<SharedString>,
    note: Option<SharedString>,
    selected: bool,
    changes_title: Option<SharedString>,
    changes: Vec<(SharedString, bool)>,
    actions: Vec<AnyElement>,
    trailing: Vec<AnyElement>,
    on_select: Option<ClickHandler>,
}

impl VersionRow {
    /// A row named `title`: the name a person gave the version, or why it was kept ("Before
    /// the agent's request", "Saved").
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            when: None,
            detail: None,
            note: None,
            selected: false,
            changes_title: None,
            changes: Vec::new(),
            actions: Vec::new(),
            trailing: Vec::new(),
            on_select: None,
        }
    }

    /// When it was kept, already worded: "2 min ago", "Yesterday 18:04".
    pub fn when(mut self, when: impl Into<SharedString>) -> Self {
        self.when = Some(when.into());
        self
    }

    /// A muted line under the title: who made it and what it holds ("You · 4 tracks, 312 notes").
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The note the person wrote with it, set in quotes.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// The chosen row, opened on its changes and actions.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// What has changed since this version, one line each, under a caption such as "Changes
    /// since". Shown while the row is selected.
    pub fn changes<S: Into<SharedString>>(
        mut self,
        title: impl Into<SharedString>,
        lines: impl IntoIterator<Item = S>,
    ) -> Self {
        self.changes_title = Some(title.into());
        self.changes = lines.into_iter().map(|line| (line.into(), false)).collect();
        self
    }

    /// Why the changes could not be worked out, in the danger colour, in place of them.
    pub fn changes_failed(mut self, error: impl Into<SharedString>) -> Self {
        self.changes = vec![(error.into(), true)];
        self
    }

    /// A button under the changes while the row is selected: "Restore", "Listen". A button
    /// that plays the version in the document's place stays pressed while it does, so pressing it
    /// again is the B of an A/B.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// A control at the row's end, always shown: the Restore of a walked-back run of edits,
    /// which has no changes to look at first.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing.push(element.into_any_element());
        self
    }

    /// Called on a click, Enter or Space on the row: select it, or close it when selected.
    pub fn on_select(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for VersionRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let title_line = div()
            .flex()
            .items_baseline()
            .gap(theme.spacing.sm)
            .min_w_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.typography.size_md)
                    .text_color(colors.text)
                    .child(self.title),
            )
            .children(self.when.map(|when| {
                Label::new(when)
                    .size(TextSize::XSmall)
                    .color(TextColor::Faint)
            }));
        let text = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(title_line)
            .children(self.detail.map(|detail| {
                div()
                    .truncate()
                    .text_size(theme.typography.size_sm)
                    .text_color(colors.text_muted)
                    .child(detail)
            }))
            .children(self.note.map(|note| {
                div()
                    .truncate()
                    .text_size(theme.typography.size_sm)
                    .text_color(colors.text_faint)
                    .child(format!("\u{201c}{note}\u{201d}"))
            }));
        let trailing = (!self.trailing.is_empty()).then(|| {
            div()
                .flex()
                .flex_none()
                .gap(theme.spacing.xs)
                // A press on the row's own button stays with the button.
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(self.trailing)
        });
        let hover = colors.hover;
        let selected = self.selected;
        let mut head = focusable(
            div().id(self.id.clone()),
            &self.id,
            self.on_select.is_none(),
            theme.shape.radius_sm,
            window,
            cx,
        )
        .flex()
        .items_center()
        .gap(theme.spacing.sm)
        .px(theme.spacing.sm)
        .py(px(6.))
        .min_h(theme.density.row)
        .rounded(theme.shape.radius_sm)
        .when(!selected && self.on_select.is_some(), |head| {
            head.hover(move |style| style.bg(hover))
        })
        .child(text)
        .children(trailing);
        if let Some(on_select) = self.on_select {
            head = head
                .cursor_pointer()
                .on_click(move |event, window, cx| on_select(event, window, cx));
        }
        let body =
            (selected && (!self.changes.is_empty() || !self.actions.is_empty())).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.xs)
                    .px(theme.spacing.sm)
                    .pt(theme.spacing.xs)
                    .pb(theme.spacing.sm)
                    .children(self.changes_title.filter(|_| !self.changes.is_empty()).map(
                        |title| {
                            Label::new(title)
                                .size(TextSize::XSmall)
                                .color(TextColor::Muted)
                        },
                    ))
                    .children(self.changes.into_iter().map(|(line, failed)| {
                        Label::new(line).size(TextSize::Small).color(if failed {
                            TextColor::Danger
                        } else {
                            TextColor::Default
                        })
                    }))
                    .when(!self.actions.is_empty(), |body| {
                        body.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(theme.spacing.sm)
                                .pt(theme.spacing.xs)
                                .children(self.actions),
                        )
                    })
            });
        // The chosen row and what it opened on read as one block.
        div()
            .flex()
            .flex_col()
            .rounded(theme.shape.radius_sm)
            .when(selected, |row| row.bg(colors.selected))
            .child(head)
            .children(body)
    }
}

/// The document's past: sections of [`VersionRow`]s under small captions, and a line saying
/// there is no history yet when there is none.
///
/// ```ignore
/// VersionList::new("history")
///     .section("Undone edits", undone_rows)
///     .section("Versions", version_rows)
///     .empty("No versions yet. One is kept at every save and before each agent request.")
/// ```
#[derive(IntoElement)]
pub struct VersionList {
    id: ElementId,
    sections: Vec<(SharedString, Vec<VersionRow>)>,
    empty: Option<SharedString>,
    error: Option<SharedString>,
}

impl VersionList {
    /// An empty history.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            sections: Vec::new(),
            empty: None,
            error: None,
        }
    }

    /// A group of rows under `title`. A section with no rows is left out.
    pub fn section(
        mut self,
        title: impl Into<SharedString>,
        rows: impl IntoIterator<Item = VersionRow>,
    ) -> Self {
        let rows: Vec<VersionRow> = rows.into_iter().collect();
        if !rows.is_empty() {
            self.sections.push((title.into(), rows));
        }
        self
    }

    /// What to say when there is no history at all.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = Some(text.into());
        self
    }

    /// Why the history could not be read, said in the danger colour under what could be.
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }
}

impl RenderOnce for VersionList {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let empty = self.sections.is_empty() && self.error.is_none();
        let mut list = div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(theme.spacing.xs);
        for (title, rows) in self.sections {
            list = list
                .child(
                    div()
                        .px(theme.spacing.sm)
                        .pt(theme.spacing.sm)
                        .pb(px(2.))
                        .child(
                            Label::new(title)
                                .size(TextSize::XSmall)
                                .color(TextColor::Muted),
                        ),
                )
                .children(rows);
        }
        list.children(self.error.map(|error| {
            div().p(theme.spacing.sm).child(
                Label::new(error)
                    .size(TextSize::Small)
                    .color(TextColor::Danger),
            )
        }))
        .when(empty, |list| {
            list.children(
                self.empty
                    .map(|empty| EmptyState::new(IconName::History, empty)),
            )
        })
    }
}
