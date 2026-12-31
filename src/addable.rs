//! A group that shows only the settings in use, with an "Add" menu for the rest.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, ParentElement, Pixels, RenderOnce,
    SharedString, Styled, Window, canvas, div, point, prelude::FluentBuilder, px,
};

use crate::button::{Button, ButtonVariant, ControlSize};
use crate::icon::IconName;
use crate::menu::ContextMenu;
use crate::overlay::MenuItem;
use crate::strings::ActiveStrings;
use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

type IndexHandler = Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>;

/// A titled group that holds only the rows in use — the techniques a clip plays with, the
/// effects on a bus — and an "Add" button whose menu offers the rest.
///
/// ```ignore
/// AddableGroup::new("techniques", "Techniques")
///     .rows(self.used.iter().map(|technique| technique.row()))
///     .offers(self.unused.iter().map(|technique| technique.name()))
///     .add_label("Add technique")
///     .on_add(cx.listener(|this, index: &usize, _, cx| { this.use_technique(*index); cx.notify(); }))
///     .on_remove(cx.listener(|this, index: &usize, _, cx| { this.drop_technique(*index); cx.notify(); }))
/// ```
///
/// Removing a row takes it out at once; make it undoable rather than asking. The Add button is
/// disabled while there is nothing left to offer.
#[derive(IntoElement)]
pub struct AddableGroup {
    id: ElementId,
    title: SharedString,
    rows: Vec<AnyElement>,
    offers: Vec<MenuOffer>,
    add_label: Option<SharedString>,
    empty: Option<SharedString>,
    on_add: Option<IndexHandler>,
    on_remove: Option<IndexHandler>,
}

/// One thing an [`AddableGroup`]'s menu offers.
struct MenuOffer {
    label: SharedString,
    description: Option<SharedString>,
}

impl AddableGroup {
    /// An empty group titled `title`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            rows: Vec::new(),
            offers: Vec::new(),
            add_label: None,
            empty: None,
            on_add: None,
            on_remove: None,
        }
    }

    /// One row in use.
    pub fn row(mut self, row: impl IntoElement) -> Self {
        self.rows.push(row.into_any_element());
        self
    }

    /// The rows in use.
    pub fn rows(mut self, rows: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.rows
            .extend(rows.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// One thing the Add menu offers.
    pub fn offer(mut self, label: impl Into<SharedString>) -> Self {
        self.offers.push(MenuOffer {
            label: label.into(),
            description: None,
        });
        self
    }

    /// One thing the Add menu offers, with a line on what it does.
    pub fn offer_described(
        mut self,
        label: impl Into<SharedString>,
        description: impl Into<SharedString>,
    ) -> Self {
        self.offers.push(MenuOffer {
            label: label.into(),
            description: Some(description.into()),
        });
        self
    }

    /// The things the Add menu offers.
    pub fn offers(mut self, offers: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        for offer in offers {
            self = self.offer(offer);
        }
        self
    }

    /// The Add button's words ("Add technique"). Defaults to [`crate::Strings::add`].
    pub fn add_label(mut self, label: impl Into<SharedString>) -> Self {
        self.add_label = Some(label.into());
        self
    }

    /// What the group says while it holds no rows ("Plays the notes as written").
    pub fn empty(mut self, empty: impl Into<SharedString>) -> Self {
        self.empty = Some(empty.into());
        self
    }

    /// Called with the index of the offer chosen from the Add menu.
    pub fn on_add(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }

    /// Give each row a remove button, called with the row's index.
    pub fn on_remove(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }
}

/// Where the Add button is and whether its menu is open.
#[derive(Default)]
struct AddState {
    button: Option<Bounds<Pixels>>,
    open: bool,
}

impl RenderOnce for AddableGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "add".into()),
            cx,
            |_, _| AddState::default(),
        );
        let theme = cx.theme().clone();
        let strings = cx.strings().clone();
        let id = self.id.clone();
        let remove = self.on_remove.clone();
        let row_count = self.rows.len();
        let rows = self.rows.into_iter().enumerate().map(|(index, row)| {
            div()
                .flex()
                .items_center()
                .gap(theme.spacing.sm)
                .min_w_0()
                .child(div().flex_1().min_w_0().child(row))
                .children(remove.clone().map(|remove| {
                    Button::icon_only(
                        ElementId::NamedChild(
                            std::sync::Arc::new(id.clone()),
                            format!("remove-{index}").into(),
                        ),
                        IconName::Minus,
                    )
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .tooltip(strings.remove_row.clone())
                    .on_click(move |_, window, cx| remove(&index, window, cx))
                }))
        });
        let empty = self.empty.filter(|_| row_count == 0).map(|empty| {
            Label::new(empty)
                .size(TextSize::Small)
                .color(TextColor::Muted)
        });
        let open = state.read(cx).open && !self.offers.is_empty();
        let anchor = state
            .read(cx)
            .button
            .map(|bounds| point(bounds.left(), bounds.bottom() + px(4.)))
            .unwrap_or_default();
        let menu = open.then(|| {
            let close = {
                let state = state.clone();
                move |_: &(), _: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| {
                        state.open = false;
                        cx.notify();
                    })
                }
            };
            ContextMenu::new((self.id.clone(), "menu"), anchor)
                .items(self.offers.iter().enumerate().map(|(index, offer)| {
                    let add = self.on_add.clone();
                    let mut item = MenuItem::new(
                        ElementId::NamedChild(
                            std::sync::Arc::new(self.id.clone()),
                            format!("offer-{index}").into(),
                        ),
                        offer.label.clone(),
                    );
                    if let Some(description) = offer.description.clone() {
                        item = item.description(description);
                    }
                    item.on_click(move |_, window, cx| {
                        if let Some(add) = &add {
                            add(&index, window, cx);
                        }
                    })
                }))
                .on_dismiss(close)
        });
        let add = Button::new(
            (self.id.clone(), "add"),
            self.add_label.unwrap_or_else(|| strings.add.clone()),
        )
        .icon(IconName::Plus)
        .variant(ButtonVariant::Ghost)
        .size(ControlSize::Small)
        .disabled(self.offers.is_empty())
        .on_click({
            let state = state.clone();
            move |_, _, cx| {
                state.update(cx, |state, cx| {
                    state.open = !state.open;
                    cx.notify();
                })
            }
        });
        div()
            .flex()
            .flex_col()
            .gap(theme.spacing.sm)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.sm)
                    .child(
                        div()
                            .flex_1()
                            .text_size(theme.typography.size_sm)
                            .font_weight(theme.typography.label_weight)
                            .text_color(theme.colors.text)
                            .child(self.title),
                    )
                    .child(
                        div().relative().child(add).child(
                            canvas(
                                {
                                    let state = state.clone();
                                    move |bounds, _, cx| {
                                        state.update(cx, |state, _| state.button = Some(bounds))
                                    }
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full(),
                        ),
                    ),
            )
            .children(rows)
            .children(empty)
            .when_some(menu, |group, menu| group.child(menu))
    }
}
