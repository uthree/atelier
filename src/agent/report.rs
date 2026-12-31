//! Structured production reports for AI-generated artifacts: substitutions, unmet requests and
//! retried tool failures surfaced transparently on the card of what the agent made.

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::display::Tone;
use crate::focus::selector;
use crate::icon::{Icon, IconName};
use crate::selectable::{LINE_SEPARATOR, SelectableText, SelectionScope};
use crate::strings::ActiveStrings;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

/// Whether a reported discrepancy was substituted with an approximation or left unmet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunIssueKind {
    /// The request was approximated or substituted with something else.
    Substituted,
    /// The request could not be satisfied.
    Unmet,
}

/// One substitution or unmet request recorded during an AI generation run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunIssue {
    /// Whether this was a substitution or an unmet request.
    pub kind: RunIssueKind,
    /// What the user or plan asked for.
    pub requested: SharedString,
    /// What was produced instead.
    pub actual: SharedString,
    /// Why the change or omission happened.
    pub reason: SharedString,
}

impl RunIssue {
    /// A request that could not be met (drawn in the danger colour with an alert mark).
    pub fn unmet(
        requested: impl Into<SharedString>,
        actual: impl Into<SharedString>,
        reason: impl Into<SharedString>,
    ) -> Self {
        Self {
            kind: RunIssueKind::Unmet,
            requested: requested.into(),
            actual: actual.into(),
            reason: reason.into(),
        }
    }

    /// A request approximated or substituted with another asset or choice.
    pub fn substituted(
        requested: impl Into<SharedString>,
        actual: impl Into<SharedString>,
        reason: impl Into<SharedString>,
    ) -> Self {
        Self {
            kind: RunIssueKind::Substituted,
            requested: requested.into(),
            actual: actual.into(),
            reason: reason.into(),
        }
    }
}

/// A compact production report on a generated card listing substitutions, unmet requests and
/// failed tool counts so caveats stay visible instead of being buried in the transcript.
///
/// Renders nothing when both issues and failed tools are empty.
///
/// ```ignore
/// RunReport::new(("report", index))
///     .issue(RunIssue::substituted("Solo violin", "String ensemble", "No solo voice installed"))
///     .failed_tool("search_instruments", 2)
/// ```
#[derive(IntoElement)]
pub struct RunReport {
    id: ElementId,
    title: Option<SharedString>,
    issues: Vec<RunIssue>,
    failed_tools: Vec<(SharedString, usize)>,
}

impl RunReport {
    /// An empty report; add issues or failed tools to display it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: None,
            issues: Vec::new(),
            failed_tools: Vec::new(),
        }
    }

    /// Override the heading; defaults to [`crate::Strings::production_report`].
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Appends one substitution or unmet request.
    pub fn issue(mut self, issue: RunIssue) -> Self {
        self.issues.push(issue);
        self
    }

    /// Appends several issues.
    pub fn issues(mut self, issues: impl IntoIterator<Item = RunIssue>) -> Self {
        self.issues.extend(issues);
        self
    }

    /// Records a tool that failed `count` times during the run (ignored when `count == 0`).
    pub fn failed_tool(mut self, name: impl Into<SharedString>, count: usize) -> Self {
        if count > 0 {
            self.failed_tools.push((name.into(), count));
        }
        self
    }

    /// Records several failed tool counts.
    pub fn failed_tools(
        mut self,
        tools: impl IntoIterator<Item = (impl Into<SharedString>, usize)>,
    ) -> Self {
        for (name, count) in tools {
            self = self.failed_tool(name, count);
        }
        self
    }

    /// Whether there is nothing to report.
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty() && self.failed_tools.is_empty()
    }
}

/// Formats `failed_tools` as `"search_instruments ×2, render ×1"`.
pub fn format_failed_tools(tools: &[(SharedString, usize)]) -> String {
    tools
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(name, count)| format!("{name} ×{count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl RenderOnce for RunReport {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.is_empty() {
            return div().into_any_element();
        }
        let theme = cx.theme();
        let strings = cx.strings();
        let has_unmet = self
            .issues
            .iter()
            .any(|issue| issue.kind == RunIssueKind::Unmet);
        let tone = if has_unmet {
            Tone::Danger
        } else {
            Tone::Warning
        };
        let (accent_color, wash) = tone.colors(theme);
        let title = self
            .title
            .unwrap_or_else(|| strings.production_report.clone());
        let id = self.id.clone();

        let issue_rows = self.issues.into_iter().enumerate().map(|(index, issue)| {
            let (tag, color, text_color, icon_name) = match issue.kind {
                RunIssueKind::Unmet => (
                    strings.unmet_request.as_ref(),
                    theme.colors.danger,
                    TextColor::Danger,
                    IconName::Alert,
                ),
                RunIssueKind::Substituted => (
                    strings.substitution.as_ref(),
                    theme.colors.text_muted,
                    TextColor::Muted,
                    IconName::Info,
                ),
            };
            let line = format!(
                "{tag} · {} → {} ({})",
                issue.requested, issue.actual, issue.reason
            );
            div()
                .flex()
                .items_start()
                .gap(theme.spacing.xs)
                .min_w_0()
                .child(Icon::new(icon_name).size(px(12.)).color(color))
                .child(
                    div().flex_1().min_w_0().child(
                        SelectableText::new(
                            ElementId::NamedChild(
                                std::sync::Arc::new(id.clone()),
                                format!("issue-{index}").into(),
                            ),
                            line,
                        )
                        .size(TextSize::XSmall)
                        .color(text_color)
                        .separator(LINE_SEPARATOR),
                    ),
                )
        });

        let failed_summary = (!self.failed_tools.is_empty()).then(|| {
            let summary = format!(
                "{} · {}",
                strings.failed_tools,
                format_failed_tools(&self.failed_tools)
            );
            Label::new(summary)
                .size(TextSize::XSmall)
                .color(TextColor::Muted)
        });

        selector(div().id(self.id.clone()), &self.id)
            .flex()
            .flex_col()
            .gap(theme.spacing.xs)
            .p(theme.spacing.sm)
            .rounded(theme.shape.radius_sm)
            .bg(wash)
            .border_1()
            .border_color(accent_color.opacity(0.28))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.xs)
                    .child(
                        Icon::new(if has_unmet {
                            IconName::Alert
                        } else {
                            IconName::Info
                        })
                        .size(px(12.))
                        .color(accent_color),
                    )
                    .child(
                        Label::new(title)
                            .size(TextSize::XSmall)
                            .weight(theme.typography.label_weight)
                            .color(if has_unmet {
                                TextColor::Danger
                            } else {
                                TextColor::Default
                            }),
                    ),
            )
            .child(
                SelectionScope::new((self.id, "scope")).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme.spacing.xxs)
                        .children(issue_rows),
                ),
            )
            .when_some(failed_summary, |panel, line| panel.child(line))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_failed_tool_counts_and_skips_zeros() {
        let formatted = format_failed_tools(&[
            ("search_instruments".into(), 2),
            ("noop".into(), 0),
            ("render".into(), 1),
        ]);
        assert_eq!(formatted, "search_instruments ×2, render ×1");
    }

    #[test]
    fn empty_report_stays_empty() {
        let report = RunReport::new("r").failed_tool("render", 0);
        assert!(report.is_empty());
        let populated = report.issue(RunIssue::unmet("Lead", "Guide", "Missing voice"));
        assert!(!populated.is_empty());
    }
}
