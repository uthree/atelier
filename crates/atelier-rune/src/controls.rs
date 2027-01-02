//! Atelier container and creator controls: [`Card`], [`ListItem`], [`OptionCard`],
//! [`Rating`], and [`Knob`].

use rune::{Cursor, El, IntoPressHandler, TextStyle, Tx, TxHandler, col, el, icon, row, text};
use rune_kit::Kit;

use crate::icons::IconName;
use crate::theme::atelier;

/// Elevated surface container (`Card`) with Atelier radius, border, and panel padding.
pub struct Card {
    title: Option<String>,
    subtitle: Option<String>,
    children: Vec<El>,
    padded: bool,
}

impl Card {
    /// Creates an empty padded card.
    pub fn new() -> Self {
        Self {
            title: None,
            subtitle: None,
            children: Vec::new(),
            padded: true,
        }
    }

    /// Sets an optional card heading.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets an optional subtitle beneath the heading.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Removes default inner padding (for edge-to-edge lists or canvases).
    pub fn flush(mut self) -> Self {
        self.padded = false;
        self
    }

    /// Appends a child element.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    /// Builds the card element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut card = crate::theme::apply_shadows(
            col()
                .w_full()
                .radius(at.shape.radius_lg)
                .fill(at.elevated)
                .border(at.hairline, at.border)
                .gap(at.spacing.sm),
            &k.elevation.raised,
        );
        if self.padded {
            card = card.padding(at.density.panel_padding);
        }
        if self.title.is_some() || self.subtitle.is_some() {
            let mut head = col().gap(at.spacing.xxs);
            if let Some(t) = self.title {
                head = head.child(
                    text(t)
                        .font(TextStyle::new(
                            at.typography.size_lg,
                            at.typography.heading_weight,
                        ))
                        .color(at.text),
                );
            }
            if let Some(sub) = self.subtitle {
                head = head.child(
                    text(sub)
                        .wrap()
                        .font(TextStyle::new(at.typography.size_sm, 400.0))
                        .color(at.text_muted),
                );
            }
            card = card.child(head);
        }
        for child in self.children {
            card = card.child(child);
        }
        card
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

/// Selectable list row (`ListItem`) sized to `density.row` (44 pt+ in touch mode).
pub struct ListItem {
    title: String,
    subtitle: Option<String>,
    icon: Option<IconName>,
    trailing: Option<El>,
    selected: bool,
    on_press: Option<TxHandler>,
}

impl ListItem {
    /// Creates a list item.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            icon: None,
            trailing: None,
            selected: false,
            on_press: None,
        }
    }

    /// Sets an optional secondary line.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Sets an optional leading icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets a trailing accessory element.
    pub fn trailing(mut self, trailing: El) -> Self {
        self.trailing = Some(trailing);
        self
    }

    /// Marks the row as selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Installs a press handler.
    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_press = Some(handler.into_tx_handler());
        self
    }

    /// Builds the list item element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let fill = if self.selected {
            at.selected
        } else {
            rune::Color::TRANSPARENT
        };
        let ink = if self.selected {
            at.accent_text
        } else {
            at.text
        };

        let mut text_col = col().grow(1.0).min_w(0.0).gap(1.0).child(
            text(self.title)
                .truncate()
                .font(TextStyle::new(
                    at.typography.size_md,
                    if self.selected {
                        at.typography.label_weight
                    } else {
                        400.0
                    },
                ))
                .color(ink),
        );
        if let Some(sub) = self.subtitle {
            text_col = text_col.child(
                text(sub)
                    .truncate()
                    .font(TextStyle::new(at.typography.size_xs, 400.0))
                    .color(at.text_muted),
            );
        }

        let mut item = row()
            .w_full()
            .min_h(at.density.row)
            .center_y()
            .px(at.spacing.sm)
            .py(at.spacing.xs)
            .gap(at.spacing.sm)
            .radius(at.shape.radius_md)
            .fill(fill)
            .hover_fill(if self.selected { at.selected } else { at.hover })
            .press_fill(at.pressed)
            .role("listitem")
            .a11y_selected(self.selected)
            .focusable(true)
            .cursor(Cursor::Pointer);

        if let Some(ic) = self.icon {
            item = item.child(icon(ic.icon(), 15.0).color(if self.selected {
                at.accent_text
            } else {
                at.text_muted
            }));
        }
        item = item.child(text_col);
        if let Some(t) = self.trailing {
            item = item.child(t);
        }
        if let Some(handler) = self.on_press {
            item = item.on_press(handler);
        }
        item
    }
}

/// Selectable choice card (`OptionCard`) for onboarding, theme pickers, or mode selectors.
pub struct OptionCard {
    title: String,
    description: Option<String>,
    icon: Option<IconName>,
    selected: bool,
    on_press: Option<TxHandler>,
}

impl OptionCard {
    /// Creates an option card.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: None,
            icon: None,
            selected: false,
            on_press: None,
        }
    }

    /// Sets the secondary description text.
    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Sets a leading icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Marks the card as selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Installs a press handler.
    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_press = Some(handler.into_tx_handler());
        self
    }

    /// Builds the option card element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let fill = if self.selected {
            at.accent_wash
        } else {
            at.elevated
        };
        let border = if self.selected { at.accent } else { at.border };
        let mut content = col().grow(1.0).min_w(0.0).gap(at.spacing.xxs).child(
            text(self.title)
                .font(TextStyle::new(
                    at.typography.size_md,
                    at.typography.heading_weight,
                ))
                .color(if self.selected {
                    at.accent_text
                } else {
                    at.text
                }),
        );
        if let Some(desc) = self.description {
            content = content.child(
                text(desc)
                    .wrap()
                    .font(TextStyle::new(at.typography.size_sm, 400.0))
                    .color(at.text_muted),
            );
        }

        let mut card = row()
            .w_full()
            .center_y()
            .padding(at.spacing.md)
            .gap(at.spacing.sm)
            .radius(at.shape.radius_md)
            .fill(fill)
            .border(if self.selected { 1.5 } else { at.hairline }, border)
            .hover_fill(if self.selected {
                at.accent_wash
            } else {
                at.hover
            })
            .role("option")
            .a11y_selected(self.selected)
            .focusable(true)
            .cursor(Cursor::Pointer);
        if let Some(ic) = self.icon {
            card = card.child(icon(ic.icon(), 18.0).color(if self.selected {
                at.accent_text
            } else {
                at.text_muted
            }));
        }
        card = card.child(content);
        if let Some(handler) = self.on_press {
            card = card.on_press(handler);
        }
        card
    }
}

/// Computes the next rating after pressing star `pressed` (1-based): pressing the currently
/// selected star clears the rating back to `0`.
pub const fn rating_after_press(current: u8, pressed: u8) -> u8 {
    if current == pressed { 0 } else { pressed }
}

type RatingHandler<S> = std::rc::Rc<dyn Fn(&mut S, u8, &mut Tx)>;

/// Interactive star rating control (`Rating`).
pub struct Rating<S: 'static> {
    value: u8,
    max: u8,
    disabled: bool,
    on_change: Option<RatingHandler<S>>,
}

impl<S: 'static> Rating<S> {
    /// Creates a 5-star rating control.
    pub fn new(value: u8) -> Self {
        Self {
            value,
            max: 5,
            disabled: false,
            on_change: None,
        }
    }

    /// Overrides the maximum star count (default `5`).
    pub fn max(mut self, max: u8) -> Self {
        self.max = max.max(1);
        self
    }

    /// Disables interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Installs a change callback receiving the new star count (`0..=max`).
    pub fn on_change(mut self, f: impl Fn(&mut S, u8, &mut Tx) + 'static) -> Self {
        self.on_change = Some(std::rc::Rc::new(f));
        self
    }

    /// Builds the rating row element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let hit = if at.touch { 36.0 } else { 24.0 };
        let mut bar = row().center_y().gap(2.0);
        for star in 1..=self.max {
            let filled = star <= self.value;
            let ic = if filled {
                IconName::Star
            } else {
                IconName::StarOutline
            };
            let color = if filled { at.warning } else { at.text_faint };
            let mut btn = row()
                .center()
                .size(hit, hit)
                .radius(at.shape.radius_sm)
                .role("button")
                .label(format!("{star} of {}", self.max))
                .focusable(!self.disabled)
                .child(icon(ic.icon(), 16.0).color(color));
            if self.disabled {
                btn = btn.opacity(0.45);
            } else {
                btn = btn.cursor(Cursor::Pointer).hover_fill(at.hover);
                if let Some(cb) = &self.on_change {
                    let cb = std::rc::Rc::clone(cb);
                    let next = rating_after_press(self.value, star);
                    btn = btn.on_press(move |s: &mut S, tx: &mut Tx| cb(s, next, tx));
                }
            }
            bar = bar.child(btn);
        }
        bar
    }
}

/// Rotary audio/creator knob (`Knob`) with label, tabular readout, and bipolar indicator.
pub struct Knob {
    value: f32,
    bipolar: bool,
    size: f32,
    label: Option<String>,
    readout: Option<String>,
    on_press: Option<TxHandler>,
}

impl Knob {
    /// Creates a rotary knob for a normalized value in `0.0..=1.0`.
    pub fn new(value: f32) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            bipolar: false,
            size: 44.0,
            label: None,
            readout: None,
            on_press: None,
        }
    }

    /// Marks the knob as bipolar (center-detented, e.g. Pan or EQ gain).
    pub fn bipolar(mut self) -> Self {
        self.bipolar = true;
        self
    }

    /// Sets the dial diameter in points (default `44.0`).
    pub fn size(mut self, size: f32) -> Self {
        self.size = size.max(28.0);
        self
    }

    /// Sets the caption label beneath the dial.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the formatted readout string (e.g. `"80 %"` or `"-3.2 dB"`).
    pub fn readout(mut self, readout: impl Into<String>) -> Self {
        self.readout = Some(readout.into());
        self
    }

    /// Optional press handler (e.g. cycle/reset value on tap).
    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_press = Some(handler.into_tx_handler());
        self
    }

    /// Builds the rotary knob element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let d = if at.touch {
            self.size.max(48.0)
        } else {
            self.size
        };
        // Sweep from -135 deg to +135 deg around 12 o'clock.
        let angle_deg = -135.0 + self.value * 270.0;
        let angle_rad = (angle_deg - 90.0).to_radians();
        let r = d * 0.5;
        let dot_r = (d * 0.08).clamp(2.5, 4.5);
        let orbit = r - dot_r - 5.0;
        let dot_x = r + orbit * angle_rad.cos() - dot_r;
        let dot_y = r + orbit * angle_rad.sin() - dot_r;

        let active_ring = if self.bipolar && (self.value - 0.5).abs() < 0.02 {
            at.border_strong
        } else {
            at.on_fill
        };

        let mut dial = crate::theme::apply_shadows(
            el().size(d, d)
                .radius(r)
                .fill(at.control)
                .border(2.0, active_ring),
            &k.elevation.raised,
        )
        .role("slider")
        .a11y_value(
            self.readout
                .clone()
                .unwrap_or_else(|| format!("{}%", (self.value * 100.0).round() as i32)),
        )
        .focusable(true)
        .cursor(Cursor::Pointer)
        .child(
            el().size(dot_r * 2.0, dot_r * 2.0)
                .radius(dot_r)
                .fill(at.on_fill)
                .absolute(dot_x, dot_y),
        );
        if let Some(lbl) = &self.label {
            dial = dial.label(lbl.clone());
        }
        if let Some(handler) = self.on_press {
            dial = dial.on_press(handler);
        }

        let mut root = col().center_y().gap(at.spacing.xs).child(dial);
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(TextStyle::new(
                        at.typography.size_xs,
                        at.typography.label_weight,
                    ))
                    .color(at.text_muted),
            );
        }
        if let Some(ro) = self.readout {
            root = root.child(
                text(ro)
                    .font(TextStyle::new(at.typography.size_xs, 400.0).mono())
                    .color(at.text_faint),
            );
        }
        root
    }
}

/// A wrapping choice button group mirroring `atelier::ChoiceGroup`.
pub struct ChoiceGroup {
    options: Vec<(String, bool)>,
}

impl ChoiceGroup {
    /// Creates a choice group from `(label, selected)` pairs.
    pub fn new(options: Vec<(String, bool)>) -> Self {
        Self { options }
    }

    /// Builds the choice group row.
    pub fn build(self, k: &Kit) -> El {
        let mut wrap = row().center_y().gap(6.0);
        for (label, selected) in self.options {
            wrap = wrap.child(
                crate::button::Button::new(label)
                    .size(crate::button::ControlSize::Small)
                    .selected(selected)
                    .build(k),
            );
        }
        wrap
    }
}

/// A keyboard-accessible external link mirroring `atelier::Link`.
pub struct Link {
    label: String,
    external_icon: bool,
    on_press: Option<TxHandler>,
}

impl Link {
    /// Creates an external link with `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            external_icon: true,
            on_press: None,
        }
    }

    /// Shows or hides the trailing external-link icon.
    pub fn external_icon(mut self, show: bool) -> Self {
        self.external_icon = show;
        self
    }

    /// Installs a press handler.
    pub fn on_press<M>(mut self, handler: impl IntoPressHandler<M>) -> Self {
        self.on_press = Some(handler.into_tx_handler());
        self
    }

    /// Builds the link element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut link = row()
            .center_y()
            .gap(4.0)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .child(
                text(self.label)
                    .font(TextStyle::new(at.typography.size_sm, 400.0))
                    .color(at.accent_text),
            );
        if self.external_icon {
            link = link.child(icon(IconName::ExternalLink.icon(), 12.0).color(at.accent_text));
        }
        if let Some(handler) = self.on_press {
            link = link.on_press(handler);
        }
        link
    }
}
