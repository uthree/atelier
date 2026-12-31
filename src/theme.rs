//! Design tokens: every colour, radius, size and font a component draws with.
//!
//! A [`Theme`] is derived from [`atelier_tokens::ThemeTokens`] for a [`Direction`] and an
//! [`Appearance`], so desktop gpui (`atelier`), alternative GPUI ABIs (such as `gpui-mobile`),
//! web stylesheets and headless tools all share one single source of truth.
//!
//! Components read the theme through [`ActiveTheme::theme`]; nothing outside `atelier-tokens`
//! should name a hex literal.

use gpui::{
    App, BoxShadow, Font, FontFallbacks, FontWeight, Global, Hsla, Pixels, SharedString,
    WindowBackgroundAppearance, hsla, point, px,
};

pub use atelier_tokens::{Appearance, Direction, Material, PrimaryStyle};

fn to_hsla(color: atelier_tokens::Color) -> Hsla {
    hsla(color.h, color.s, color.l, color.a)
}

fn from_hsla(color: Hsla) -> atelier_tokens::Color {
    atelier_tokens::Color::hsla(color.h, color.s, color.l, color.a)
}

/// Semantic colours. Surfaces are listed from the back of the window to the front.
#[derive(Clone, Debug, PartialEq)]
pub struct Colors {
    /// Behind everything; also the fill of content canvases such as a timeline.
    pub background: Hsla,
    /// Sidebars, title bar and toolbars. Translucent under [`Material::Translucent`].
    pub chrome: Hsla,
    /// Standard panel surface.
    pub surface: Hsla,
    /// Cards, list groups and message bubbles drawn on a panel.
    pub elevated: Hsla,
    /// Menus, popovers, tooltips and dialogs.
    pub overlay: Hsla,
    /// Laid over the whole window behind a modal dialog, so the dialog is the one thing to
    /// answer.
    pub scrim: Hsla,
    /// Recessed wells: text fields, meters, slider tracks, lanes.
    pub sunken: Hsla,
    /// Fill of an ordinary (secondary) button. Opaque `elevated` in most themes; under Glass's
    /// translucent material a light tone instead, so the glass behind shows through, as
    /// Liquid Glass's buttons do.
    pub control: Hsla,
    /// Translucent wash laid over a control under the pointer.
    pub hover: Hsla,
    /// Translucent wash laid over a control while pressed.
    pub pressed: Hsla,
    /// Background of a selected row or tab.
    pub selected: Hsla,
    /// Hairline border around controls and panels.
    pub border: Hsla,
    /// Border for emphasis and for controls that must read as editable.
    pub border_strong: Hsla,
    /// Divider between sections inside a panel.
    pub separator: Hsla,
    /// One-pixel highlight on the top edge of raised controls (the "bezel"). Whether controls
    /// wear a bezel at all is [`Shape::bezel_controls`], not this colour's alpha.
    pub highlight: Hsla,
    /// Keyboard focus ring.
    pub focus_ring: Hsla,
    /// Behind selected text, in [`crate::TextField`] and [`crate::SelectableText`].
    pub selection: Hsla,

    /// Primary text.
    pub text: Hsla,
    /// Secondary text, at least 4.5:1 on every surface.
    pub text_muted: Hsla,
    /// Captions and placeholders that should recede.
    pub text_faint: Hsla,
    /// Text of a disabled control.
    pub text_disabled: Hsla,

    /// The interactive accent.
    pub accent: Hsla,
    /// Accent under the pointer.
    pub accent_hover: Hsla,
    /// Accent-coloured text, at least 4.5:1 on the standard surface.
    pub accent_text: Hsla,
    /// Low-alpha accent for large selected areas.
    pub accent_wash: Hsla,
    /// Text drawn on an accent fill.
    pub on_accent: Hsla,
    /// Foreground-coloured fill for [`PrimaryStyle::Solid`] buttons.
    pub solid: Hsla,
    /// Text on [`Colors::solid`].
    pub on_solid: Hsla,

    /// Something succeeded or is live.
    pub success: Hsla,
    /// Something deserves attention, but nothing failed.
    pub warning: Hsla,
    /// Something failed, or will destroy work.
    pub danger: Hsla,
    /// Neutral information.
    pub info: Hsla,
    /// Low-alpha washes behind the four signal colours.
    pub success_wash: Hsla,
    /// See [`Colors::success_wash`].
    pub warning_wash: Hsla,
    /// See [`Colors::success_wash`].
    pub danger_wash: Hsla,
    /// See [`Colors::success_wash`].
    pub info_wash: Hsla,

    /// The AI's identity colour: agent avatar, running indicators, AI-authored highlights.
    pub agent: Hsla,
    /// Low-alpha agent colour behind AI-authored content.
    pub agent_wash: Hsla,
    /// Three stops of the agent gradient, used for the "AI is working" edge glow.
    pub agent_gradient: [Hsla; 3],
    /// Background of the person's own chat messages.
    pub user_bubble: Hsla,
    /// Text on [`Colors::user_bubble`].
    pub on_user_bubble: Hsla,

    /// Transport and recording colours for creator tools.
    pub record: Hsla,
    /// Playhead and "playing" indicators.
    pub playhead: Hsla,
    /// Meter fill, from safe to clipping.
    pub meter: [Hsla; 3],

    /// Distinct colours for plotted series: left/right channels, voices, overlaid curves.
    pub series: [Hsla; 4],
    /// A sequential ramp for intensity: spectrograms, membrane displacement, heat maps. The
    /// first stop is the plot's own background, so silence disappears into it.
    pub heat: [Hsla; 5],
    /// Major grid lines in plots: octaves, 0 dB, bar lines.
    pub grid: Hsla,
    /// Minor grid lines in plots.
    pub grid_faint: Hsla,
    /// Colours for the data types of ports and wires in node graphs. None is the agent colour,
    /// so a wire never reads as the AI's work.
    pub ports: [Hsla; 5],

    /// The liquid-metal finish: the studio a polished surface reflects, from straight up to
    /// straight down, at the positions in [`crate::metal::STOPS`]. Ornament only; see
    /// [`crate::metal`].
    pub metal: [Hsla; 9],

    /// Shadow colour; alpha is applied by [`Elevation`].
    pub shadow: Hsla,

    /// Theme-derived colours for embedded terminals: background, foreground, cursor, selection
    /// and the 16 standard/bright ANSI palette slots.
    pub terminal: TerminalColors,
}

impl Colors {
    fn from_palette(p: &atelier_tokens::Palette) -> Self {
        Self {
            background: to_hsla(p.background),
            chrome: to_hsla(p.chrome),
            surface: to_hsla(p.surface),
            elevated: to_hsla(p.elevated),
            overlay: to_hsla(p.overlay),
            scrim: to_hsla(p.scrim),
            sunken: to_hsla(p.sunken),
            control: to_hsla(p.control),
            hover: to_hsla(p.hover),
            pressed: to_hsla(p.pressed),
            selected: to_hsla(p.selected),
            border: to_hsla(p.border),
            border_strong: to_hsla(p.border_strong),
            separator: to_hsla(p.separator),
            highlight: to_hsla(p.highlight),
            focus_ring: to_hsla(p.focus_ring),
            selection: to_hsla(p.selection),
            text: to_hsla(p.text),
            text_muted: to_hsla(p.text_muted),
            text_faint: to_hsla(p.text_faint),
            text_disabled: to_hsla(p.text_disabled),
            accent: to_hsla(p.accent),
            accent_hover: to_hsla(p.accent_hover),
            accent_text: to_hsla(p.accent_text),
            accent_wash: to_hsla(p.accent_wash),
            on_accent: to_hsla(p.on_accent),
            solid: to_hsla(p.solid),
            on_solid: to_hsla(p.on_solid),
            success: to_hsla(p.success),
            warning: to_hsla(p.warning),
            danger: to_hsla(p.danger),
            info: to_hsla(p.info),
            success_wash: to_hsla(p.success_wash),
            warning_wash: to_hsla(p.warning_wash),
            danger_wash: to_hsla(p.danger_wash),
            info_wash: to_hsla(p.info_wash),
            agent: to_hsla(p.agent),
            agent_wash: to_hsla(p.agent_wash),
            agent_gradient: p.agent_gradient.map(to_hsla),
            user_bubble: to_hsla(p.user_bubble),
            on_user_bubble: to_hsla(p.on_user_bubble),
            record: to_hsla(p.record),
            playhead: to_hsla(p.playhead),
            meter: p.meter.map(to_hsla),
            series: p.series.map(to_hsla),
            heat: p.heat.map(to_hsla),
            grid: to_hsla(p.grid),
            grid_faint: to_hsla(p.grid_faint),
            ports: p.ports.map(to_hsla),
            metal: p.metal.map(to_hsla),
            shadow: to_hsla(p.shadow),
            terminal: TerminalColors::from_palette(&p.terminal),
        }
    }
}

/// Colours for an embedded terminal emulator, derived from the active [`Theme`] so ANSI output
/// remains readable across Studio, Glass and Mono in both light and dark appearances.
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalColors {
    /// Terminal viewport fill.
    pub background: Hsla,
    /// Default cell foreground text.
    pub foreground: Hsla,
    /// Caret / block cursor colour.
    pub cursor: Hsla,
    /// Text selection wash.
    pub selection: Hsla,
    /// The 16 ANSI colours in standard order:
    /// 0 black, 1 red, 2 green, 3 yellow, 4 blue, 5 magenta, 6 cyan, 7 white,
    /// 8 bright black, 9 bright red, 10 bright green, 11 bright yellow, 12 bright blue,
    /// 13 bright magenta, 14 bright cyan, 15 bright white.
    pub ansi: [Hsla; 16],
}

impl TerminalColors {
    fn from_palette(p: &atelier_tokens::TerminalPalette) -> Self {
        Self {
            background: to_hsla(p.background),
            foreground: to_hsla(p.foreground),
            cursor: to_hsla(p.cursor),
            selection: to_hsla(p.selection),
            ansi: p.ansi.map(to_hsla),
        }
    }
}

/// Corner radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Badges, checkboxes, small marks.
    pub radius_xs: Pixels,
    /// Controls: buttons, fields, segmented controls.
    pub radius_sm: Pixels,
    /// Cards, list groups, message bubbles.
    pub radius_md: Pixels,
    /// Panels, popovers, the composer.
    pub radius_lg: Pixels,
    /// Floating windows and sheets.
    pub radius_xl: Pixels,
    /// Draw buttons and segmented controls as capsules instead of [`Shape::radius_sm`].
    pub capsule_controls: bool,
    /// Lift raised controls off the surface with a top-lit bezel and a low shadow, the way
    /// Logic's buttons sit on its graphite. Only Studio does; elsewhere a control lies flat in
    /// its layer, and only the layers floating above (popovers, sheets) cast shadows.
    pub bezel_controls: bool,
}

/// Control sizes and row heights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Density {
    /// Small controls: inline toolbars, table cells.
    pub control_sm: Pixels,
    /// The default control height.
    pub control_md: Pixels,
    /// Large controls: the composer's send button, call-to-action buttons.
    pub control_lg: Pixels,
    /// Height of a list or sidebar row.
    pub row: Pixels,
    /// Horizontal padding inside a default control.
    pub control_padding: Pixels,
    /// Padding inside a panel.
    pub panel_padding: Pixels,
    /// Height of a toolbar or panel header.
    pub toolbar: Pixels,
    /// Height of the window's title bar: slimmer than a toolbar, one row of small controls.
    pub title_bar: Pixels,
    /// Height of the status bar along a window's bottom edge: one line of small text.
    pub status_bar: Pixels,
    /// Widest a form or a preferences page's column grows, so labels stay near their fields
    /// and lines stay readable.
    pub form_width: Pixels,
    /// The width of a region at which two panes sit side by side — an editor and its
    /// inspector, a view and its controls. Narrower, they stack, the controls below. Measure the
    /// region the panes share, not the window.
    pub split_width: Pixels,
    /// The window width under which a sidebar folds away behind a toggle, so the content keeps
    /// room to work in.
    pub sidebar_width: Pixels,
}

/// Typefaces and the type scale.
#[derive(Clone, Debug, PartialEq)]
pub struct Typography {
    /// Interface font, with fallbacks for Japanese and other scripts.
    pub ui: Font,
    /// Monospaced font for code, values and timecode.
    pub mono: Font,
    /// Captions, badges, keyboard hints.
    pub size_xs: Pixels,
    /// Secondary labels, dense rows.
    pub size_sm: Pixels,
    /// Body text and control labels.
    pub size_md: Pixels,
    /// Section headings.
    pub size_lg: Pixels,
    /// Panel and sheet titles.
    pub size_xl: Pixels,
    /// Display numbers: tempo, timecode.
    pub size_display: Pixels,
    /// Weight of headings.
    pub heading_weight: FontWeight,
    /// Weight of control labels.
    pub label_weight: FontWeight,
}

/// The spacing scale. Pick a step by what two things mean to each other, never by eye:
/// parts of one control are closer than related controls, which are closer than groups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    /// Optical correction: icon baselines, compact separators.
    pub xxs: Pixels,
    /// Parts of one control: icon and label in a menu row, title and description.
    pub xs: Pixels,
    /// Closely related controls: button icon and label, dialog actions.
    pub sm: Pixels,
    /// One content group: compact form rows, notification columns.
    pub md: Pixels,
    /// Separate groups in one section; panel padding.
    pub lg: Pixels,
    /// Separate sections.
    pub xl: Pixels,
    /// Major region boundaries and empty-state breathing room.
    pub xxl: Pixels,
}

/// Drop shadows, from barely lifted to floating.
#[derive(Clone, Debug, PartialEq)]
pub struct Elevation {
    /// Raised controls and cards.
    pub low: Vec<BoxShadow>,
    /// Popovers and menus.
    pub medium: Vec<BoxShadow>,
    /// Dialogs and floating panels.
    pub high: Vec<BoxShadow>,
}

/// The complete set of tokens in force. Install it with [`Theme::install`].
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// The design candidate this was derived from.
    pub direction: Direction,
    /// Light or dark.
    pub appearance: Appearance,
    /// Whether chrome is translucent.
    pub material: Material,
    /// How primary actions are filled.
    pub primary_style: PrimaryStyle,
    /// Semantic colours.
    pub colors: Colors,
    /// Corner radii.
    pub shape: Shape,
    /// Control and row sizes.
    pub density: Density,
    /// The spacing scale.
    pub spacing: Spacing,
    /// Fonts and the type scale.
    pub typography: Typography,
    /// Drop shadows.
    pub elevation: Elevation,
    /// Durations and whether to animate at all.
    pub motion: crate::motion::Motion,
}

impl Global for Theme {}

impl Default for Theme {
    fn default() -> Self {
        Self::new(Direction::default(), Appearance::default())
    }
}

/// Read access to the installed theme from any context.
pub trait ActiveTheme {
    /// The theme in force. Falls back to the default if none was installed.
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        // `init` installs a theme, so the fallback only matters for code that forgot to call it.
        static FALLBACK: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
        self.try_global::<Theme>()
            .unwrap_or_else(|| FALLBACK.get_or_init(Theme::default))
    }
}

impl Theme {
    /// Derive the theme for a candidate in the given appearance.
    pub fn new(direction: Direction, appearance: Appearance) -> Self {
        Self::from_tokens(&atelier_tokens::ThemeTokens::new(direction, appearance))
    }

    /// Build a gpui [`Theme`] from framework-independent [`atelier_tokens::ThemeTokens`].
    pub fn from_tokens(tokens: &atelier_tokens::ThemeTokens) -> Self {
        let shadow = |spec: &atelier_tokens::ShadowSpec| BoxShadow {
            color: to_hsla(spec.color),
            offset: point(px(spec.offset_x), px(spec.offset_y)),
            blur_radius: px(spec.blur_radius),
            spread_radius: px(spec.spread_radius),
            inset: false,
        };
        Self {
            direction: tokens.direction,
            appearance: tokens.appearance,
            material: tokens.material,
            primary_style: tokens.primary_style,
            colors: Colors::from_palette(&tokens.colors),
            shape: Shape {
                radius_xs: px(tokens.shape.radius_xs),
                radius_sm: px(tokens.shape.radius_sm),
                radius_md: px(tokens.shape.radius_md),
                radius_lg: px(tokens.shape.radius_lg),
                radius_xl: px(tokens.shape.radius_xl),
                capsule_controls: tokens.shape.capsule_controls,
                bezel_controls: tokens.shape.bezel_controls,
            },
            density: Density {
                control_sm: px(tokens.density.control_sm),
                control_md: px(tokens.density.control_md),
                control_lg: px(tokens.density.control_lg),
                row: px(tokens.density.row),
                control_padding: px(tokens.density.control_padding),
                panel_padding: px(tokens.density.panel_padding),
                toolbar: px(tokens.density.toolbar),
                title_bar: px(tokens.density.title_bar),
                status_bar: px(tokens.density.status_bar),
                form_width: px(tokens.density.form_width),
                split_width: px(tokens.density.split_width),
                sidebar_width: px(tokens.density.sidebar_width),
            },
            spacing: Spacing {
                xxs: px(tokens.spacing.xxs),
                xs: px(tokens.spacing.xs),
                sm: px(tokens.spacing.sm),
                md: px(tokens.spacing.md),
                lg: px(tokens.spacing.lg),
                xl: px(tokens.spacing.xl),
                xxl: px(tokens.spacing.xxl),
            },
            typography: Typography {
                ui: ui_font(None),
                mono: mono_font(),
                size_xs: px(tokens.typography.size_xs),
                size_sm: px(tokens.typography.size_sm),
                size_md: px(tokens.typography.size_md),
                size_lg: px(tokens.typography.size_lg),
                size_xl: px(tokens.typography.size_xl),
                size_display: px(tokens.typography.size_display),
                heading_weight: FontWeight(tokens.typography.heading_weight),
                label_weight: FontWeight(tokens.typography.label_weight),
            },
            elevation: Elevation {
                low: tokens.elevation.low.iter().map(shadow).collect(),
                medium: tokens.elevation.medium.iter().map(shadow).collect(),
                high: tokens.elevation.high.iter().map(shadow).collect(),
            },
            motion: crate::motion::Motion::default(),
        }
    }

    /// Interface zoom: scale type, spacing, control sizes and radii together, so their
    /// relationships survive. Hairlines and shadows are left alone.
    pub fn zoomed(mut self, factor: f32) -> Self {
        let factor = factor.clamp(0.5, 3.);
        let typography = &mut self.typography;
        for size in [
            &mut typography.size_xs,
            &mut typography.size_sm,
            &mut typography.size_md,
            &mut typography.size_lg,
            &mut typography.size_xl,
            &mut typography.size_display,
        ] {
            *size *= factor;
        }
        let density = &mut self.density;
        for size in [
            &mut density.control_sm,
            &mut density.control_md,
            &mut density.control_lg,
            &mut density.row,
            &mut density.control_padding,
            &mut density.panel_padding,
            &mut density.toolbar,
            &mut density.title_bar,
            &mut density.status_bar,
            &mut density.form_width,
            &mut density.split_width,
            &mut density.sidebar_width,
        ] {
            *size *= factor;
        }
        let spacing = &mut self.spacing;
        for size in [
            &mut spacing.xxs,
            &mut spacing.xs,
            &mut spacing.sm,
            &mut spacing.md,
            &mut spacing.lg,
            &mut spacing.xl,
            &mut spacing.xxl,
        ] {
            *size *= factor;
        }
        let shape = &mut self.shape;
        for radius in [
            &mut shape.radius_xs,
            &mut shape.radius_sm,
            &mut shape.radius_md,
            &mut shape.radius_lg,
            &mut shape.radius_xl,
        ] {
            *radius *= factor;
        }
        self
    }

    /// Override the interface font family, keeping platform CJK and emoji fallbacks.
    pub fn with_ui_font(mut self, family: Option<&str>) -> Self {
        self.typography.ui = ui_font(family);
        self
    }

    /// Override the monospaced font family (for logs, code blocks, readouts and terminals),
    /// keeping platform CJK and emoji fallbacks.
    pub fn with_mono_font(mut self, family: Option<&str>) -> Self {
        self.typography.mono = mono_font_for(family);
        self
    }

    /// Adjust control heights and row targets for direct touch input (tablets and mobile GPUI
    /// surfaces), ensuring interactive targets meet a 44 px minimum while preserving spacing and
    /// typography hierarchy.
    pub fn touch(mut self) -> Self {
        self.density.control_sm = self.density.control_sm.max(px(36.));
        self.density.control_md = self.density.control_md.max(px(44.));
        self.density.control_lg = self.density.control_lg.max(px(48.));
        self.density.row = self.density.row.max(px(44.));
        self.density.toolbar = self.density.toolbar.max(px(52.));
        self.density.title_bar = self.density.title_bar.max(px(48.));
        self.density.control_padding = self.density.control_padding.max(px(14.));
        self
    }

    /// The radius of a surface nested `inset` inside one of radius `outer`, so the band between
    /// them stays even through the corner.
    pub fn concentric(outer: Pixels, inset: Pixels) -> Pixels {
        (outer - inset).max(px(0.))
    }

    /// Install this theme as the application's and redraw every window.
    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }

    /// The window background an application should request for this theme.
    ///
    /// Pass it to `WindowOptions::window_background`; once the window exists, go through
    /// [`crate::set_window_background`] instead, which keeps the macOS blur alive. Where the
    /// system cannot blur — most Linux desktops — translucent themes get an opaque window.
    pub fn window_background(&self) -> WindowBackgroundAppearance {
        if self.blurs_window() {
            WindowBackgroundAppearance::Blurred
        } else {
            WindowBackgroundAppearance::Opaque
        }
    }

    /// Fill for the window root. Under translucent chrome it is clear: the chrome supplies the
    /// only tint, because a tinted root under tinted chrome composites to an opaque surface and
    /// hides the blur. Where the system cannot blur, it is the opaque background, so the chrome
    /// reads as a tint over it rather than over the bare desktop.
    pub fn window_fill(&self) -> Hsla {
        if self.blurs_window() {
            gpui::transparent_black()
        } else {
            self.colors.background
        }
    }

    /// Whether this theme's window shows a blurred desktop: a translucent material on a system
    /// that blurs.
    pub(crate) fn blurs_window(&self) -> bool {
        self.material == Material::Translucent && crate::window::blur_supported()
    }

    /// Radius for a control of the given height, honouring [`Shape::capsule_controls`].
    pub fn control_radius(&self, height: Pixels) -> Pixels {
        if self.shape.capsule_controls {
            height / 2.
        } else {
            self.shape.radius_sm
        }
    }

    /// The readable text colour for a fill: whichever of black and white contrasts more.
    pub fn text_on(&self, fill: Hsla) -> Hsla {
        if contrast(gpui::white(), fill) >= contrast(gpui::black(), fill) {
            gpui::white()
        } else {
            hsla(0., 0., 0.08, 1.)
        }
    }

    /// Every theme: the three directions, each light then dark. Run a screen test over all of
    /// them so a change is seen everywhere at once.
    pub fn all() -> impl Iterator<Item = Theme> {
        Direction::ALL.into_iter().flat_map(|direction| {
            Appearance::ALL
                .into_iter()
                .map(move |appearance| Theme::new(direction, appearance))
        })
    }

    /// The colour of category `index` in a set of any size: clusters of sounds, tags, groups.
    ///
    /// Hues step round the circle by the golden angle, so neighbours differ the most and any
    /// first few are well apart; past every eighth the lightness shifts, so far ones differ
    /// too. The agent's hue is left out, so no category reads as the AI's work. Every colour
    /// clears 3:1 against the surfaces, as a mark must. Mono keeps them muted: there, pair the
    /// colour with a mark or a label, which every direction should do past a handful anyway.
    ///
    /// The same index gives the same colour on every screen, so let one thing keep one index
    /// wherever it appears: the map and the list then point at it with one colour.
    pub fn categorical(&self, index: usize) -> Hsla {
        const GOLDEN: f32 = 0.618_034;
        const GAP: f32 = 0.08;
        let colors = &self.colors;
        let agent = colors.agent.h;
        let start = colors.accent.h;
        let step = ((start - agent - GAP / 2.).rem_euclid(1.) / (1. - GAP) + index as f32 * GOLDEN)
            .rem_euclid(1.);
        let hue = (agent + GAP / 2. + step * (1. - GAP)).rem_euclid(1.);
        let dark = self.appearance.is_dark();
        let tier: f32 = [0., 0.1, -0.1][(index / 8) % 3];
        let (saturation, lightness) = match self.direction {
            Direction::Mono => (0.32, if dark { 0.66 } else { 0.42 }),
            Direction::Studio | Direction::Glass => (0.68, if dark { 0.62 } else { 0.44 }),
        };
        let color = hsla(hue, saturation, (lightness + tier).clamp(0.2, 0.85), 1.);
        [colors.background, colors.surface, colors.elevated]
            .iter()
            .fold(color, |color, &fill| ensure_contrast(color, fill, 3.0))
    }

    /// Display name, for example "Studio Dark".
    pub fn name(&self) -> SharedString {
        format!("{} {}", self.direction.label(), self.appearance.label()).into()
    }
}

/// The platform's interface font, with fallbacks for Japanese, Korean and Chinese, and for
/// colour emoji.
///
/// Only families that exist on the current platform are listed: DirectWrite logs an error for
/// every missing family it is asked to map. Linux lists no emoji font: gpui ignores these
/// fallbacks there and cosmic-text finds Noto Color Emoji on its own, and asking for that family
/// by name would make gpui drop it, as it has no letters.
pub fn ui_font(family: Option<&str>) -> Font {
    let (base, fallbacks): (&str, &[&str]) = if cfg!(target_os = "macos") {
        (
            ".SystemUIFont",
            &[
                "Hiragino Sans",
                "Apple SD Gothic Neo",
                "PingFang SC",
                "Apple Color Emoji",
            ],
        )
    } else if cfg!(target_os = "windows") {
        (
            "Segoe UI",
            &[
                "Yu Gothic UI",
                "Meiryo",
                "Malgun Gothic",
                "Microsoft YaHei UI",
                "Segoe UI Emoji",
            ],
        )
    } else {
        ("Inter", &["Noto Sans CJK JP", "DejaVu Sans"])
    };
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(
            fallbacks
                .iter()
                .map(|family| (*family).to_owned())
                .collect(),
        )),
        ..gpui::font(family.unwrap_or(base).to_owned())
    }
}

/// The platform's monospaced font, with CJK and emoji fallbacks.
pub fn mono_font() -> Font {
    mono_font_for(None)
}

/// The chosen monospaced font family (or the platform default when `None`), with CJK and emoji
/// fallbacks for logs, code blocks, readouts and embedded terminals.
pub fn mono_font_for(family: Option<&str>) -> Font {
    let (base, fallbacks): (&str, &[&str]) = if cfg!(target_os = "macos") {
        (
            "Menlo",
            &["SF Mono", "Menlo", "Hiragino Sans", "Apple Color Emoji"],
        )
    } else if cfg!(target_os = "windows") {
        (
            "Cascadia Mono",
            &[
                "Cascadia Mono",
                "Consolas",
                "Yu Gothic UI",
                "Meiryo",
                "Segoe UI Emoji",
            ],
        )
    } else {
        (
            "DejaVu Sans Mono",
            &[
                "DejaVu Sans Mono",
                "Noto Sans Mono CJK JP",
                "Noto Sans CJK JP",
                "DejaVu Sans",
            ],
        )
    };
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(
            fallbacks
                .iter()
                .map(|family| (*family).to_owned())
                .collect(),
        )),
        ..gpui::font(family.unwrap_or(base).to_owned())
    }
}

/// WCAG contrast ratio between two colours, from 1 to 21. Alpha is ignored.
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    atelier_tokens::contrast(from_hsla(a), from_hsla(b))
}

/// Linear interpolation in RGB, from `a` (amount 0) to `b` (amount 1).
pub fn mix(a: Hsla, b: Hsla, amount: f32) -> Hsla {
    to_hsla(atelier_tokens::mix(from_hsla(a), from_hsla(b), amount))
}

/// Shift lightness by `amount`, which may be negative.
pub fn lighten(color: Hsla, amount: f32) -> Hsla {
    to_hsla(atelier_tokens::lighten(from_hsla(color), amount))
}

/// Move `color` towards black or white until it reaches `minimum` contrast against `fill`.
pub fn ensure_contrast(color: Hsla, fill: Hsla, minimum: f32) -> Hsla {
    to_hsla(atelier_tokens::ensure_contrast(
        from_hsla(color),
        from_hsla(fill),
        minimum,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Rgba;

    fn every_theme() -> impl Iterator<Item = Theme> {
        Theme::all()
    }

    #[test]
    fn categories_are_marks_apart_from_the_agent() {
        for theme in every_theme() {
            let colors = &theme.colors;
            let hues: Vec<f32> = (0..24).map(|index| theme.categorical(index).h).collect();
            for index in 0..24 {
                let color = theme.categorical(index);
                assert!(contrast(color, colors.surface) >= 3.0, "{}", theme.name());
                let apart = (color.h - colors.agent.h).rem_euclid(1.);
                assert!(apart.min(1. - apart) >= 0.03, "{}: {index}", theme.name());
                assert_eq!(color, theme.categorical(index), "stable");
            }
            // The first eight are told apart by hue alone.
            for a in 0..8 {
                for b in a + 1..8 {
                    let apart = (hues[a] - hues[b]).rem_euclid(1.);
                    assert!(apart.min(1. - apart) >= 0.05, "{}: {a} {b}", theme.name());
                }
            }
        }
    }

    #[test]
    fn text_is_readable_on_every_surface() {
        for theme in every_theme() {
            let colors = &theme.colors;
            for fill in [
                colors.background,
                colors.surface,
                colors.elevated,
                colors.overlay,
            ] {
                assert!(contrast(colors.text, fill) >= 7.0, "{}: text", theme.name());
                assert!(
                    contrast(colors.text_muted, fill) >= 4.5,
                    "{}: muted text",
                    theme.name()
                );
                assert!(
                    contrast(colors.accent_text, fill) >= 4.5,
                    "{}: accent text",
                    theme.name()
                );
            }
        }
    }

    #[test]
    fn fills_carry_readable_labels() {
        for theme in every_theme() {
            let colors = &theme.colors;
            assert!(
                contrast(colors.on_accent, colors.accent) >= 3.0,
                "{}",
                theme.name()
            );
            assert!(
                contrast(colors.on_solid, colors.solid) >= 7.0,
                "{}",
                theme.name()
            );
            assert!(
                contrast(colors.on_user_bubble, colors.user_bubble) >= 3.0,
                "{}",
                theme.name()
            );
        }
    }

    #[test]
    fn signals_stand_out_from_surfaces() {
        for theme in every_theme() {
            let colors = &theme.colors;
            for signal in [colors.success, colors.warning, colors.danger, colors.agent] {
                assert!(contrast(signal, colors.surface) >= 3.0, "{}", theme.name());
            }
        }
    }

    #[test]
    fn ports_stand_apart_from_the_agent() {
        for theme in every_theme() {
            let colors = &theme.colors;
            for port in colors.ports {
                assert!(contrast(port, colors.elevated) >= 3.0, "{}", theme.name());
                assert_ne!(port, colors.agent, "{}", theme.name());
            }
        }
    }

    #[test]
    fn metal_has_a_dark_crisp_horizon_and_neutral_body() {
        for theme in every_theme() {
            let metal = theme.colors.metal;
            let horizon = metal[4].l;
            assert!(
                metal.iter().all(|stop| stop.l >= horizon),
                "{}: the horizon is the darkest stop",
                theme.name()
            );
            assert!(
                metal[1].l - horizon >= 0.6,
                "{}: the horizon is crisp",
                theme.name()
            );
            for (index, stop) in metal.iter().enumerate() {
                if index == 3 || index == 5 {
                    continue;
                }
                let rgb = Rgba::from(*stop);
                let chroma = rgb.r.max(rgb.g).max(rgb.b) - rgb.r.min(rgb.g).min(rgb.b);
                assert!(chroma <= 0.1, "{}: stop {index} is neutral", theme.name());
            }
        }
    }

    #[test]
    fn direction_ids_round_trip() {
        for direction in Direction::ALL {
            assert_eq!(Direction::from_id(direction.id()), Some(direction));
        }
    }

    #[test]
    fn custom_fonts_override_family_while_keeping_fallbacks() {
        let theme = Theme::default()
            .with_ui_font(Some("Example UI"))
            .with_mono_font(Some("JetBrains Mono"));
        assert_eq!(theme.typography.ui.family.as_ref(), "Example UI");
        assert_eq!(theme.typography.ui.fallbacks, ui_font(None).fallbacks);
        assert_eq!(theme.typography.mono.family.as_ref(), "JetBrains Mono");
        assert_eq!(theme.typography.mono.fallbacks, mono_font().fallbacks);
    }

    #[test]
    fn terminal_ansi_colours_stay_readable_in_every_theme() {
        for theme in every_theme() {
            let term = &theme.colors.terminal;
            assert!(
                contrast(term.foreground, term.background) >= 7.0,
                "{}: terminal foreground",
                theme.name()
            );
            for slot in [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14] {
                assert!(
                    contrast(term.ansi[slot], term.background) >= 4.5,
                    "{}: ansi[{slot}]",
                    theme.name()
                );
            }
        }
    }

    #[test]
    fn touch_density_meets_minimum_target_sizes() {
        for theme in every_theme() {
            let touch = theme.touch();
            assert!(touch.density.control_md >= px(44.));
            assert!(touch.density.row >= px(44.));
            assert!(touch.density.control_lg >= px(48.));
        }
    }

    #[test]
    fn only_studio_bezels_its_controls() {
        for theme in Theme::all() {
            assert_eq!(
                theme.shape.bezel_controls,
                theme.direction == Direction::Studio,
                "{}",
                theme.name()
            );
            let see_through = theme.material == Material::Translucent;
            assert_eq!(theme.colors.control.a < 1., see_through, "{}", theme.name());
        }
    }

    #[test]
    fn token_colors_match_gpui_rgb_conversion() {
        for hex in [0x16161a, 0x0a84ff, 0xf05bb5, 0x30d158, 0xffd60a, 0xd70015] {
            let from_tokens = to_hsla(atelier_tokens::Color::from_rgb_u32(hex));
            let from_gpui: Hsla = gpui::rgb(hex).into();
            assert!((from_tokens.h - from_gpui.h).abs() < 1e-5, "{hex:#x} h");
            assert!((from_tokens.s - from_gpui.s).abs() < 1e-5, "{hex:#x} s");
            assert!((from_tokens.l - from_gpui.l).abs() < 1e-5, "{hex:#x} l");
        }
    }
}
