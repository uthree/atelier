//! What a run took: its time, wall-clock breakdown, tool durations and tokens, on the card of
//! what it made.

use std::time::Duration;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use super::activity::{format_count, format_elapsed};
use crate::strings::ActiveStrings;
use crate::theme::ActiveTheme;

/// Wall-clock time split into model/backend wait, tool execution (parallel calls counted once),
/// and remaining host work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimingBreakdown {
    /// Time spent waiting on the model or provider backend.
    pub model: Duration,
    /// Wall-clock time spent running tools.
    pub tools: Duration,
    /// Remaining host/coordination time.
    pub other: Duration,
}

impl TimingBreakdown {
    /// Creates a breakdown from explicit durations.
    pub fn new(model: Duration, tools: Duration, other: Duration) -> Self {
        Self {
            model,
            tools,
            other,
        }
    }

    /// Creates a breakdown from total elapsed wall-clock time plus `model` and `tools`, deriving
    /// `other` as the saturating remainder.
    pub fn from_total(total: Duration, model: Duration, tools: Duration) -> Self {
        let other = total.saturating_sub(model.saturating_add(tools));
        Self {
            model,
            tools,
            other,
        }
    }

    /// Total duration across all three buckets.
    pub fn total(self) -> Duration {
        self.model
            .saturating_add(self.tools)
            .saturating_add(self.other)
    }

    /// Rounded whole-percent share `(model, tools, other)` of [`TimingBreakdown::total`].
    pub fn shares(self) -> [u8; 3] {
        let total = self.total().as_secs_f64();
        if total <= 0. {
            return [0, 0, 0];
        }
        let pct = |d: Duration| ((d.as_secs_f64() * 100. / total).round().clamp(0., 100.)) as u8;
        [pct(self.model), pct(self.tools), pct(self.other)]
    }
}

/// Cumulative time spent in one named tool across a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolTiming {
    /// Tool name as reported by the agent.
    pub name: SharedString,
    /// How many times the tool ran.
    pub calls: usize,
    /// Cumulative duration across all invocations of this tool.
    pub elapsed: Duration,
}

impl ToolTiming {
    /// One tool timing entry.
    pub fn new(name: impl Into<SharedString>, calls: usize, elapsed: Duration) -> Self {
        Self {
            name: name.into(),
            calls,
            elapsed,
        }
    }
}

/// Formats a compact timing duration for breakdowns and tool summaries (`"420ms"`, `"12.4s"`,
/// `"1:24"`).
pub fn format_timing(duration: Duration) -> String {
    let ms = duration.as_millis();
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", duration.as_secs_f64())
    } else {
        format_elapsed(duration)
    }
}

/// What a run cost, as a quiet line on the card of what it made: "1:24 · 14k tok". While the run
/// goes on, pass the time so far each frame (it reads in the text colour then, the faint one
/// once it is done). The tooltip splits the tokens into what went in and what came out, and
/// optionally appends the top tool durations sorted longest-first.
///
/// ```ignore
/// RunCost::new(("take-cost", index), take.elapsed())
///     .running(take.is_generating())
///     .tokens(take.input_tokens, take.output_tokens)
///     .breakdown(TimingBreakdown::from_total(take.elapsed(), model_wait, tools_wait))
/// ```
#[derive(IntoElement)]
pub struct RunCost {
    id: ElementId,
    elapsed: Duration,
    running: bool,
    tokens: Option<(u64, u64)>,
    breakdown: Option<TimingBreakdown>,
    tool_timings: Vec<ToolTiming>,
}

impl RunCost {
    /// A run that has taken `elapsed`.
    pub fn new(id: impl Into<ElementId>, elapsed: Duration) -> Self {
        Self {
            id: id.into(),
            elapsed,
            running: false,
            tokens: None,
            breakdown: None,
            tool_timings: Vec::new(),
        }
    }

    /// Whether the run is still going, so the time is still counting.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// The tokens it read and wrote.
    pub fn tokens(mut self, input: u64, output: u64) -> Self {
        self.tokens = Some((input, output));
        self
    }

    /// Wall-clock breakdown into model wait, tools, and other host work. Drawn as a compact
    /// muted line beneath the headline when non-zero.
    pub fn breakdown(mut self, breakdown: TimingBreakdown) -> Self {
        self.breakdown = Some(breakdown);
        self
    }

    /// Cumulative durations per tool; sorted longest-first and surfaced in the tooltip so slow
    /// tools stand out immediately.
    pub fn tool_timings(mut self, timings: impl IntoIterator<Item = ToolTiming>) -> Self {
        self.tool_timings.extend(timings);
        self
    }
}

/// "12,034": a count with its thousands apart, for a tooltip that has room for the exact figure.
pub fn format_exact(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

impl RenderOnce for RunCost {
    fn render(mut self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let strings = cx.strings();
        let mut text = format_elapsed(self.elapsed);
        if let Some((input, output)) = self.tokens {
            text.push_str(&format!(" · {} tok", format_count(input + output)));
        }

        let mut tooltip_lines = Vec::new();
        if let Some((input, output)) = self.tokens {
            tooltip_lines.push(
                strings
                    .tokens_in_out
                    .replacen("{}", &format_exact(input), 1)
                    .replacen("{}", &format_exact(output), 1),
            );
        }
        if !self.tool_timings.is_empty() {
            self.tool_timings
                .sort_by_key(|entry| std::cmp::Reverse(entry.elapsed));
            for entry in self.tool_timings.iter().take(6) {
                tooltip_lines.push(format!(
                    "{} ×{} · {}",
                    entry.name,
                    entry.calls,
                    format_timing(entry.elapsed)
                ));
            }
        }
        let tooltip: Option<SharedString> =
            (!tooltip_lines.is_empty()).then(|| tooltip_lines.join("\n").into());

        let breakdown_line = self
            .breakdown
            .filter(|breakdown| !breakdown.total().is_zero())
            .map(|breakdown| {
                let shares = breakdown.shares();
                let durations = [breakdown.model, breakdown.tools, breakdown.other];
                let parts: Vec<String> = (0..3)
                    .map(|index| {
                        format!(
                            "{} {} ({}%)",
                            strings.timing_breakdown[index],
                            format_timing(durations[index]),
                            shares[index]
                        )
                    })
                    .collect();
                div()
                    .flex()
                    .flex_wrap()
                    .gap(theme.spacing.xs)
                    .text_color(theme.colors.text_faint)
                    .child(parts.join(" · "))
            });

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .flex_none()
            .gap(theme.spacing.xxs)
            .font(theme.typography.mono.clone())
            .text_size(theme.typography.size_xs)
            .text_color(if self.running {
                theme.colors.text_muted
            } else {
                theme.colors.text_faint
            })
            .child(text)
            .children(breakdown_line)
            .when_some(tooltip, |line, tooltip| {
                line.tooltip(move |window, cx| {
                    crate::Tooltip::new(tooltip.clone()).build(window, cx)
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_counts_keep_their_thousands_apart() {
        assert_eq!(format_exact(0), "0");
        assert_eq!(format_exact(999), "999");
        assert_eq!(format_exact(12_034), "12,034");
        assert_eq!(format_exact(1_234_567), "1,234,567");
    }

    #[test]
    fn timing_breakdown_derives_other_and_shares() {
        let breakdown = TimingBreakdown::from_total(
            Duration::from_secs(30),
            Duration::from_secs(18),
            Duration::from_secs(9),
        );
        assert_eq!(breakdown.other, Duration::from_secs(3));
        assert_eq!(breakdown.shares(), [60, 30, 10]);
        assert_eq!(TimingBreakdown::default().shares(), [0, 0, 0]);
    }

    #[test]
    fn format_timing_picks_readable_units() {
        assert_eq!(format_timing(Duration::from_millis(420)), "420ms");
        assert_eq!(format_timing(Duration::from_millis(12_400)), "12.4s");
        assert_eq!(format_timing(Duration::from_secs(84)), "1:24");
    }
}
