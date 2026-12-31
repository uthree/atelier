//! Atelier design tokens mapped onto [`rune_kit::Kit`] and [`AtelierTokens`] (`KitExt`).
//!
//! Every colour, radius, spacing, elevation, and density value is derived directly from
//! [`atelier_tokens::ThemeTokens`], so all six Atelier themes (`Studio`, `Glass`, `Mono` ×
//! `Light`, `Dark`) plus `.touch()` (for Android/iOS) and `.zoomed()` stay in lockstep with
//! the gpui and web kits.

use std::borrow::Cow;

use atelier_tokens::{
    self as tok, Appearance, Color as TokColor, DensityTokens, Direction, Material, PrimaryStyle,
    ShadowSpec, ShapeTokens, SpacingTokens, ThemeTokens, TypeScaleTokens,
};
use rune::{Color, Shadow, Spring, TextStyle};
use rune_kit::{
    ButtonMetrics, BySize, DialogMetrics, Elevation, Glyphs, IconButtonMetrics, Kit, KitExt,
    KitExtensions, Metrics, Motion, Palette, PopupBackdrop, Radius, StateColors, TextRoles, Type,
    glyphs,
};

use crate::icons;

/// Applies a slice of [`Shadow`] layers to a Rune [`El`].
pub(crate) fn apply_shadows(mut node: rune::El, list: &[Shadow]) -> rune::El {
    for &s in list {
        node = node.box_shadow(s);
    }
    node
}

/// Converts an sRGB [`atelier_tokens::Color`] to Rune's linear-light [`rune::Color`].
pub fn to_rune_color(color: TokColor) -> Color {
    let [r, g, b, a] = color.to_rgba_u8();
    Color::srgba_u8(r, g, b, a)
}

/// Resolves an sRGB [`atelier_tokens::Color`] for the active Rune blend mode over `backdrop`.
pub fn solve_color(color: TokColor, backdrop: Color) -> Color {
    rune::theme::for_blend(to_rune_color(color), backdrop)
}

/// Paint colours for one Atelier button variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonPaint {
    /// Resting background fill.
    pub fill: Color,
    /// Hover background fill.
    pub hover: Color,
    /// Pressed background fill.
    pub pressed: Color,
    /// Label and icon ink.
    pub text: Color,
    /// Optional 1 pt border colour.
    pub border: Option<Color>,
}

/// Atelier-specific design tokens attached to a [`rune_kit::Kit`] via [`KitExt`].
///
/// Read these from any `Kit` with [`atelier(k)`] (or `k.ext::<AtelierTokens>()`).
#[derive(Clone, Debug, PartialEq)]
pub struct AtelierTokens {
    /// Design candidate (`Studio`, `Glass`, `Mono`).
    pub direction: Direction,
    /// Light or dark appearance.
    pub appearance: Appearance,
    /// Translucent (`Glass`) or opaque (`Studio`, `Mono`) chrome.
    pub material: Material,
    /// Accent or monochrome solid primary actions.
    pub primary_style: PrimaryStyle,
    /// Whether raised controls draw a subtle top-lit bezel (`Studio`).
    pub bezel_controls: bool,
    /// Whether pill/capsule radii are used on buttons and controls (`Glass`).
    pub capsule_controls: bool,
    /// Whether touch sizing (44 pt+ hit targets) is active.
    pub touch: bool,
    /// Hairline border thickness (`0.5` for `Mono`, `1.0` for `Studio`/`Glass`).
    pub hairline: f32,
    /// Backdrop blur sigma for translucent chrome (`Glass`), `0.0` when opaque.
    pub chrome_blur: f32,

    /// Window canvas background.
    pub background: Color,
    /// Title bar, toolbar, sidebar, and status bar surface.
    pub chrome: Color,
    /// Primary content surface.
    pub surface: Color,
    /// Raised card and panel surface.
    pub elevated: Color,
    /// Popover, menu, and dialog surface.
    pub overlay: Color,
    /// Modal backdrop scrim.
    pub scrim: Color,
    /// Recessed track / trough surface.
    pub sunken: Color,
    /// Resting secondary control fill.
    pub control: Color,
    /// Hover wash.
    pub hover: Color,
    /// Pressed wash.
    pub pressed: Color,
    /// Selected item fill.
    pub selected: Color,
    /// Standard border.
    pub border: Color,
    /// Emphasized border.
    pub border_strong: Color,
    /// Subtle hairline separator.
    pub separator: Color,
    /// Top specular highlight.
    pub highlight: Color,
    /// Keyboard focus ring colour.
    pub focus_ring: Color,
    /// Text selection wash.
    pub selection: Color,

    /// Primary body text.
    pub text: Color,
    /// Secondary label text.
    pub text_muted: Color,
    /// Tertiary / placeholder text.
    pub text_faint: Color,
    /// Disabled text.
    pub text_disabled: Color,

    /// Brand/interactive accent colour.
    pub accent: Color,
    /// Accent hover colour.
    pub accent_hover: Color,
    /// Accent ink on surface.
    pub accent_text: Color,
    /// Subtle accent tint wash.
    pub accent_wash: Color,
    /// Ink painted over [`Self::accent`].
    pub on_accent: Color,
    /// Solid monochrome primary fill (`Mono`).
    pub solid: Color,
    /// Ink painted over [`Self::solid`].
    pub on_solid: Color,

    /// Semantic success ink.
    pub success: Color,
    /// Semantic warning ink.
    pub warning: Color,
    /// Semantic danger ink.
    pub danger: Color,
    /// Semantic info ink.
    pub info: Color,
    /// Semantic success wash.
    pub success_wash: Color,
    /// Semantic warning wash.
    pub warning_wash: Color,
    /// Semantic danger wash.
    pub danger_wash: Color,
    /// Semantic info wash.
    pub info_wash: Color,

    /// AI agent accent ink.
    pub agent: Color,
    /// AI agent tint wash.
    pub agent_wash: Color,
    /// 3-stop AI agent gradient.
    pub agent_gradient: [Color; 3],
    /// User message bubble fill.
    pub user_bubble: Color,
    /// User message bubble text.
    pub on_user_bubble: Color,

    /// Transport record indicator.
    pub record: Color,
    /// Timeline playhead needle.
    pub playhead: Color,
    /// Major grid line.
    pub grid: Color,
    /// Minor grid line.
    pub grid_faint: Color,

    /// 3-stop level meter ramp (nominal, warm, peak/clip).
    pub meter: [Color; 3],
    /// 4-colour chart/series ramp.
    pub series: [Color; 4],
    /// 5-stop spectrogram/chroma heat ramp.
    pub heat: [Color; 5],
    /// 5-colour node-graph port palette.
    pub ports: [Color; 5],
    /// 9-stop liquid-metal ramp.
    pub metal: [Color; 9],

    /// Terminal background colour.
    pub terminal_bg: Color,
    /// Terminal foreground colour.
    pub terminal_fg: Color,
    /// Terminal cursor colour.
    pub terminal_cursor: Color,
    /// Terminal selection colour.
    pub terminal_selection: Color,
    /// 16-colour ANSI terminal palette.
    pub terminal_ansi: [Color; 16],

    /// Fill for active switches/sliders.
    pub on_fill: Color,
    /// Thumb ink on [`Self::on_fill`].
    pub on_fill_thumb: Color,

    /// Primary button paint.
    pub button_primary: ButtonPaint,
    /// Secondary button paint.
    pub button_secondary: ButtonPaint,
    /// Ghost button paint.
    pub button_ghost: ButtonPaint,
    /// Danger button paint.
    pub button_danger: ButtonPaint,
    /// Agent button paint.
    pub button_agent: ButtonPaint,
    /// Selected toggle button paint.
    pub button_selected: ButtonPaint,

    /// Spacing scale in logical points.
    pub spacing: SpacingTokens,
    /// Density metrics in logical points.
    pub density: DensityTokens,
    /// Shape / radius tokens in logical points.
    pub shape: ShapeTokens,
    /// Typography scale tokens.
    pub typography: TypeScaleTokens,
    /// Source framework-independent token set.
    pub raw: ThemeTokens,
}

impl AtelierTokens {
    /// Derives [`AtelierTokens`] from a framework-independent [`ThemeTokens`].
    pub fn from_tokens(tokens: &ThemeTokens, touch: bool) -> Self {
        let dark = tokens.appearance.is_dark();
        let raw_bg = to_rune_color(tokens.colors.background);
        let c = |color: TokColor| solve_color(color, raw_bg);
        let tone = if dark {
            TokColor::WHITE
        } else {
            TokColor::BLACK
        };

        let filled = |fill: TokColor| {
            let hover = tok::mix(fill, tone, if dark { 0.14 } else { 0.10 });
            let text = tokens.text_on(fill);
            let pressed = tok::mix(hover, text, 0.08);
            ButtonPaint {
                fill: c(fill),
                hover: c(hover),
                pressed: c(pressed),
                text: c(text),
                border: None,
            }
        };

        let button_primary = match tokens.primary_style {
            PrimaryStyle::Accent => {
                let hover = tokens.colors.accent_hover;
                let pressed = tok::mix(hover, tokens.colors.on_accent, 0.08);
                ButtonPaint {
                    fill: c(tokens.colors.accent),
                    hover: c(hover),
                    pressed: c(pressed),
                    text: c(tokens.colors.on_accent),
                    border: None,
                }
            }
            PrimaryStyle::Solid => ButtonPaint {
                text: c(tokens.colors.on_solid),
                ..filled(tokens.colors.solid)
            },
        };

        let sec_hover = tok::mix(tokens.colors.control, tone, 0.06);
        let button_secondary = ButtonPaint {
            fill: c(tokens.colors.control),
            hover: c(sec_hover),
            pressed: c(tok::mix(sec_hover, tokens.colors.text, 0.08)),
            text: c(tokens.colors.text),
            border: Some(c(tokens.colors.border_strong)),
        };

        let button_ghost = ButtonPaint {
            fill: Color::TRANSPARENT,
            hover: c(tokens.colors.hover),
            pressed: c(tok::mix(
                tokens.colors.hover,
                tokens.colors.text_muted,
                0.08,
            )),
            text: c(tokens.colors.text_muted),
            border: None,
        };

        let button_danger = filled(tokens.colors.danger);

        let agent_hover = tokens.colors.agent.opacity(0.24);
        let button_agent = ButtonPaint {
            fill: c(tokens.colors.agent_wash),
            hover: c(agent_hover),
            pressed: c(tok::mix(agent_hover, tokens.colors.agent, 0.08)),
            text: c(tokens.colors.agent),
            border: Some(c(tokens.colors.agent.opacity(0.35))),
        };

        let sel_fill = tokens.colors.selected;
        let sel_hover = tok::mix(sel_fill, tone, 0.08);
        let button_selected = ButtonPaint {
            fill: c(sel_fill),
            hover: c(sel_hover),
            pressed: c(tok::mix(sel_hover, tokens.colors.accent_text, 0.08)),
            text: c(tokens.colors.accent_text),
            border: Some(c(tokens.colors.accent.opacity(0.45))),
        };

        let (on_fill, on_fill_thumb) = match tokens.primary_style {
            PrimaryStyle::Accent => (c(tokens.colors.accent), Color::WHITE),
            PrimaryStyle::Solid => (c(tokens.colors.solid), c(tokens.colors.on_solid)),
        };

        Self {
            direction: tokens.direction,
            appearance: tokens.appearance,
            material: tokens.material,
            primary_style: tokens.primary_style,
            bezel_controls: tokens.shape.bezel_controls,
            capsule_controls: tokens.shape.capsule_controls,
            touch,
            hairline: if tokens.direction == Direction::Mono {
                0.5
            } else {
                1.0
            },
            chrome_blur: match tokens.material {
                Material::Translucent => 24.0,
                Material::Opaque => 0.0,
            },
            background: raw_bg,
            chrome: c(tokens.colors.chrome),
            surface: c(tokens.colors.surface),
            elevated: c(tokens.colors.elevated),
            overlay: c(tokens.colors.overlay),
            scrim: c(tokens.colors.scrim),
            sunken: c(tokens.colors.sunken),
            control: c(tokens.colors.control),
            hover: c(tokens.colors.hover),
            pressed: c(tokens.colors.pressed),
            selected: c(tokens.colors.selected),
            border: c(tokens.colors.border),
            border_strong: c(tokens.colors.border_strong),
            separator: c(tokens.colors.separator),
            highlight: c(tokens.colors.highlight),
            focus_ring: c(tokens.colors.focus_ring),
            selection: c(tokens.colors.selection),
            text: c(tokens.colors.text),
            text_muted: c(tokens.colors.text_muted),
            text_faint: c(tokens.colors.text_faint),
            text_disabled: c(tokens.colors.text_disabled),
            accent: c(tokens.colors.accent),
            accent_hover: c(tokens.colors.accent_hover),
            accent_text: c(tokens.colors.accent_text),
            accent_wash: c(tokens.colors.accent_wash),
            on_accent: c(tokens.colors.on_accent),
            solid: c(tokens.colors.solid),
            on_solid: c(tokens.colors.on_solid),
            success: c(tokens.colors.success),
            warning: c(tokens.colors.warning),
            danger: c(tokens.colors.danger),
            info: c(tokens.colors.info),
            success_wash: c(tokens.colors.success_wash),
            warning_wash: c(tokens.colors.warning_wash),
            danger_wash: c(tokens.colors.danger_wash),
            info_wash: c(tokens.colors.info_wash),
            agent: c(tokens.colors.agent),
            agent_wash: c(tokens.colors.agent_wash),
            agent_gradient: tokens.colors.agent_gradient.map(c),
            user_bubble: c(tokens.colors.user_bubble),
            on_user_bubble: c(tokens.colors.on_user_bubble),
            record: c(tokens.colors.record),
            playhead: c(tokens.colors.playhead),
            grid: c(tokens.colors.grid),
            grid_faint: c(tokens.colors.grid_faint),
            meter: tokens.colors.meter.map(c),
            series: tokens.colors.series.map(c),
            heat: tokens.colors.heat.map(c),
            ports: tokens.colors.ports.map(c),
            metal: tokens.colors.metal.map(c),
            terminal_bg: c(tokens.colors.terminal.background),
            terminal_fg: c(tokens.colors.terminal.foreground),
            terminal_cursor: c(tokens.colors.terminal.cursor),
            terminal_selection: c(tokens.colors.terminal.selection),
            terminal_ansi: tokens.colors.terminal.ansi.map(c),
            on_fill,
            on_fill_thumb,
            button_primary,
            button_secondary,
            button_ghost,
            button_danger,
            button_agent,
            button_selected,
            spacing: tokens.spacing,
            density: tokens.density,
            shape: tokens.shape,
            typography: tokens.typography,
            raw: tokens.clone(),
        }
    }

    /// Stable categorical colour for `index`, derived from [`ThemeTokens::categorical`].
    pub fn categorical(&self, index: usize) -> Color {
        to_rune_color(self.raw.categorical(index))
    }

    /// Corner radius for a control of `height`, honouring capsule mode under `Glass`.
    pub fn control_radius(&self, height: f32) -> f32 {
        self.raw.control_radius(height)
    }

    /// Display name, e.g. `"Glass Dark"`.
    pub fn name(&self) -> String {
        self.raw.name()
    }
}

impl KitExt for AtelierTokens {
    fn derive(kit: &Kit) -> Self {
        let appearance = if kit.dark {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        Self::from_tokens(&ThemeTokens::new(Direction::default(), appearance), false)
    }
}

/// Reads the [`AtelierTokens`] attached to `k` (or derives Glass Light/Dark if `k` was not built
/// by `atelier-rune`).
pub fn atelier(k: &Kit) -> Cow<'_, AtelierTokens> {
    k.ext::<AtelierTokens>()
}

/// Atelier glyphs wired into `rune-kit` controls.
pub const GLYPHS: Glyphs = Glyphs {
    check: &icons::CHECK,
    check_small: &icons::CHECK,
    chevron_down: &icons::CHEVRON_DOWN,
    chevron_up: &icons::CHEVRON_UP,
    caret_right: &icons::CHEVRON_RIGHT,
    close: &icons::CLOSE,
    clear: &icons::CLOSE,
    copy: &icons::COPY,
    search: &icons::SEARCH,
    eye: &icons::EYE,
    ..glyphs::DEFAULT
};

/// Builds a [`rune_kit::Kit`] for one Atelier `(direction, appearance)` theme.
pub fn kit(direction: Direction, appearance: Appearance) -> Kit {
    kit_from_tokens_inner(&ThemeTokens::new(direction, appearance), false)
}

/// Builds a touch-sized [`rune_kit::Kit`] (44 pt+ hit targets) for Android and iOS.
pub fn touch_kit(direction: Direction, appearance: Appearance) -> Kit {
    let tokens = ThemeTokens::new(direction, appearance).touch();
    kit_from_tokens_inner(&tokens, true).with_touch_controls(true)
}

/// Builds a [`rune_kit::Kit`] from any [`ThemeTokens`] (including `.zoomed(...)` or `.touch()`).
pub fn kit_from_tokens(tokens: &ThemeTokens) -> Kit {
    kit_from_tokens_inner(tokens, false)
}

/// Builds a [`rune_kit::Kit`] from [`ThemeTokens`], optionally enabling Rune's touch hit-target floor.
pub fn kit_from_tokens_with_touch(tokens: &ThemeTokens, touch: bool) -> Kit {
    let k = kit_from_tokens_inner(tokens, touch);
    if touch {
        k.with_touch_controls(true)
    } else {
        k
    }
}

fn convert_shadows(specs: &[ShadowSpec], backdrop: Color) -> Vec<Shadow> {
    specs
        .iter()
        .map(|s| Shadow {
            x: s.offset_x,
            y: s.offset_y,
            blur: s.blur_radius,
            spread: s.spread_radius,
            color: solve_color(s.color, backdrop),
            inset: false,
        })
        .collect()
}

fn kit_from_tokens_inner(tokens: &ThemeTokens, touch: bool) -> Kit {
    let dark = tokens.appearance.is_dark();
    let at = AtelierTokens::from_tokens(tokens, touch);
    let bg = at.background;

    let state = |wash: Color, fg: Color| StateColors {
        bg: wash,
        fg,
        border: fg.alpha(0.35),
        icon: fg,
    };

    let (primary_bg, primary_fg) = match tokens.primary_style {
        PrimaryStyle::Accent => (at.accent, at.on_accent),
        PrimaryStyle::Solid => (at.solid, at.on_solid),
    };

    let palette = Palette {
        page: at.background,
        bg_base: at.background,
        bg_deep: at.sunken,
        layer_01: at.surface,
        layer_02: at.elevated,
        layer_03: at.control,
        layer_04: at.border_strong,
        bg_inverse: at.solid,
        bg_contrast: primary_bg,
        bg_button_neutral: at.control,
        bg_icon_button_contrast: primary_bg,
        bg_accent: at.on_fill,
        submit_highlight: Color::WHITE.alpha(if dark { 0.14 } else { 0.22 }),
        submit_hover: if dark {
            Color::WHITE.alpha(0.10)
        } else {
            Color::BLACK.alpha(0.08)
        },
        submit_fg: primary_fg,
        submit_icon: primary_fg,
        text_base: at.text,
        text_muted: at.text_muted,
        text_faint: at.text_faint,
        text_inverse: at.on_solid,
        text_contrast: primary_fg,
        text_accent: at.accent_text,
        icon_base: at.text,
        icon_muted: at.text_muted,
        icon_faint: at.text_faint,
        icon_inverse: at.on_solid,
        icon_contrast: primary_fg,
        icon_accent: at.accent_text,
        border_muted: at.separator,
        border_base: at.border,
        border_strong: at.border_strong,
        border_focus: at.focus_ring,
        hover: at.hover,
        pressed: at.pressed,
        contrast_hover: if dark {
            Color::WHITE.alpha(0.12)
        } else {
            Color::BLACK.alpha(0.08)
        },
        contrast_pressed: if dark {
            Color::WHITE.alpha(0.18)
        } else {
            Color::BLACK.alpha(0.14)
        },
        scrim: at.scrim,
        depth_top: Color::WHITE.alpha(if at.bezel_controls {
            if dark { 0.06 } else { 0.35 }
        } else {
            0.0
        }),
        depth_bottom: Color::BLACK.alpha(if at.bezel_controls { 0.12 } else { 0.0 }),
        white: Color::WHITE,
        black: Color::BLACK,
        knob: Color::WHITE,
        knob_on: at.on_fill_thumb,
        success: state(at.success_wash, at.success),
        warning: state(at.warning_wash, at.warning),
        danger: state(at.danger_wash, at.danger),
        info: state(at.info_wash, at.info),
        surface_base: at.surface,
        surface_weak: at.sunken,
        surface_hover: at.hover,
        surface_raised: at.overlay,
        surface_raised_base: at.elevated,
        surface_raised_hover: at.hover,
        surface_float: at.overlay,
        surface_disabled: at.sunken,
        border_weak: at.separator,
        border_hover: at.border_strong,
        border_active: at.accent,
        border_disabled: at.separator,
        text_strong: at.text,
        text_weak: at.text_muted,
        text_invert_strong: at.on_solid,
        icon_weaker: at.text_faint,
        std_border: at.border_strong,
        std_icon: at.text,
        std_icon_invert: at.on_solid,
        std_icon_strong: at.text,
        std_text: at.text,
    };

    let low = convert_shadows(&tokens.elevation.low, bg);
    let medium = convert_shadows(&tokens.elevation.medium, bg);
    let high = convert_shadows(&tokens.elevation.high, bg);

    let mut elevation = Elevation::default().with_input(vec![Shadow {
        x: 0.0,
        y: 0.0,
        blur: 0.0,
        spread: at.hairline,
        color: at.border_strong,
        inset: true,
    }]);
    elevation.raised = low.clone();
    elevation.floating = medium.clone();
    elevation.overlay = high;
    elevation.button_neutral = if at.bezel_controls {
        low.clone()
    } else {
        vec![Shadow {
            x: 0.0,
            y: 0.0,
            blur: 0.0,
            spread: at.hairline,
            color: at.border_strong,
            inset: true,
        }]
    };
    elevation.button_contrast = low.clone();
    elevation.elements = low;
    elevation.md = medium;
    elevation.knob = vec![Shadow {
        x: 0.0,
        y: 1.0,
        blur: 3.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.24),
        inset: false,
    }];

    let t = &tokens.typography;
    let ty = Type {
        ui: TextStyle::new(t.size_md, 400.0).lh((t.size_md * 1.45).round()),
        ui_medium: TextStyle::new(t.size_md, t.label_weight).lh((t.size_md * 1.45).round()),
        ui_compact: TextStyle::new(t.size_md, 400.0).lh((t.size_md * 1.25).round()),
        small: TextStyle::new(t.size_xs, 400.0).lh((t.size_xs * 1.35).round()),
        small_medium: TextStyle::new(t.size_xs, t.label_weight).lh((t.size_xs * 1.35).round()),
        body: TextStyle::new(t.size_md, 400.0).lh((t.size_md * 1.5).round()),
        body_medium: TextStyle::new(t.size_md, t.heading_weight).lh((t.size_md * 1.5).round()),
        text_small: TextStyle::new(t.size_sm, 400.0).lh((t.size_sm * 1.45).round()),
        text_small_medium: TextStyle::new(t.size_sm, t.label_weight).lh((t.size_sm * 1.45).round()),
        text_xsmall: TextStyle::new(t.size_xs, 400.0).lh((t.size_xs * 1.4).round()),
        text_xsmall_medium: TextStyle::new(t.size_xs, t.label_weight).lh((t.size_xs * 1.4).round()),
        mono: TextStyle::new(t.size_sm, 400.0)
            .mono()
            .lh((t.size_sm * 1.45).round()),
    };

    let radius = Radius {
        xs: tokens.shape.radius_xs,
        sm: tokens.shape.radius_sm,
        md: tokens.shape.radius_md,
        lg: tokens.shape.radius_lg,
        xl: tokens.shape.radius_xl,
    };

    let d = &tokens.density;
    let btn = |h: f32, px: f32, icon: f32| ButtonMetrics {
        height: h,
        padding_x: px,
        radius: tokens.control_radius(h),
        icon,
    };
    let ib = |s: f32, icon: f32| IconButtonMetrics {
        size: s,
        radius: tokens.control_radius(s),
        icon,
    };

    let mut metrics = Metrics::default();
    metrics.button = Some(BySize {
        mini: btn(
            (d.control_sm - 4.0).max(18.0),
            d.control_padding * 0.65,
            12.0,
        ),
        small: btn(d.control_sm, d.control_padding * 0.75, 13.0),
        regular: btn(d.control_md, d.control_padding, 15.0),
        large: btn(d.control_lg, d.control_padding * 1.25, 16.0),
        extra_large: btn(d.control_lg + 6.0, d.control_padding * 1.45, 18.0),
    });
    metrics.icon_button = Some(BySize {
        mini: ib((d.control_sm - 4.0).max(18.0), 12.0),
        small: ib(d.control_sm, 13.0),
        regular: ib(d.control_md, 15.0),
        large: ib(d.control_lg, 16.0),
        extra_large: ib(d.control_lg + 6.0, 18.0),
    });
    metrics.dialog = Some(DialogMetrics {
        radius: tokens.shape.radius_xl,
        padding: d.panel_padding,
        title: Some(TextStyle::new(t.size_lg, t.heading_weight).lh((t.size_lg * 1.35).round())),
        fill: Some(at.overlay),
        border_width: at.hairline,
        border_color: Some(at.border_strong),
        close_button_size: None,
    });
    if tokens.material == Material::Translucent {
        metrics.popup_backdrop = Some(PopupBackdrop::frosted(20.0, 0.78));
    }

    let kit = Kit {
        dark,
        c: palette,
        elevation,
        glyph: GLYPHS,
        ty,
        radius,
        motion: Motion {
            control: Spring::new(0.18, 0.0),
            overlay: Spring::new(0.22, 0.0),
            disclosure: Spring::new(0.26, 0.0),
            ..Motion::default()
        },
        blend_over: Some(bg),
        ring: None,
        invalid_text: true,
        segments_fit_labels: true,
        popover_escape: true,
        forced: None,
        metrics,
        roles: TextRoles::default(),
        extensions: KitExtensions::default(),
    };

    kit.with_ext(at)
}
