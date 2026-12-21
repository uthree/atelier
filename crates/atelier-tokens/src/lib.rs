//! Framework-independent design tokens for Atelier: colour derivation, WCAG contrast checks,
//! radii, density, spacing, type scales, shadows and motion durations.
//!
//! This crate has zero dependencies so desktop `gpui` (`atelier`), alternative GPUI ABIs (such as
//! mobile frontends), web stylesheet generators and headless tools can all share one palette
//! without duplicating hex tables.

#![warn(missing_docs)]

/// An RGBA colour with channels in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgba {
    /// Red channel (`0.0..=1.0`).
    pub r: f32,
    /// Green channel (`0.0..=1.0`).
    pub g: f32,
    /// Blue channel (`0.0..=1.0`).
    pub b: f32,
    /// Alpha channel (`0.0..=1.0`).
    pub a: f32,
}

impl Rgba {
    /// An opaque colour from a packed `0xRRGGBB` literal.
    pub fn from_rgb_u32(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xff) as f32 / 255.,
            g: ((hex >> 8) & 0xff) as f32 / 255.,
            b: (hex & 0xff) as f32 / 255.,
            a: 1.,
        }
    }

    /// Packed `0xRRGGBB` (alpha ignored), for frontends that store opaque hex palettes.
    pub fn to_rgb_u32(self) -> u32 {
        let ch = |v: f32| (v.clamp(0., 1.) * 255.).round() as u32;
        (ch(self.r) << 16) | (ch(self.g) << 8) | ch(self.b)
    }

    /// Four 8-bit channels `[r, g, b, a]`.
    pub fn to_rgba_u8(self) -> [u8; 4] {
        let ch = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        [ch(self.r), ch(self.g), ch(self.b), ch(self.a)]
    }
}

/// An HSLA colour with all channels in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    /// Hue (`0.0..=1.0`).
    pub h: f32,
    /// Saturation (`0.0..=1.0`).
    pub s: f32,
    /// Lightness (`0.0..=1.0`).
    pub l: f32,
    /// Alpha (`0.0..=1.0`).
    pub a: f32,
}

impl Color {
    /// Pure black.
    pub const BLACK: Self = Self {
        h: 0.,
        s: 0.,
        l: 0.,
        a: 1.,
    };
    /// Pure white.
    pub const WHITE: Self = Self {
        h: 0.,
        s: 0.,
        l: 1.,
        a: 1.,
    };
    /// Transparent white.
    pub const TRANSPARENT_WHITE: Self = Self {
        h: 0.,
        s: 0.,
        l: 1.,
        a: 0.,
    };
    /// Transparent black.
    pub const TRANSPARENT_BLACK: Self = Self {
        h: 0.,
        s: 0.,
        l: 0.,
        a: 0.,
    };

    /// Creates an HSLA colour.
    pub const fn hsla(h: f32, s: f32, l: f32, a: f32) -> Self {
        Self { h, s, l, a }
    }

    /// Creates an opaque colour from a packed `0xRRGGBB` value.
    pub fn from_rgb_u32(hex: u32) -> Self {
        Self::from_rgba(Rgba::from_rgb_u32(hex))
    }

    /// Converts an [`Rgba`] colour to HSLA (matching `gpui::Hsla::from(Rgba)`).
    pub fn from_rgba(rgba: Rgba) -> Self {
        let r = rgba.r;
        let g = rgba.g;
        let b = rgba.b;
        let max = r.max(g.max(b));
        let min = r.min(g.min(b));
        let delta = max - min;
        let l = (max + min) / 2.;
        let s = if l == 0. || l == 1. {
            0.
        } else {
            (max - l) / l.min(1. - l)
        };
        let h = if delta == 0. {
            0.
        } else if max == r {
            ((g - b) / delta).rem_euclid(6.) / 6.
        } else if max == g {
            ((b - r) / delta + 2.) / 6.
        } else {
            ((r - g) / delta + 4.) / 6.
        };
        Self { h, s, l, a: rgba.a }
    }

    /// Converts this colour to [`Rgba`] (matching `gpui::Rgba::from(Hsla)`).
    pub fn to_rgba(self) -> Rgba {
        let h = self.h;
        let s = self.s;
        let l = self.l;
        let c = (1. - (2. * l - 1.).abs()) * s;
        let x = c * (1. - ((h * 6.) % 2. - 1.).abs());
        let m = l - c / 2.;
        let (r, g, b) = if h < 1. / 6. {
            (c, x, 0.)
        } else if h < 2. / 6. {
            (x, c, 0.)
        } else if h < 3. / 6. {
            (0., c, x)
        } else if h < 4. / 6. {
            (0., x, c)
        } else if h < 5. / 6. {
            (x, 0., c)
        } else {
            (c, 0., x)
        };
        Rgba {
            r: r + m,
            g: g + m,
            b: b + m,
            a: self.a,
        }
    }

    /// Packed opaque `0xRRGGBB` value.
    pub fn to_rgb_u32(self) -> u32 {
        self.to_rgba().to_rgb_u32()
    }

    /// Four 8-bit channels `[r, g, b, a]`.
    pub fn to_rgba_u8(self) -> [u8; 4] {
        self.to_rgba().to_rgba_u8()
    }

    /// Multiplies the alpha channel by `factor`.
    pub fn opacity(self, factor: f32) -> Self {
        Self {
            a: self.a * factor,
            ..self
        }
    }
}

/// Relative WCAG luminance of `color` in `0.0..=1.0`. Alpha is ignored.
pub fn luminance(color: Color) -> f32 {
    let rgba = color.to_rgba();
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgba.r) + 0.7152 * linear(rgba.g) + 0.0722 * linear(rgba.b)
}

/// WCAG contrast ratio between two colours, from 1 to 21. Alpha is ignored.
pub fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Linear interpolation in RGB, from `a` (amount 0) to `b` (amount 1).
pub fn mix(a: Color, b: Color, amount: f32) -> Color {
    let amount = amount.clamp(0., 1.);
    if amount == 0. {
        return a;
    }
    if amount == 1. {
        return b;
    }
    let (a, b) = (a.to_rgba(), b.to_rgba());
    let lerp = |x: f32, y: f32| x + (y - x) * amount;
    Color::from_rgba(Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    })
}

/// Shift lightness by `amount`, which may be negative.
pub fn lighten(color: Color, amount: f32) -> Color {
    Color {
        l: (color.l + amount).clamp(0., 1.),
        ..color
    }
}

/// Move `color` towards black or white until it reaches `minimum` contrast against `fill`.
pub fn ensure_contrast(color: Color, fill: Color, minimum: f32) -> Color {
    if contrast(color, fill) >= minimum {
        return color;
    }
    let target = if contrast(Color::BLACK, fill) >= contrast(Color::WHITE, fill) {
        Color::BLACK
    } else {
        Color::WHITE
    };
    (1..=40)
        .map(|step| mix(color, target, step as f32 / 40.))
        .find(|candidate| contrast(*candidate, fill) >= minimum)
        .unwrap_or(target)
}

/// Whether the interface is drawn light on dark or dark on light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Appearance {
    /// Dark text on light surfaces.
    Light,
    /// Light text on dark surfaces; the default for media and creative tools.
    #[default]
    Dark,
}

impl Appearance {
    /// Both appearances, in the order a picker offers them.
    pub const ALL: [Self; 2] = [Self::Light, Self::Dark];

    /// Whether this is [`Appearance::Dark`].
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    /// Name shown in pickers.
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// The design candidates. Each is a complete direction, not just a palette: it fixes the shape
/// language, the density, how chrome is layered and how primary actions are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Pro-app density after Logic Pro and Final Cut Pro: graphite chrome, small radii, compact
    /// controls, bezel highlights and a system-blue accent. Built for long sessions in front of
    /// a timeline.
    Studio,
    /// After Apple's Liquid Glass: translucent, blurred chrome floating over content, capsule
    /// controls and generous radii. The adopted direction, and the default.
    #[default]
    Glass,
    /// After zeron: near-black monochrome, hairline alpha borders, solid white primary buttons
    /// and a single violet accent kept for the AI and selection. The most editorial of the three.
    Mono,
}

impl Direction {
    /// Every candidate, in the order a picker offers them.
    pub const ALL: [Self; 3] = [Self::Studio, Self::Glass, Self::Mono];

    /// Stable identifier for preference files.
    pub fn id(self) -> &'static str {
        match self {
            Self::Studio => "studio",
            Self::Glass => "glass",
            Self::Mono => "mono",
        }
    }

    /// Name shown in pickers.
    pub fn label(self) -> &'static str {
        match self {
            Self::Studio => "Studio",
            Self::Glass => "Glass",
            Self::Mono => "Mono",
        }
    }

    /// Parse an identifier written by [`Direction::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|direction| direction.id() == id)
    }
}

/// How chrome surfaces (sidebars, toolbars, panels) are filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// Solid fills; the window draws its own opaque background.
    Opaque,
    /// Translucent fills over a blurred window. Content areas stay opaque.
    Translucent,
}

/// How the one primary action in a group is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimaryStyle {
    /// Filled with the accent colour.
    Accent,
    /// Filled with the foreground colour (white on dark, near-black on light).
    Solid,
}

/// Colours for an embedded terminal emulator derived from the active palette.
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalPalette {
    /// Terminal viewport fill.
    pub background: Color,
    /// Default cell foreground text.
    pub foreground: Color,
    /// Caret / block cursor colour.
    pub cursor: Color,
    /// Text selection wash.
    pub selection: Color,
    /// The 16 standard and bright ANSI slots (0..=15).
    pub ansi: [Color; 16],
}

/// Semantic colours for every surface, text role, signal, plot and terminal.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    /// Behind everything; also the fill of content canvases such as a timeline.
    pub background: Color,
    /// Sidebars, title bar and toolbars. Translucent under [`Material::Translucent`].
    pub chrome: Color,
    /// Standard panel surface.
    pub surface: Color,
    /// Cards, list groups and message bubbles drawn on a panel.
    pub elevated: Color,
    /// Menus, popovers, tooltips and dialogs.
    pub overlay: Color,
    /// Laid over the whole window behind a modal dialog.
    pub scrim: Color,
    /// Recessed wells: text fields, meters, slider tracks, lanes.
    pub sunken: Color,
    /// Fill of an ordinary (secondary) button.
    pub control: Color,
    /// Translucent wash laid over a control under the pointer.
    pub hover: Color,
    /// Translucent wash laid over a control while pressed.
    pub pressed: Color,
    /// Background of a selected row or tab.
    pub selected: Color,
    /// Hairline border around controls and panels.
    pub border: Color,
    /// Border for emphasis and for controls that must read as editable.
    pub border_strong: Color,
    /// Divider between sections inside a panel.
    pub separator: Color,
    /// One-pixel highlight on the top edge of raised controls.
    pub highlight: Color,
    /// Keyboard focus ring.
    pub focus_ring: Color,
    /// Behind selected text.
    pub selection: Color,

    /// Primary text.
    pub text: Color,
    /// Secondary text, at least 4.5:1 on every surface.
    pub text_muted: Color,
    /// Captions and placeholders that should recede.
    pub text_faint: Color,
    /// Text of a disabled control.
    pub text_disabled: Color,

    /// The interactive accent.
    pub accent: Color,
    /// Accent under the pointer.
    pub accent_hover: Color,
    /// Accent-coloured text, at least 4.5:1 on the standard surface.
    pub accent_text: Color,
    /// Low-alpha accent for large selected areas.
    pub accent_wash: Color,
    /// Text drawn on an accent fill.
    pub on_accent: Color,
    /// Foreground-coloured fill for [`PrimaryStyle::Solid`] buttons.
    pub solid: Color,
    /// Text on [`Palette::solid`].
    pub on_solid: Color,

    /// Something succeeded or is live.
    pub success: Color,
    /// Something deserves attention, but nothing failed.
    pub warning: Color,
    /// Something failed, or will destroy work.
    pub danger: Color,
    /// Neutral information.
    pub info: Color,
    /// Low-alpha washes behind the four signal colours.
    pub success_wash: Color,
    /// See [`Palette::success_wash`].
    pub warning_wash: Color,
    /// See [`Palette::success_wash`].
    pub danger_wash: Color,
    /// See [`Palette::success_wash`].
    pub info_wash: Color,

    /// The AI's identity colour.
    pub agent: Color,
    /// Low-alpha agent colour behind AI-authored content.
    pub agent_wash: Color,
    /// Three stops of the agent gradient.
    pub agent_gradient: [Color; 3],
    /// Background of the person's own chat messages.
    pub user_bubble: Color,
    /// Text on [`Palette::user_bubble`].
    pub on_user_bubble: Color,

    /// Transport and recording colours for creator tools.
    pub record: Color,
    /// Playhead and "playing" indicators.
    pub playhead: Color,
    /// Meter fill, from safe to clipping.
    pub meter: [Color; 3],

    /// Distinct colours for plotted series.
    pub series: [Color; 4],
    /// Sequential ramp for intensity (spectrograms, heat maps).
    pub heat: [Color; 5],
    /// Major grid lines in plots.
    pub grid: Color,
    /// Minor grid lines in plots.
    pub grid_faint: Color,
    /// Colours for node-graph ports and wires.
    pub ports: [Color; 5],

    /// Liquid-metal finish reflection stops.
    pub metal: [Color; 9],
    /// Shadow colour; alpha is applied per elevation level.
    pub shadow: Color,
    /// Embedded terminal palette.
    pub terminal: TerminalPalette,
}

/// Corner radii in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeTokens {
    /// Badges, checkboxes, small marks.
    pub radius_xs: f32,
    /// Controls: buttons, fields, segmented controls.
    pub radius_sm: f32,
    /// Cards, list groups, message bubbles.
    pub radius_md: f32,
    /// Panels, popovers, the composer.
    pub radius_lg: f32,
    /// Floating windows and sheets.
    pub radius_xl: f32,
    /// Draw buttons and segmented controls as capsules instead of [`ShapeTokens::radius_sm`].
    pub capsule_controls: bool,
    /// Lift raised controls off the surface with a top-lit bezel and a low shadow.
    pub bezel_controls: bool,
}

/// Control and chrome heights in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DensityTokens {
    /// Dense toolbar and inspector controls.
    pub control_sm: f32,
    /// Standard buttons and fields.
    pub control_md: f32,
    /// Prominent actions and welcome choices.
    pub control_lg: f32,
    /// List, sidebar and menu row height.
    pub row: f32,
    /// Horizontal padding inside a standard control.
    pub control_padding: f32,
    /// Padding inside cards and panels.
    pub panel_padding: f32,
    /// Toolbar height.
    pub toolbar: f32,
    /// Window title bar height.
    pub title_bar: f32,
    /// Status bar height.
    pub status_bar: f32,
    /// Maximum width of a settings form column.
    pub form_width: f32,
    /// Width at which a split layout places panes side by side.
    pub split_width: f32,
    /// Width at which a sidebar stays visible beside content.
    pub sidebar_width: f32,
}

/// The spacing scale in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpacingTokens {
    /// Optical correction (2 px).
    pub xxs: f32,
    /// Parts of one control (4 px).
    pub xs: f32,
    /// Closely related controls (8 px).
    pub sm: f32,
    /// One content group (12 px).
    pub md: f32,
    /// Separate groups in one section (16 px).
    pub lg: f32,
    /// Separate sections (24 px).
    pub xl: f32,
    /// Major region boundaries (32 px).
    pub xxl: f32,
}

/// Type sizes (logical pixels) and weights (CSS/OpenType 100..=900).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScaleTokens {
    /// Captions, badges, timestamps.
    pub size_xs: f32,
    /// Secondary labels and compact controls.
    pub size_sm: f32,
    /// Body text and standard controls.
    pub size_md: f32,
    /// Section and panel headings.
    pub size_lg: f32,
    /// View titles.
    pub size_xl: f32,
    /// Hero figures and display numbers.
    pub size_display: f32,
    /// Weight for headings (e.g. `500.0` medium or `600.0` semibold).
    pub heading_weight: f32,
    /// Weight for control labels (`500.0` medium).
    pub label_weight: f32,
}

/// One drop shadow layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowSpec {
    /// Shadow colour with alpha applied.
    pub color: Color,
    /// Horizontal offset in logical pixels.
    pub offset_x: f32,
    /// Vertical offset in logical pixels.
    pub offset_y: f32,
    /// Blur radius in logical pixels.
    pub blur_radius: f32,
    /// Spread radius in logical pixels.
    pub spread_radius: f32,
}

/// Drop shadows for three elevation tiers.
#[derive(Clone, Debug, PartialEq)]
pub struct ElevationTokens {
    /// Raised controls and cards.
    pub low: Vec<ShadowSpec>,
    /// Popovers and menus.
    pub medium: Vec<ShadowSpec>,
    /// Dialogs and floating panels.
    pub high: Vec<ShadowSpec>,
}

/// Complete framework-independent token set for one `(Direction, Appearance)` theme.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeTokens {
    /// Design candidate.
    pub direction: Direction,
    /// Light or dark.
    pub appearance: Appearance,
    /// Whether chrome is translucent.
    pub material: Material,
    /// How primary actions are filled.
    pub primary_style: PrimaryStyle,
    /// Semantic colours.
    pub colors: Palette,
    /// Corner radii.
    pub shape: ShapeTokens,
    /// Control and chrome heights.
    pub density: DensityTokens,
    /// Spacing scale.
    pub spacing: SpacingTokens,
    /// Type scale.
    pub typography: TypeScaleTokens,
    /// Drop shadows.
    pub elevation: ElevationTokens,
}

impl Default for ThemeTokens {
    fn default() -> Self {
        Self::new(Direction::default(), Appearance::default())
    }
}

struct Seeds {
    background: u32,
    chrome: u32,
    surface: u32,
    elevated: u32,
    text: u32,
    muted: u32,
    accent: u32,
    agent: [u32; 3],
    success: u32,
    warning: u32,
    danger: u32,
    info: u32,
    chrome_alpha: f32,
}

impl ThemeTokens {
    /// Derives the complete token set for `(direction, appearance)`.
    pub fn new(direction: Direction, appearance: Appearance) -> Self {
        let seeds = seeds(direction, appearance);
        let material = match direction {
            Direction::Glass => Material::Translucent,
            Direction::Studio | Direction::Mono => Material::Opaque,
        };
        let primary_style = match direction {
            Direction::Mono => PrimaryStyle::Solid,
            Direction::Studio | Direction::Glass => PrimaryStyle::Accent,
        };
        Self {
            direction,
            appearance,
            material,
            primary_style,
            colors: palette(&seeds, direction, appearance, material),
            shape: shape(direction),
            density: density(direction),
            spacing: SpacingTokens {
                xxs: 2.,
                xs: 4.,
                sm: 8.,
                md: 12.,
                lg: 16.,
                xl: 24.,
                xxl: 32.,
            },
            typography: typography(direction),
            elevation: elevation(direction, appearance),
        }
    }

    /// Scales type, spacing, control sizes and radii together by `factor` (clamped to `0.5..=3.0`).
    pub fn zoomed(mut self, factor: f32) -> Self {
        let factor = factor.clamp(0.5, 3.);
        for size in [
            &mut self.typography.size_xs,
            &mut self.typography.size_sm,
            &mut self.typography.size_md,
            &mut self.typography.size_lg,
            &mut self.typography.size_xl,
            &mut self.typography.size_display,
        ] {
            *size *= factor;
        }
        for size in [
            &mut self.density.control_sm,
            &mut self.density.control_md,
            &mut self.density.control_lg,
            &mut self.density.row,
            &mut self.density.control_padding,
            &mut self.density.panel_padding,
            &mut self.density.toolbar,
            &mut self.density.title_bar,
            &mut self.density.status_bar,
            &mut self.density.form_width,
            &mut self.density.split_width,
            &mut self.density.sidebar_width,
        ] {
            *size *= factor;
        }
        for size in [
            &mut self.spacing.xxs,
            &mut self.spacing.xs,
            &mut self.spacing.sm,
            &mut self.spacing.md,
            &mut self.spacing.lg,
            &mut self.spacing.xl,
            &mut self.spacing.xxl,
        ] {
            *size *= factor;
        }
        for radius in [
            &mut self.shape.radius_xs,
            &mut self.shape.radius_sm,
            &mut self.shape.radius_md,
            &mut self.shape.radius_lg,
            &mut self.shape.radius_xl,
        ] {
            *radius *= factor;
        }
        self
    }

    /// Lifts interactive control and row heights to touch minimums (44 px rows and medium
    /// controls) for tablet and mobile surfaces.
    pub fn touch(mut self) -> Self {
        self.density.control_sm = self.density.control_sm.max(36.);
        self.density.control_md = self.density.control_md.max(44.);
        self.density.control_lg = self.density.control_lg.max(48.);
        self.density.row = self.density.row.max(44.);
        self.density.toolbar = self.density.toolbar.max(52.);
        self.density.title_bar = self.density.title_bar.max(48.);
        self.density.control_padding = self.density.control_padding.max(14.);
        self
    }

    /// Radius of a surface nested `inset` inside one of radius `outer`.
    pub fn concentric(outer: f32, inset: f32) -> f32 {
        (outer - inset).max(0.)
    }

    /// Radius for a control of the given `height`, honouring [`ShapeTokens::capsule_controls`].
    pub fn control_radius(&self, height: f32) -> f32 {
        if self.shape.capsule_controls {
            height / 2.
        } else {
            self.shape.radius_sm
        }
    }

    /// Readable text colour on `fill`: whichever of black and white contrasts more.
    pub fn text_on(&self, fill: Color) -> Color {
        if contrast(Color::WHITE, fill) >= contrast(Color::BLACK, fill) {
            Color::WHITE
        } else {
            Color::hsla(0., 0., 0.08, 1.)
        }
    }

    /// All six shipped themes: three directions, each light then dark.
    pub fn all() -> impl Iterator<Item = ThemeTokens> {
        Direction::ALL.into_iter().flat_map(|direction| {
            Appearance::ALL
                .into_iter()
                .map(move |appearance| ThemeTokens::new(direction, appearance))
        })
    }

    /// Stable categorical colour for `index`, stepping by the golden angle and avoiding the
    /// agent's hue while clearing 3:1 contrast against surfaces.
    pub fn categorical(&self, index: usize) -> Color {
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
        let color = Color::hsla(hue, saturation, (lightness + tier).clamp(0.2, 0.85), 1.);
        [colors.background, colors.surface, colors.elevated]
            .iter()
            .fold(color, |color, &fill| ensure_contrast(color, fill, 3.0))
    }

    /// Display name, for example `"Glass Dark"`.
    pub fn name(&self) -> String {
        format!("{} {}", self.direction.label(), self.appearance.label())
    }
}

fn seeds(direction: Direction, appearance: Appearance) -> Seeds {
    const APPLE_AGENT_DARK: [u32; 3] = [0xff9f45, 0xf05bb5, 0x7d7aff];
    const APPLE_AGENT_LIGHT: [u32; 3] = [0xe5761c, 0xd23c96, 0x5a55e8];
    match (direction, appearance) {
        (Direction::Studio, Appearance::Dark) => Seeds {
            background: 0x1b1b1d,
            chrome: 0x2a2a2d,
            surface: 0x232325,
            elevated: 0x303034,
            text: 0xececee,
            muted: 0xa3a3a8,
            accent: 0x0a84ff,
            agent: APPLE_AGENT_DARK,
            success: 0x32d74b,
            warning: 0xffd60a,
            danger: 0xff453a,
            info: 0x64d2ff,
            chrome_alpha: 1.,
        },
        (Direction::Studio, Appearance::Light) => Seeds {
            background: 0xe9e9eb,
            chrome: 0xdcdcdf,
            surface: 0xf4f4f6,
            elevated: 0xffffff,
            text: 0x1d1d1f,
            muted: 0x5b5b61,
            accent: 0x007aff,
            agent: APPLE_AGENT_LIGHT,
            success: 0x248a3d,
            warning: 0xb25000,
            danger: 0xd70015,
            info: 0x0071a4,
            chrome_alpha: 1.,
        },
        (Direction::Glass, Appearance::Dark) => Seeds {
            background: 0x16161a,
            chrome: 0x2c2c32,
            surface: 0x1e1e23,
            elevated: 0x2a2a30,
            text: 0xf5f5f7,
            muted: 0xa8a8b0,
            accent: 0x0a84ff,
            agent: APPLE_AGENT_DARK,
            success: 0x30d158,
            warning: 0xffd60a,
            danger: 0xff453a,
            info: 0x64d2ff,
            chrome_alpha: 0.42,
        },
        (Direction::Glass, Appearance::Light) => Seeds {
            background: 0xf5f5f7,
            chrome: 0xf9f9fb,
            surface: 0xffffff,
            elevated: 0xffffff,
            text: 0x1d1d1f,
            muted: 0x5e5e66,
            accent: 0x0071e3,
            agent: APPLE_AGENT_LIGHT,
            success: 0x248a3d,
            warning: 0xb25000,
            danger: 0xd70015,
            info: 0x0071a4,
            chrome_alpha: 0.5,
        },
        (Direction::Mono, Appearance::Dark) => Seeds {
            background: 0x060606,
            chrome: 0x0d0d0d,
            surface: 0x0e0e0e,
            elevated: 0x161618,
            text: 0xe8e8ea,
            muted: 0xa9a9ae,
            accent: 0x8b7cf6,
            agent: [0xa78bfa, 0x8b7cf6, 0x6d5ff0],
            success: 0x34d399,
            warning: 0xfacc15,
            danger: 0xf87171,
            info: 0x60a5fa,
            chrome_alpha: 1.,
        },
        (Direction::Mono, Appearance::Light) => Seeds {
            background: 0xffffff,
            chrome: 0xf3f3f5,
            surface: 0xffffff,
            elevated: 0xf7f7f9,
            text: 0x303035,
            muted: 0x62626a,
            accent: 0x5b43e8,
            agent: [0x7c5cf0, 0x5b43e8, 0x4630c9],
            success: 0x15803d,
            warning: 0xa16207,
            danger: 0xdc2626,
            info: 0x2563eb,
            chrome_alpha: 1.,
        },
    }
}

fn palette(
    seeds: &Seeds,
    direction: Direction,
    appearance: Appearance,
    material: Material,
) -> Palette {
    let dark = appearance.is_dark();
    let c = Color::from_rgb_u32;
    let background = c(seeds.background);
    let surface = c(seeds.surface);
    let elevated = c(seeds.elevated);
    let text = c(seeds.text);
    let chrome = match material {
        Material::Opaque => c(seeds.chrome),
        Material::Translucent => c(seeds.chrome).opacity(seeds.chrome_alpha),
    };
    let tone = if dark { Color::WHITE } else { Color::BLACK };
    let overlay = if dark {
        mix(elevated, Color::WHITE, 0.04)
    } else {
        Color::WHITE
    };
    let sunken = if dark {
        mix(background, Color::BLACK, 0.25)
    } else {
        mix(surface, Color::BLACK, 0.045)
    };
    let control = match (direction, material) {
        (Direction::Glass, Material::Translucent) => tone.opacity(if dark { 0.10 } else { 0.05 }),
        _ => elevated,
    };

    let surfaces = [background, surface, elevated, overlay];
    let muted = surfaces.iter().fold(c(seeds.muted), |color, &fill| {
        ensure_contrast(color, fill, 4.5)
    });

    let accent = ensure_contrast(c(seeds.accent), surface, 3.0);
    let accent_text = surfaces
        .iter()
        .fold(accent, |color, &fill| ensure_contrast(color, fill, 4.5));
    let on_accent = if contrast(Color::WHITE, accent) >= 3.0 {
        Color::WHITE
    } else {
        Color::hsla(0., 0., 0.08, 1.)
    };
    let solid = if dark { c(0xebebef) } else { c(0x232328) };
    let signal = |value: u32| {
        surfaces
            .iter()
            .fold(c(value), |color, &fill| ensure_contrast(color, fill, 3.0))
    };
    let success = signal(seeds.success);
    let warning = signal(seeds.warning);
    let danger = signal(seeds.danger);
    let info = signal(seeds.info);
    let rose = signal(if dark { 0xff6fae } else { 0xc2185b });
    let wash = if dark { 0.18 } else { 0.11 };
    let agent = seeds.agent.map(c);
    let agent_main = ensure_contrast(agent[1], surface, 3.0);
    let user_bubble = match direction {
        Direction::Mono => mix(elevated, text, if dark { 0.06 } else { 0.04 }),
        Direction::Studio | Direction::Glass => accent,
    };
    let on_user_bubble = match direction {
        Direction::Mono => text,
        Direction::Studio | Direction::Glass => on_accent,
    };

    Palette {
        background,
        chrome,
        surface,
        elevated,
        overlay,
        scrim: Color::BLACK.opacity(if dark { 0.5 } else { 0.28 }),
        sunken,
        control,
        hover: tone.opacity(if dark { 0.08 } else { 0.05 }),
        pressed: tone.opacity(if dark { 0.14 } else { 0.10 }),
        selected: match direction {
            Direction::Mono => tone.opacity(if dark { 0.10 } else { 0.07 }),
            Direction::Studio | Direction::Glass => accent.opacity(if dark { 0.28 } else { 0.16 }),
        },
        border: tone.opacity(if dark { 0.10 } else { 0.12 }),
        border_strong: tone.opacity(if dark { 0.18 } else { 0.22 }),
        separator: tone.opacity(if dark { 0.07 } else { 0.08 }),
        highlight: match direction {
            Direction::Studio => Color::WHITE.opacity(if dark { 0.07 } else { 0.7 }),
            Direction::Glass => Color::WHITE.opacity(if dark { 0.16 } else { 0.85 }),
            Direction::Mono => Color::TRANSPARENT_WHITE,
        },
        focus_ring: accent.opacity(0.55),
        selection: accent.opacity(if dark { 0.38 } else { 0.24 }),
        text,
        text_muted: muted,
        text_faint: mix(muted, surface, 0.28),
        text_disabled: text.opacity(0.32),
        accent,
        accent_hover: if dark {
            lighten(accent, 0.06)
        } else {
            lighten(accent, -0.06)
        },
        accent_text,
        accent_wash: accent.opacity(wash),
        on_accent,
        solid,
        on_solid: if dark { c(0x0b0b0c) } else { Color::WHITE },
        success,
        warning,
        danger,
        info,
        success_wash: success.opacity(wash),
        warning_wash: warning.opacity(wash),
        danger_wash: danger.opacity(wash),
        info_wash: info.opacity(wash),
        agent: agent_main,
        agent_wash: agent_main.opacity(if dark { 0.14 } else { 0.08 }),
        agent_gradient: agent,
        user_bubble,
        on_user_bubble,
        record: danger,
        playhead: match direction {
            Direction::Studio if dark => c(0xf2f2f2),
            _ => accent,
        },
        meter: [success, warning, danger],
        series: [accent, agent_main, success, warning],
        heat: if dark {
            [
                sunken,
                mix(sunken, accent, 0.45),
                accent,
                mix(accent, warning, 0.7),
                mix(warning, Color::WHITE, 0.6),
            ]
        } else {
            [
                sunken,
                mix(sunken, accent, 0.3),
                accent,
                mix(accent, danger, 0.6),
                mix(warning, danger, 0.3),
            ]
        },
        grid: tone.opacity(if dark { 0.12 } else { 0.14 }),
        grid_faint: tone.opacity(if dark { 0.05 } else { 0.06 }),
        ports: [
            match direction {
                Direction::Mono => muted,
                Direction::Studio | Direction::Glass => accent,
            },
            success,
            warning,
            info,
            rose,
        ],
        metal: metal_seeds(direction).map(c),
        shadow: Color::BLACK,
        terminal: terminal_palette(
            if dark { sunken } else { surface },
            text,
            muted,
            accent,
            danger,
            success,
            warning,
            info,
            agent_main,
            dark,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn terminal_palette(
    background: Color,
    foreground: Color,
    muted: Color,
    accent: Color,
    danger: Color,
    success: Color,
    warning: Color,
    info: Color,
    agent: Color,
    dark: bool,
) -> TerminalPalette {
    let readable = |color: Color| ensure_contrast(color, background, 4.5);
    let bright = |color: Color| {
        let shifted = if dark {
            lighten(color, 0.08)
        } else {
            lighten(color, -0.08)
        };
        ensure_contrast(shifted, background, 4.5)
    };
    let black = if dark {
        lighten(background, 0.04)
    } else {
        foreground
    };
    let bright_black = muted;
    let white = if dark {
        foreground
    } else {
        lighten(background, -0.08)
    };
    let bright_white = if dark {
        Color::WHITE
    } else {
        lighten(background, -0.14)
    };
    let red = readable(danger);
    let green = readable(success);
    let yellow = readable(warning);
    let blue = readable(accent);
    let magenta = readable(agent);
    let cyan = readable(info);
    TerminalPalette {
        background,
        foreground,
        cursor: accent,
        selection: accent.opacity(if dark { 0.28 } else { 0.22 }),
        ansi: [
            black,
            red,
            green,
            yellow,
            blue,
            magenta,
            cyan,
            white,
            bright_black,
            bright(red),
            bright(green),
            bright(yellow),
            bright(blue),
            bright(magenta),
            bright(cyan),
            bright_white,
        ],
    }
}

fn metal_seeds(direction: Direction) -> [u32; 9] {
    match direction {
        Direction::Studio => [
            0xa9b2bc, 0xdde3e9, 0x9aa2ab, 0xe39a5c, 0x15181c, 0x4f8fe8, 0x2e3339, 0x687078,
            0xa8afb6,
        ],
        Direction::Glass => [
            0xc6cfd9, 0xf6f8fb, 0xb4bcc6, 0xf3ad76, 0x1b1f25, 0x5aa6ff, 0x3a4048, 0x7f8790,
            0xd0d5db,
        ],
        Direction::Mono => [
            0x70747a, 0xc4c7cb, 0x6a6e73, 0xf29cc4, 0x060607, 0x86ddff, 0x141517, 0x2e3033,
            0x7a7d81,
        ],
    }
}

fn shape(direction: Direction) -> ShapeTokens {
    match direction {
        Direction::Studio => ShapeTokens {
            radius_xs: 3.,
            radius_sm: 5.,
            radius_md: 7.,
            radius_lg: 9.,
            radius_xl: 12.,
            capsule_controls: false,
            bezel_controls: true,
        },
        Direction::Glass => ShapeTokens {
            radius_xs: 5.,
            radius_sm: 9.,
            radius_md: 14.,
            radius_lg: 20.,
            radius_xl: 26.,
            capsule_controls: true,
            bezel_controls: false,
        },
        Direction::Mono => ShapeTokens {
            radius_xs: 4.,
            radius_sm: 7.,
            radius_md: 10.,
            radius_lg: 14.,
            radius_xl: 18.,
            capsule_controls: false,
            bezel_controls: false,
        },
    }
}

fn density(direction: Direction) -> DensityTokens {
    match direction {
        Direction::Studio => DensityTokens {
            control_sm: 20.,
            control_md: 24.,
            control_lg: 30.,
            row: 26.,
            control_padding: 9.,
            panel_padding: 10.,
            toolbar: 40.,
            title_bar: 32.,
            status_bar: 24.,
            form_width: 640.,
            split_width: 768.,
            sidebar_width: 720.,
        },
        Direction::Glass => DensityTokens {
            control_sm: 24.,
            control_md: 30.,
            control_lg: 38.,
            row: 32.,
            control_padding: 14.,
            panel_padding: 16.,
            toolbar: 52.,
            title_bar: 40.,
            status_bar: 28.,
            form_width: 720.,
            split_width: 768.,
            sidebar_width: 720.,
        },
        Direction::Mono => DensityTokens {
            control_sm: 22.,
            control_md: 28.,
            control_lg: 34.,
            row: 30.,
            control_padding: 11.,
            panel_padding: 14.,
            toolbar: 44.,
            title_bar: 36.,
            status_bar: 26.,
            form_width: 680.,
            split_width: 768.,
            sidebar_width: 720.,
        },
    }
}

fn typography(direction: Direction) -> TypeScaleTokens {
    let (xs, sm, md, lg, xl) = match direction {
        Direction::Studio => (10.5, 11.5, 12.5, 14., 17.),
        Direction::Glass => (11., 12., 13.5, 16., 21.),
        Direction::Mono => (11., 12., 13., 15., 19.),
    };
    TypeScaleTokens {
        size_xs: xs,
        size_sm: sm,
        size_md: md,
        size_lg: lg,
        size_xl: xl,
        size_display: 28.,
        heading_weight: match direction {
            Direction::Mono => 500.,
            Direction::Studio | Direction::Glass => 600.,
        },
        label_weight: 500.,
    }
}

fn elevation(direction: Direction, appearance: Appearance) -> ElevationTokens {
    let strength = match (direction, appearance.is_dark()) {
        (Direction::Mono, true) => 0.55,
        (_, true) => 0.42,
        (Direction::Glass, false) => 0.10,
        (_, false) => 0.14,
    };
    let shadow = |y: f32, blur: f32, alpha: f32| ShadowSpec {
        color: Color::hsla(0., 0., 0., alpha * strength),
        offset_x: 0.,
        offset_y: y,
        blur_radius: blur,
        spread_radius: 0.,
    };
    ElevationTokens {
        low: vec![shadow(1., 2., 0.6)],
        medium: vec![shadow(4., 12., 0.7), shadow(1., 3., 0.4)],
        high: vec![shadow(16., 40., 0.9), shadow(2., 8., 0.4)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_u32_round_trips_through_hsla() {
        for hex in [0x000000, 0xffffff, 0x16161a, 0x0a84ff, 0xf05bb5, 0x30d158] {
            assert_eq!(Color::from_rgb_u32(hex).to_rgb_u32(), hex);
        }
    }

    #[test]
    fn text_and_terminal_contrast_hold_across_all_six_themes() {
        for theme in ThemeTokens::all() {
            let c = &theme.colors;
            for fill in [c.background, c.surface, c.elevated, c.overlay] {
                assert!(contrast(c.text, fill) >= 7.0, "{}", theme.name());
                assert!(contrast(c.text_muted, fill) >= 4.5, "{}", theme.name());
                assert!(contrast(c.accent_text, fill) >= 4.5, "{}", theme.name());
            }
            for slot in [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14] {
                assert!(
                    contrast(c.terminal.ansi[slot], c.terminal.background) >= 4.5,
                    "{} ansi[{slot}]",
                    theme.name()
                );
            }
        }
    }

    #[test]
    fn glass_dark_exposes_packed_rgb_values_for_non_gpui_frontends() {
        let glass = ThemeTokens::new(Direction::Glass, Appearance::Dark);
        assert_eq!(glass.colors.background.to_rgb_u32(), 0x16161a);
        assert_eq!(glass.colors.text.to_rgb_u32(), 0xf5f5f7);
        assert_eq!(glass.colors.accent.to_rgb_u32(), 0x0a84ff);
    }

    #[test]
    fn touch_density_meets_minimum_targets() {
        for theme in ThemeTokens::all() {
            let touch = theme.touch();
            assert!(touch.density.control_md >= 44.);
            assert!(touch.density.row >= 44.);
            assert!(touch.density.control_lg >= 48.);
        }
    }
}
