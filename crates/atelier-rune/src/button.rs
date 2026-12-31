//! Atelier buttons supporting all five Atelier variants (`Primary`, `Secondary`, `Ghost`,
//! `Danger`, `Agent`), latching `selected` state, icon-only square buttons, and touch sizing.

use rune::{Color, Cursor, El, Icon, IntoPressHandler, TextStyle, TxHandler, icon, row, text};
use rune_kit::Kit;

use crate::icons::IconName;
use crate::theme::{ButtonPaint, atelier};

/// Semantic button style in the Atelier design language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    /// Primary call to action (accent fill in Studio/Glass, solid monochrome in Mono).
    Primary,
    /// Standard resting control surface with border (and top-lit bezel under Studio).
    #[default]
    Secondary,
    /// Quiet borderless action that reveals a wash on hover.
    Ghost,
    /// Destructive action in the danger palette.
    Danger,
    /// AI agent action in the agent wash and border.
    Agent,
}

/// Control height tier matching Atelier's `ControlSize`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlSize {
    /// Compact control (`density.control_sm`).
    Small,
    /// Standard control (`density.control_md`).
    #[default]
    Medium,
    /// Prominent control (`density.control_lg`).
    Large,
}

impl ControlSize {
    /// Height in logical points for this size under `k`.
    pub fn height(self, k: &Kit) -> f32 {
        let at = atelier(k);
        let h = match self {
            Self::Small => at.density.control_sm,
            Self::Medium => at.density.control_md,
            Self::Large => at.density.control_lg,
        };
        if at.touch { h.max(44.0) } else { h }
    }

    /// Icon size in logical points.
    pub const fn icon_size(self) -> f32 {
        match self {
            Self::Small => 13.0,
            Self::Medium => 15.0,
            Self::Large => 17.0,
        }
    }
}

/// An Atelier push or latching toggle button built on Rune's `El`.
pub struct Button {
    key: Option<String>,
    label: Option<String>,
    icon_before: Option<&'static Icon>,
    icon_after: Option<&'static Icon>,
    variant: ButtonVariant,
    size: ControlSize,
    selected: bool,
    disabled: bool,
    full_width: bool,
    square: bool,
    tooltip: Option<String>,
    on_press: Option<TxHandler>,
}

impl Button {
    /// A labelled button.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            key: None,
            label: Some(label.into()),
            icon_before: None,
            icon_after: None,
            variant: ButtonVariant::Secondary,
            size: ControlSize::Medium,
            selected: false,
            disabled: false,
            full_width: false,
            square: false,
            tooltip: None,
            on_press: None,
        }
    }

    /// An icon-only square button (defaults to [`ButtonVariant::Ghost`]).
    pub fn icon_only(icon: IconName) -> Self {
        Self {
            key: None,
            label: None,
            icon_before: Some(icon.icon()),
            icon_after: None,
            variant: ButtonVariant::Ghost,
            size: ControlSize::Medium,
            selected: false,
            disabled: false,
            full_width: false,
            square: true,
            tooltip: None,
            on_press: None,
        }
    }

    /// Stable Rune element key (for animations, focus, and headless queries).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the semantic variant.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shorthand for [`ButtonVariant::Primary`].
    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Primary)
    }

    /// Shorthand for [`ButtonVariant::Ghost`].
    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    /// Shorthand for [`ButtonVariant::Danger`].
    pub fn danger(self) -> Self {
        self.variant(ButtonVariant::Danger)
    }

    /// Shorthand for [`ButtonVariant::Agent`].
    pub fn agent(self) -> Self {
        self.variant(ButtonVariant::Agent)
    }

    /// Sets the control size tier.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Leading icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon_before = Some(icon.icon());
        self
    }

    /// Leading raw `rune::Icon`.
    pub fn raw_icon(mut self, icon: &'static Icon) -> Self {
        self.icon_before = Some(icon);
        self
    }

    /// Trailing icon.
    pub fn icon_after(mut self, icon: IconName) -> Self {
        self.icon_after = Some(icon.icon());
        self
    }

    /// Marks the button as latched / selected (like a mute or filter toggle).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Disables pointer and keyboard interaction and dims the button.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Stretches the button to fill its parent's width.
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Tooltip and accessible label for icon-only buttons.
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Installs a press handler (`|s: &mut S|` or `|s: &mut S, tx: &mut Tx|`).
    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_press = Some(handler.into_tx_handler());
        self
    }

    /// Renders this button as a Rune [`El`] styled from `k`.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let height = self.size.height(k);
        let radius = at.control_radius(height);
        let paint: ButtonPaint = if self.selected {
            at.button_selected
        } else {
            match self.variant {
                ButtonVariant::Primary => at.button_primary,
                ButtonVariant::Secondary => at.button_secondary,
                ButtonVariant::Ghost => at.button_ghost,
                ButtonVariant::Danger => at.button_danger,
                ButtonVariant::Agent => at.button_agent,
            }
        };

        let gap = match self.size {
            ControlSize::Small => at.spacing.xs,
            _ => (at.spacing.sm - at.spacing.xxs).max(4.0),
        };
        let font_size = match self.size {
            ControlSize::Small => at.typography.size_sm,
            _ => at.typography.size_md,
        };
        let icon_px = self.size.icon_size();

        let mut el = row()
            .center()
            .gap(gap)
            .h(height)
            .radius(radius)
            .fill(paint.fill)
            .role("button")
            .focusable(!self.disabled);

        if let Some(key) = self.key {
            el = el.key(key);
        }
        if self.square {
            el = el.w(height);
        } else {
            let px = match self.size {
                ControlSize::Small => at.density.control_padding * 0.75,
                ControlSize::Medium => at.density.control_padding,
                ControlSize::Large => at.density.control_padding * 1.4,
            };
            el = el.px(px);
        }
        if self.full_width {
            el = el.w_full();
        }
        if let Some(border) = paint.border {
            el = el.border(at.hairline, border);
        }
        if self.selected {
            el = el.a11y_selected(true);
        }
        if let Some(tip) = &self.tooltip {
            el = el.label(tip.clone()).help(tip.clone());
        } else if let Some(lbl) = &self.label {
            el = el.label(lbl.clone());
        }

        if let Some(ic) = self.icon_before {
            el = el.child(icon(ic, icon_px).color(paint.text));
        }
        if let Some(lbl) = self.label {
            el = el.child(
                text(lbl)
                    .font(TextStyle::new(font_size, at.typography.label_weight))
                    .color(paint.text),
            );
        }
        if let Some(ic) = self.icon_after {
            el = el.child(icon(ic, (icon_px - 2.0).max(10.0)).color(paint.text.alpha(0.75)));
        }

        if self.disabled {
            el = el.opacity(0.45).aria_disabled(true);
        } else {
            el = el
                .cursor(Cursor::Pointer)
                .hover_fill(paint.hover)
                .press_fill(paint.pressed)
                .press_scale(0.98)
                .motion(k.motion.control);
            if let Some(handler) = self.on_press {
                el = el.on_press(handler);
            }
        }

        // Studio raised controls carry a subtle drop shadow.
        if matches!(self.variant, ButtonVariant::Secondary)
            && !self.selected
            && at.bezel_controls
            && !self.disabled
        {
            el = crate::theme::apply_shadows(el, &k.elevation.raised);
        }

        // Ensure transparent fill is never optimized away for hit-testing.
        if paint.fill == Color::TRANSPARENT {
            el = el.fill(Color::TRANSPARENT);
        }

        el
    }
}
