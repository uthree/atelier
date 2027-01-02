//! Buttons: the one primary action, everything else, and icon-only tools.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Action, AnyView, App, ClickEvent, ClipboardItem, ElementId, FocusHandle, Hsla,
    InteractiveElement, IntoElement, KeyBinding, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, linear_color_stop, linear_gradient, px,
};

use crate::focus::focusable_with;
use crate::icon::{Icon, IconName, IconSource};
use crate::overlay::Tooltip;
use crate::preferences::keystroke_label;
use crate::strings::ActiveStrings;
use crate::theme::{ActiveTheme, PrimaryStyle, Theme, mix};

/// What a button means, which decides how loudly it is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The one action a group exists for. Accent- or solid-filled, per [`PrimaryStyle`].
    Primary,
    /// An ordinary action: a raised, bordered control.
    #[default]
    Secondary,
    /// A quiet action that only shows its fill under the pointer. Toolbars use these.
    Ghost,
    /// An action that destroys work.
    Danger,
    /// An action that hands work to the AI. Carries the agent colour.
    Agent,
}

/// Control height, from [`crate::Density`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    /// Inline toolbars and table cells.
    Small,
    /// The default.
    #[default]
    Medium,
    /// Calls to action.
    Large,
}

impl ControlSize {
    /// Height under `theme`.
    pub fn height(self, theme: &Theme) -> gpui::Pixels {
        match self {
            Self::Small => theme.density.control_sm,
            Self::Medium => theme.density.control_md,
            Self::Large => theme.density.control_lg,
        }
    }

    fn icon(self) -> gpui::Pixels {
        match self {
            Self::Small => px(13.),
            Self::Medium => px(15.),
            Self::Large => px(17.),
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// The keys a button's tooltip names.
enum Shortcut {
    /// Written by the application.
    Text(SharedString),
    /// Looked up in the keymap when the tooltip opens.
    Action(Rc<dyn Action>),
}

impl Shortcut {
    /// The keys as the platform writes them, or `None` when there are none.
    fn label(&self, window: &Window) -> Option<SharedString> {
        match self {
            Self::Text(text) => Some(text.clone()).filter(|text| !text.is_empty()),
            Self::Action(action) => window
                .highest_precedence_binding_for_action(action.as_ref())
                .map(|binding| binding_label(&binding)),
        }
    }
}

/// A key binding as the platform writes it in menus and tooltips: "⌘⇧S" on macOS,
/// "Ctrl+Shift+S" elsewhere, a sequence with spaces between its keys.
pub fn binding_label(binding: &KeyBinding) -> SharedString {
    binding
        .keystrokes()
        .iter()
        .map(|keystroke| keystroke_label(keystroke.inner()).to_string())
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

/// A push button, optionally latching (`selected`) like a mute or solo switch.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<IconSource>,
    icon_after: Option<IconSource>,
    variant: ButtonVariant,
    size: ControlSize,
    selected: bool,
    tint: Option<Hsla>,
    disabled: bool,
    full_width: bool,
    truncate: bool,
    square: bool,
    radius: Option<gpui::Pixels>,
    tooltip: Option<SharedString>,
    shortcut: Option<Shortcut>,
    focus: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
}

impl Button {
    /// A labelled button.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            label: Some(label.into()),
            ..Self::bare(id)
        }
    }

    /// An icon-only button. Give it a [`Button::tooltip`]: an icon alone does not say what it does.
    pub fn icon_only(id: impl Into<ElementId>, icon: impl Into<IconSource>) -> Self {
        Self {
            icon: Some(icon.into()),
            square: true,
            variant: ButtonVariant::Ghost,
            ..Self::bare(id)
        }
    }

    fn bare(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
            icon_after: None,
            variant: ButtonVariant::default(),
            size: ControlSize::default(),
            selected: false,
            tint: None,
            disabled: false,
            full_width: false,
            truncate: false,
            square: false,
            radius: None,
            tooltip: None,
            shortcut: None,
            focus: None,
            on_click: None,
        }
    }

    /// Track keyboard focus with `handle` instead of a handle of the button's own, so the
    /// application can move focus to it: for example back to the button that opened a popover
    /// once Escape closes it, with `window.focus(&handle, cx)`. The button makes it a tab stop.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }

    /// What the button means.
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

    /// Control height.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Leading icon.
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Trailing icon, usually a chevron on a menu button.
    pub fn icon_after(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon_after = Some(icon.into());
        self
    }

    /// Latched on. Draws the selected fill, or [`Button::tint`] if one is given.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The colour a latched button fills with: yellow for solo, blue for mute, red for arm.
    pub fn tint(mut self, tint: Hsla) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Corner radius, in place of the theme's control radius. Use it when the button sits in a
    /// corner of a surface and must follow that corner: pass
    /// `Theme::concentric(surface_radius, inset)`, as the composer's Send button does.
    pub fn radius(mut self, radius: gpui::Pixels) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Greyed out, unclickable, and out of the Tab order.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Stretch to the container's width.
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Constrain the button to its container width, ellipsize long labels, and automatically show
    /// the full label as a tooltip when no explicit tooltip was set.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }

    /// Hover text.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// The keys that do the same, faint after the tooltip's words, already written for the
    /// platform ("⌘R", "Ctrl+R"). A labelled button without a [`Button::tooltip`] shows its
    /// label there. Empty shows none, so a command with no key needs no branch.
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(Shortcut::Text(keys.into()));
        self
    }

    /// The keys bound to `action`, looked up in the keymap each time the tooltip opens, so a
    /// shortcut the person rebinds shows as they bound it. A binding scoped to a key context
    /// shows while focus is inside that context; an unbound action shows no keys.
    pub fn shortcut_for(mut self, action: &dyn Action) -> Self {
        self.shortcut = Some(Shortcut::Action(Rc::from(action.boxed_clone())));
        self
    }

    /// Called when the button is clicked.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

/// Fill, hover fill, text colour and border of one button state.
pub(crate) struct Paint {
    pub(crate) fill: Hsla,
    pub(crate) hover: Hsla,
    pub(crate) text: Hsla,
    pub(crate) border: Option<Hsla>,
}

pub(crate) fn paint(
    theme: &Theme,
    variant: ButtonVariant,
    selected: bool,
    tint: Option<Hsla>,
) -> Paint {
    let colors = &theme.colors;
    let tone = if theme.appearance.is_dark() {
        gpui::white()
    } else {
        gpui::black()
    };
    let filled = |fill: Hsla| Paint {
        fill,
        hover: mix(fill, tone, 0.1),
        text: theme.text_on(fill),
        border: None,
    };
    if selected {
        return match tint {
            Some(tint) => filled(tint),
            None => Paint {
                fill: colors.selected,
                hover: mix(colors.selected, tone, 0.06),
                text: colors.accent_text,
                border: Some(colors.border),
            },
        };
    }
    match variant {
        ButtonVariant::Primary => match theme.primary_style {
            PrimaryStyle::Accent => Paint {
                text: colors.on_accent,
                hover: colors.accent_hover,
                ..filled(colors.accent)
            },
            PrimaryStyle::Solid => Paint {
                text: colors.on_solid,
                ..filled(colors.solid)
            },
        },
        ButtonVariant::Danger => filled(colors.danger),
        ButtonVariant::Agent => Paint {
            fill: colors.agent_wash,
            hover: colors.agent.opacity(0.24),
            text: colors.agent,
            border: Some(colors.agent.opacity(0.35)),
        },
        ButtonVariant::Secondary => Paint {
            fill: colors.control,
            hover: mix(colors.control, tone, 0.06),
            text: colors.text,
            border: Some(colors.border_strong),
        },
        ButtonVariant::Ghost => Paint {
            fill: gpui::transparent_black(),
            hover: colors.hover,
            text: colors.text_muted,
            border: None,
        },
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let height = self.size.height(theme);
        let id = self.id;
        let paint = paint(theme, self.variant, self.selected, self.tint);
        let raised = matches!(self.variant, ButtonVariant::Secondary) && !self.selected;

        let mut button = focusable_with(
            div().id(id.clone()),
            &id,
            self.disabled,
            self.radius.unwrap_or(theme.control_radius(height)),
            self.focus.as_ref(),
            window,
            cx,
        )
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(match self.size {
            ControlSize::Small => theme.spacing.xs,
            _ => theme.spacing.sm - theme.spacing.xxs,
        })
        .h(height)
        .rounded(self.radius.unwrap_or(theme.control_radius(height)))
        .text_size(match self.size {
            ControlSize::Small => theme.typography.size_sm,
            _ => theme.typography.size_md,
        })
        .font_weight(theme.typography.label_weight)
        .text_color(paint.text)
        .whitespace_nowrap();

        button = if self.square {
            button.w(height)
        } else {
            button.px(match self.size {
                ControlSize::Small => theme.density.control_padding * 0.75,
                ControlSize::Medium => theme.density.control_padding,
                ControlSize::Large => theme.density.control_padding * 1.4,
            })
        };
        if self.full_width {
            button = button.w_full();
        }
        if self.truncate {
            button = button.max_w_full().min_w_0();
        }

        // Studio draws raised controls with a top-lit gradient, the way Logic's buttons catch
        // the light; the flatter directions use the plain fill.
        let bezel = raised && theme.shape.bezel_controls;
        button = if bezel && !self.disabled {
            let top = mix(
                paint.fill,
                gpui::white(),
                if theme.appearance.is_dark() {
                    0.05
                } else {
                    0.5
                },
            );
            button.bg(linear_gradient(
                180.,
                linear_color_stop(top, 0.),
                linear_color_stop(paint.fill, 1.),
            ))
        } else {
            button.bg(paint.fill)
        };
        if let Some(border) = paint.border {
            button = button.border_1().border_color(border);
        }
        // Only the bezelled direction lifts its controls; elsewhere a hairline is enough.
        if bezel {
            button = button.shadow(theme.elevation.low.clone());
        }

        if let Some(icon) = self.icon {
            button = button.child(Icon::new(icon).size(self.size.icon()).color(paint.text));
        }
        if let Some(label) = self.label.clone() {
            if self.truncate {
                button = button.child(div().min_w_0().truncate().child(label));
            } else {
                button = button.child(label);
            }
        }
        if let Some(icon) = self.icon_after {
            button = button.child(
                Icon::new(icon)
                    .size(self.size.icon() - px(2.))
                    .color(paint.text.opacity(0.7)),
            );
        }

        if self.disabled {
            return button.opacity(0.45);
        }
        let hover = paint.hover;
        let pressed = mix(hover, paint.text, 0.08);
        button = button
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(pressed));
        let words = self
            .tooltip
            .or_else(|| self.shortcut.as_ref().and(self.label.clone()))
            .or_else(|| self.truncate.then(|| self.label.clone()).flatten());
        if let Some(words) = words {
            let shortcut = self.shortcut;
            button = button.tooltip(move |window, cx| -> AnyView {
                let mut tooltip = Tooltip::new(words.clone());
                if let Some(keys) = shortcut.as_ref().and_then(|keys| keys.label(window)) {
                    tooltip = tooltip.shortcut(keys);
                }
                tooltip.build(window, cx)
            });
        }
        if let Some(handler) = self.on_click {
            button = button.on_click(handler);
        }
        button
    }
}

/// How long [`CopyButton`] says it copied before it turns back.
const COPIED_FOR: Duration = Duration::from_millis(1600);

/// What a [`CopyButton`] remembers: whether it just copied, and which press that was.
#[derive(Default)]
struct Copied {
    shown: bool,
    press: u64,
}

/// A button that copies `text` to the clipboard and says so: its icon turns to a check and,
/// with a label, the label reads "Copied" for a moment while the old label moves to the
/// tooltip. Every copy in the interface uses it, so they all answer the same way —
/// [`crate::agent::CodeBlock::copyable`], message footers, candidate cards.
#[derive(IntoElement)]
pub struct CopyButton {
    id: ElementId,
    text: SharedString,
    label: Option<SharedString>,
    copied: Option<SharedString>,
    tooltip: Option<SharedString>,
    size: ControlSize,
}

impl CopyButton {
    /// An icon-only Copy button, as message footers and code blocks carry.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            label: None,
            copied: None,
            tooltip: None,
            size: ControlSize::Small,
        }
    }

    /// Show a label, such as "Copy title", which reads "Copied" for a moment after a press.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// What it says once it has copied; [`crate::Strings::copied`] by default.
    pub fn copied_label(mut self, copied: impl Into<SharedString>) -> Self {
        self.copied = Some(copied.into());
        self
    }

    /// The tooltip of an icon-only button; [`crate::Strings::copy`] by default.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Control height; small by default.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "copied".into()),
            cx,
            |_, _| Copied::default(),
        );
        let shown = state.read(cx).shown;
        let copied = self.copied.unwrap_or_else(|| cx.strings().copied.clone());
        let icon = if shown {
            IconName::Check
        } else {
            IconName::Copy
        };
        let button = match (&self.label, shown) {
            (Some(_), true) => Button::new(self.id, copied.clone()).icon(icon),
            (Some(label), false) => Button::new(self.id, label.clone()).icon(icon),
            (None, _) => Button::icon_only(self.id, icon),
        };
        let tooltip = match (self.label, shown) {
            (Some(label), true) => label,
            (Some(label), false) => label,
            (None, true) => copied,
            (None, false) => self.tooltip.unwrap_or_else(|| cx.strings().copy.clone()),
        };
        let text = self.text;
        button
            .ghost()
            .size(self.size)
            .tooltip(tooltip)
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                let press = state.update(cx, |copied, cx| {
                    copied.shown = true;
                    copied.press += 1;
                    cx.notify();
                    copied.press
                });
                let state = state.clone();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(COPIED_FOR).await;
                    state.update(cx, |copied, cx| {
                        // A later press keeps it showing for its own full moment.
                        if copied.press == press {
                            copied.shown = false;
                            cx.notify();
                        }
                    });
                })
                .detach();
            })
    }
}
