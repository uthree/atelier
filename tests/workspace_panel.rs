//! Detached panel windows omit duplicate headers and outer insets so full-bleed panels such as
//! `TerminalFrame::flush(true)` sit edge-to-edge under the title bar without a double frame.

use atelier::terminal::TerminalFrame;
use atelier::workspace::{DetachedWindowFrame, Dock, DockPanel, PanelPresentation};
use atelier::{Theme, WindowFrame};
use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px, size,
};

struct DetachedAgentView;

impl Render for DetachedAgentView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        DetachedWindowFrame::new("Agent")
            .on_reattach(|_, _, _| {})
            .child(
                DockPanel::new("agent", "Agent", PanelPresentation::Detached)
                    .on_detach(|_, _, _| {})
                    .on_close(|_, _, _| {})
                    .child(
                        TerminalFrame::new("agent-term")
                            .flush(true)
                            .child(div().size_full()),
                    ),
            )
    }
}

struct DockedAgentView;

impl Render for DockedAgentView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        WindowFrame::new().flex().size_full().child(
            DockPanel::new("agent", "Agent", PanelPresentation::Docked(Dock::Right))
                .w(px(280.))
                .on_detach(|_, _, _| {})
                .on_close(|_, _, _| {})
                .child(div().flex_1()),
        )
    }
}

#[gpui::test]
fn detached_panel_is_flush_edge_to_edge_without_duplicate_header(cx: &mut TestAppContext) {
    let theme = Theme::default();
    let title_bar_height = theme.density.title_bar;
    cx.update(|cx| atelier::init(cx, theme));
    let (_, window) = cx.add_window_view(|_, _| DetachedAgentView);
    window.simulate_resize(size(px(520.), px(420.)));
    window.run_until_parked();

    // TitleBar carries the re-attach control; DockPanel strips its own detach/close header.
    assert!(window.debug_bounds("atelier-reattach-panel").is_some());
    assert!(window.debug_bounds("agent-detach").is_none());
    assert!(window.debug_bounds("agent-close").is_none());

    // The flush TerminalFrame fills the detached window directly under the TitleBar with zero
    // horizontal or bottom inset (no double frame).
    let term = window
        .debug_bounds("agent-term")
        .expect("flush terminal frame");
    assert_eq!(term.left(), px(0.));
    assert_eq!(term.right(), px(520.));
    assert_eq!(term.top(), title_bar_height);
    assert_eq!(term.bottom(), px(420.));
}

#[gpui::test]
fn docked_panel_renders_standard_header_controls(cx: &mut TestAppContext) {
    let theme = Theme::default();
    let bar_h = theme.density.title_bar;
    cx.update(|cx| atelier::init(cx, theme));
    let (_, window) = cx.add_window_view(|_, _| DockedAgentView);
    window.simulate_resize(size(px(800.), px(500.)));
    window.run_until_parked();

    let detach = window
        .debug_bounds("agent-detach")
        .expect("docked detach button");
    let close = window
        .debug_bounds("agent-close")
        .expect("docked close button");
    assert!(detach.right() <= close.left());
    assert!(detach.bottom() <= bar_h + px(1.));
}
