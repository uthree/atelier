//! Integration tests for data-driven right-click context menus (`MenuModel` + `MenuHost`).

use atelier::{Appearance, Button, Direction, MenuAction, MenuHost, MenuModel, Theme, WindowFrame};
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    ParentElement, Render, Styled, TestAppContext, VisualContext, VisualTestContext, Window, div,
    point, px, size,
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Command {
    Rename,
    Duplicate,
    Delete,
    Row(usize),
}

struct MenuHostView {
    host: MenuHost<Command>,
    trigger_focus: FocusHandle,
    executed: Vec<Command>,
    backdrop_clicks: usize,
    button_clicks: usize,
    tall_count: usize,
}

impl MenuHostView {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            host: MenuHost::new(cx),
            trigger_focus: cx.focus_handle(),
            executed: Vec::new(),
            backdrop_clicks: 0,
            button_clicks: 0,
            tall_count: 0,
        }
    }

    fn build_menu(&self, at: gpui::Point<gpui::Pixels>) -> MenuModel<Command> {
        if self.tall_count > 0 {
            return (0..self.tall_count).fold(MenuModel::new(at, "Long menu"), |menu, index| {
                menu.item(format!("Item {index}"), Command::Row(index))
            });
        }
        MenuModel::new(at, "Verse 2")
            .action(MenuAction::new("Rename", Command::Rename).shortcut("F2"))
            .item("Duplicate", Command::Duplicate)
            .separator()
            .item_greyed_unless(false, "Locked", Command::Delete)
            .danger_item("Delete", Command::Delete)
    }
}

impl Render for MenuHostView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overlay = self.host.render(
            "ctx-menu",
            window,
            cx,
            cx.listener(|this, cmd: &Command, _, cx| {
                this.executed.push(cmd.clone());
                cx.notify();
            }),
        );
        WindowFrame::new().size_full().child(
            div()
                .id("surface")
                .debug_selector(|| "surface".to_string())
                .size_full()
                .flex()
                .flex_col()
                .gap(px(12.))
                .p(px(20.))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.backdrop_clicks += 1;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        let menu = this.build_menu(event.position);
                        this.host.open(menu, window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    Button::new("open-btn", "Open menu")
                        .track_focus(&self.trigger_focus)
                        .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                            this.button_clicks += 1;
                            let menu = this.build_menu(event.position());
                            this.host.open(menu, window, cx);
                        })),
                )
                .children(overlay),
        )
    }
}

fn open_view(cx: &mut TestAppContext) -> (gpui::Entity<MenuHostView>, &mut VisualTestContext) {
    cx.update(|cx| atelier::init(cx, Theme::new(Direction::Studio, Appearance::Dark)));
    let (view, cx) = cx.add_window_view(|_, cx| MenuHostView::new(cx));
    cx.run_until_parked();
    (view, cx)
}

#[gpui::test]
fn right_click_opens_menu_and_outside_click_dismisses_without_bleeding_through(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx);
    cx.simulate_mouse_down(
        point(px(120.), px(120.)),
        MouseButton::Right,
        Modifiers::none(),
    );
    cx.simulate_mouse_up(
        point(px(120.), px(120.)),
        MouseButton::Right,
        Modifiers::none(),
    );
    cx.run_until_parked();

    assert!(view.read_with(cx, |v, cx| v.host.is_open(cx)));
    assert!(cx.debug_bounds("ctx-menu-panel").is_some());

    // Clicking outside closes the menu without reaching the surface behind it.
    cx.simulate_mouse_down(
        point(px(20.), px(20.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_up(
        point(px(20.), px(20.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.run_until_parked();

    view.read_with(cx, |v, cx| {
        assert!(!v.host.is_open(cx));
        assert_eq!(v.backdrop_clicks, 0);
    });
}

#[gpui::test]
fn keyboard_steps_executes_and_restores_trigger_focus(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).trigger_focus.clone();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();

    // Open from the focused button.
    let btn = cx.debug_bounds("open-btn").expect("trigger button bounds");
    cx.simulate_click(btn.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, cx| v.host.is_open(cx)));

    // Down -> first row (Rename), Down -> second row (Duplicate), Enter -> runs Duplicate.
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    let restored = cx.update(|window, cx| {
        let v = view.read(cx);
        assert!(!v.host.is_open(cx));
        assert_eq!(v.executed, vec![Command::Duplicate]);
        v.trigger_focus.is_focused(window)
    });
    assert!(restored, "closing the menu restores focus to the trigger");
}

#[gpui::test]
fn escape_closes_menu_and_restores_focus(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    cx.update(|window, cx| {
        let focus = view.read(cx).trigger_focus.clone();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();

    cx.simulate_mouse_down(
        point(px(140.), px(140.)),
        MouseButton::Right,
        Modifiers::none(),
    );
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, cx| v.host.is_open(cx)));

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    let restored = cx.update(|window, cx| {
        let v = view.read(cx);
        assert!(!v.host.is_open(cx));
        assert!(v.executed.is_empty());
        v.trigger_focus.is_focused(window)
    });
    assert!(restored);
}

#[gpui::test]
fn tall_menu_scrolls_keyboard_selection_into_view_and_stays_in_viewport(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    let viewport = size(px(640.), px(420.));
    cx.simulate_window_resize(cx.window_handle(), viewport);
    view.update(cx, |v, _| v.tall_count = 40);
    cx.simulate_mouse_down(
        point(px(300.), px(200.)),
        MouseButton::Right,
        Modifiers::none(),
    );
    cx.run_until_parked();

    let panel = cx.debug_bounds("ctx-menu-panel").expect("menu panel");
    assert!(panel.top() >= px(0.) && panel.bottom() <= viewport.height);
    assert!(panel.left() >= px(0.) && panel.right() <= viewport.width);

    // Up wraps to the last row and scrolls it into the visible rows area.
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    let rows = cx.debug_bounds("ctx-menu-rows").expect("rows bounds");
    let last = cx
        .debug_bounds("ctx-menu-item-39")
        .expect("last row bounds");
    assert!(
        last.top() >= rows.top() && last.bottom() <= rows.bottom(),
        "Up reveals the last row: {last:?} inside {rows:?}"
    );

    // Clicking the revealed row executes its command and closes the menu.
    cx.simulate_mouse_down(last.center(), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    view.read_with(cx, |v, cx| {
        assert!(!v.host.is_open(cx));
        assert_eq!(v.executed, vec![Command::Row(39)]);
    });
}
