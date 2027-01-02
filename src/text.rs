//! Text styles. A label names a role — its size and colour — instead of a font size.

use gpui::{
    App, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    div,
};

use crate::theme::{ActiveTheme, Theme};

/// A step on the type scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextSize {
    /// Captions, badges, keyboard hints.
    XSmall,
    /// Secondary labels and dense rows.
    Small,
    /// Body text and control labels.
    #[default]
    Medium,
    /// Section headings.
    Large,
    /// Panel and sheet titles.
    XLarge,
    /// Big numbers: tempo, timecode, counters.
    Display,
}

impl TextSize {
    /// The size in pixels under `theme`.
    pub fn pixels(self, theme: &Theme) -> gpui::Pixels {
        let typography = &theme.typography;
        match self {
            Self::XSmall => typography.size_xs,
            Self::Small => typography.size_sm,
            Self::Medium => typography.size_md,
            Self::Large => typography.size_lg,
            Self::XLarge => typography.size_xl,
            Self::Display => typography.size_display,
        }
    }
}

/// A semantic text colour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TextColor {
    /// Primary text.
    #[default]
    Default,
    /// Secondary text.
    Muted,
    /// Text that should recede.
    Faint,
    /// Accent-coloured, readable text.
    Accent,
    /// The AI's identity colour.
    Agent,
    /// Success.
    Success,
    /// Warning.
    Warning,
    /// Danger.
    Danger,
    /// Disabled.
    Disabled,
    /// An explicit colour.
    Custom(Hsla),
}

impl TextColor {
    /// The colour under `theme`.
    pub fn resolve(self, theme: &Theme) -> Hsla {
        let colors = &theme.colors;
        match self {
            Self::Default => colors.text,
            Self::Muted => colors.text_muted,
            Self::Faint => colors.text_faint,
            Self::Accent => colors.accent_text,
            Self::Agent => colors.agent,
            Self::Success => colors.success,
            Self::Warning => colors.warning,
            Self::Danger => colors.danger,
            Self::Disabled => colors.text_disabled,
            Self::Custom(color) => color,
        }
    }
}

/// How heavy a label is set.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Weight {
    Normal,
    /// The theme's heading weight, which differs between directions.
    Heading,
    Explicit(FontWeight),
}

/// A run of interface text.
#[derive(IntoElement)]
pub struct Label {
    text: SharedString,
    size: TextSize,
    color: TextColor,
    weight: Weight,
    mono: bool,
    truncate: bool,
}

impl Label {
    /// Body text in the default colour.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            size: TextSize::default(),
            color: TextColor::default(),
            weight: Weight::Normal,
            mono: false,
            truncate: false,
        }
    }

    /// A heading: large, in the theme's heading weight.
    pub fn heading(text: impl Into<SharedString>) -> Self {
        Self::new(text).size(TextSize::Large).heading_weight()
    }

    /// A small caption, for section titles in sidebars and inspectors: a step under body text,
    /// muted, in sentence case as written. It is never set in capitals with wide tracking; the
    /// size and colour step alone set it apart from the rows under it.
    pub fn caption(text: impl Into<SharedString>) -> Self {
        Self::new(text)
            .size(TextSize::Small)
            .color(TextColor::Muted)
            .weight(FontWeight::MEDIUM)
    }

    /// Step on the type scale.
    pub fn size(mut self, size: TextSize) -> Self {
        self.size = size;
        self
    }

    /// Semantic colour.
    pub fn color(mut self, color: TextColor) -> Self {
        self.color = color;
        self
    }

    /// Explicit weight.
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Weight::Explicit(weight);
        self
    }

    /// The theme's heading weight.
    pub fn heading_weight(mut self) -> Self {
        self.weight = Weight::Heading;
        self
    }

    /// Set in the monospaced font, for values, code and timecode.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// Cut with an ellipsis instead of wrapping.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }
}

impl RenderOnce for Label {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let weight = match self.weight {
            Weight::Normal => FontWeight::NORMAL,
            Weight::Heading => theme.typography.heading_weight,
            Weight::Explicit(weight) => weight,
        };
        let text = self.text;
        // The interface font, with its fallbacks, is inherited from the window root; only the
        // monospaced face has to be named here.
        let mut element = div();
        if self.mono {
            element = element.font(theme.typography.mono.clone());
        }
        let mut element = element
            .text_size(self.size.pixels(theme))
            .text_color(self.color.resolve(theme))
            .font_weight(weight)
            .child(text);
        if self.truncate {
            element = element.truncate();
        }
        element
    }
}

/// Truncates `text` to at most `max_chars` Unicode scalar values, appending `…` when truncated.
///
/// Safe on multi-byte UTF-8 / CJK strings (never splits inside a UTF-8 codepoint).
pub fn truncate_chars(text: &str, max_chars: usize) -> std::borrow::Cow<'_, str> {
    if max_chars == 0 {
        return std::borrow::Cow::Borrowed("");
    }
    let mut iter = text.char_indices();
    if let Some((byte_idx, _)) = iter.nth(max_chars) {
        let cut = text[..byte_idx]
            .char_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0);
        let mut out = String::with_capacity(cut + 3);
        out.push_str(&text[..cut]);
        out.push('…');
        std::borrow::Cow::Owned(out)
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_chars_preserves_utf8_boundaries() {
        assert_eq!(truncate_chars("hello", 10), "hello");
        assert_eq!(truncate_chars("日本語テキスト", 5), "日本語テ…");
        assert_eq!(truncate_chars("日本語", 3), "日本語");
        assert_eq!(truncate_chars("abc", 0), "");
    }
}
