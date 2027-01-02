//! Window chrome components (`TitleBar`, `Toolbar`, `Sidebar`, `StatusBar`, `WindowFrame`)
//! with translucent frosted glass under `Direction::Glass` and safe-area support for Android/iOS.

use rune::{El, TextStyle, col, el, icon, row, text};
use rune_kit::Kit;

use crate::button::{Button, ControlSize};
use crate::icons::IconName;
use crate::theme::atelier;

fn apply_chrome(mut node: El, k: &Kit) -> El {
    let at = atelier(k);
    node = node.fill(at.chrome);
    if at.chrome_blur > 0.0 {
        node = node.backdrop_blur(at.chrome_blur);
    }
    node
}

/// Top window title bar with leading, center, and trailing slots.
pub struct TitleBar {
    title: Option<String>,
    leading: Vec<El>,
    trailing: Vec<El>,
    leading_inset: f32,
}

impl TitleBar {
    /// Creates an empty title bar.
    pub fn new() -> Self {
        Self {
            title: None,
            leading: Vec::new(),
            trailing: Vec::new(),
            leading_inset: 0.0,
        }
    }

    /// Sets the centered title text.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Adds a leading child (e.g. app icon, navigation toggle, project tabs).
    pub fn leading(mut self, child: El) -> Self {
        self.leading.push(child);
        self
    }

    /// Adds a trailing child (e.g. theme switcher, inspector toggle, actions).
    pub fn trailing(mut self, child: El) -> Self {
        self.trailing.push(child);
        self
    }

    /// Extra leading inset in points (e.g. `cx.titlebar_inset()` on macOS).
    pub fn leading_inset(mut self, inset: f32) -> Self {
        self.leading_inset = inset.max(0.0);
        self
    }

    /// Builds the title bar element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let h = at.density.title_bar;

        let mut left = row().center_y().gap(at.spacing.sm);
        for child in self.leading {
            left = left.child(child);
        }

        let mut right = row().center_y().gap(at.spacing.sm);
        for child in self.trailing {
            right = right.child(child);
        }

        let center = if let Some(t) = self.title {
            row().grow(1.0).center().child(
                text(t)
                    .font(TextStyle::new(
                        at.typography.size_md,
                        at.typography.heading_weight,
                    ))
                    .color(at.text),
            )
        } else {
            el().grow(1.0)
        };

        let bar = row()
            .w_full()
            .h(h)
            .center_y()
            .px(at.spacing.md)
            .pl(at.spacing.md + self.leading_inset)
            .gap(at.spacing.sm)
            .border_sides([0.0, 0.0, at.hairline, 0.0], at.separator)
            .child(left)
            .child(center)
            .child(right);

        apply_chrome(bar, k)
    }
}

impl Default for TitleBar {
    fn default() -> Self {
        Self::new()
    }
}

/// Horizontal tool strip beneath a title bar or above a workspace pane.
pub struct Toolbar {
    children: Vec<El>,
    trailing: Vec<El>,
}

impl Toolbar {
    /// Creates an empty toolbar.
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            trailing: Vec::new(),
        }
    }

    /// Adds a leading/primary toolbar child.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    /// Adds a trailing toolbar child aligned to the right.
    pub fn trailing(mut self, child: El) -> Self {
        self.trailing.push(child);
        self
    }

    /// Builds the toolbar element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut bar = row()
            .w_full()
            .h(at.density.toolbar)
            .center_y()
            .px(at.spacing.md)
            .gap(at.spacing.sm)
            .border_sides([0.0, 0.0, at.hairline, 0.0], at.separator);

        for child in self.children {
            bar = bar.child(child);
        }
        if !self.trailing.is_empty() {
            bar = bar.child(el().grow(1.0));
            for child in self.trailing {
                bar = bar.child(child);
            }
        }
        apply_chrome(bar, k)
    }
}

impl Default for Toolbar {
    fn default() -> Self {
        Self::new()
    }
}

/// Which edge a [`Sidebar`] sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarEdge {
    /// Leading (left) sidebar with a trailing hairline border.
    #[default]
    Leading,
    /// Trailing (right) inspector/agent sidebar with a leading hairline border.
    Trailing,
}

/// Vertical navigation or inspector sidebar.
pub struct Sidebar {
    width: f32,
    edge: SidebarEdge,
    children: Vec<El>,
}

impl Sidebar {
    /// Creates a leading sidebar with the given width in points.
    pub fn new(width: f32) -> Self {
        Self {
            width,
            edge: SidebarEdge::Leading,
            children: Vec::new(),
        }
    }

    /// Places the sidebar on the leading or trailing edge.
    pub fn edge(mut self, edge: SidebarEdge) -> Self {
        self.edge = edge;
        self
    }

    /// Appends a child element.
    pub fn child(mut self, child: El) -> Self {
        self.children.push(child);
        self
    }

    /// Builds the sidebar element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let border_sides = match self.edge {
            SidebarEdge::Leading => [0.0, at.hairline, 0.0, 0.0],
            SidebarEdge::Trailing => [0.0, 0.0, 0.0, at.hairline],
        };
        let mut pane = col()
            .w(self.width)
            .h_full()
            .padding(at.spacing.md)
            .gap(at.spacing.sm)
            .border_sides(border_sides, at.separator);
        for child in self.children {
            pane = pane.child(child);
        }
        apply_chrome(pane, k)
    }
}

/// Compact bottom status bar.
pub struct StatusBar {
    leading: Vec<El>,
    trailing: Vec<El>,
}

impl StatusBar {
    /// Creates an empty status bar.
    pub fn new() -> Self {
        Self {
            leading: Vec::new(),
            trailing: Vec::new(),
        }
    }

    /// Adds a leading status item.
    pub fn leading(mut self, child: El) -> Self {
        self.leading.push(child);
        self
    }

    /// Adds a trailing status item.
    pub fn trailing(mut self, child: El) -> Self {
        self.trailing.push(child);
        self
    }

    /// Builds the status bar element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut bar = row()
            .w_full()
            .h(at.density.status_bar)
            .center_y()
            .px(at.spacing.md)
            .gap(at.spacing.md)
            .border_sides([at.hairline, 0.0, 0.0, 0.0], at.separator);

        for child in self.leading {
            bar = bar.child(child);
        }
        bar = bar.child(el().grow(1.0));
        for child in self.trailing {
            bar = bar.child(child);
        }
        apply_chrome(bar, k)
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self::new()
    }
}

/// Top-level Atelier window frame: optional title bar, body (sidebar + content + inspector),
/// optional status bar, and optional safe-area insets (for Android/iOS notches and home bars).
pub struct WindowFrame {
    title_bar: Option<El>,
    toolbar: Option<El>,
    sidebar: Option<El>,
    content: El,
    inspector: Option<El>,
    status_bar: Option<El>,
    safe_area: [f32; 4],
}

impl WindowFrame {
    /// Creates a window frame around the main `content` element.
    pub fn new(content: El) -> Self {
        Self {
            title_bar: None,
            toolbar: None,
            sidebar: None,
            content,
            inspector: None,
            status_bar: None,
            safe_area: [0.0; 4],
        }
    }

    /// Attaches a title bar at the top.
    pub fn title_bar(mut self, bar: El) -> Self {
        self.title_bar = Some(bar);
        self
    }

    /// Attaches a toolbar beneath the title bar.
    pub fn toolbar(mut self, bar: El) -> Self {
        self.toolbar = Some(bar);
        self
    }

    /// Attaches a leading sidebar.
    pub fn sidebar(mut self, sidebar: El) -> Self {
        self.sidebar = Some(sidebar);
        self
    }

    /// Attaches a trailing inspector or agent panel.
    pub fn inspector(mut self, inspector: El) -> Self {
        self.inspector = Some(inspector);
        self
    }

    /// Attaches a status bar at the bottom.
    pub fn status_bar(mut self, bar: El) -> Self {
        self.status_bar = Some(bar);
        self
    }

    /// Applies mobile safe-area insets `[top, right, bottom, left]` (from `cx.safe_area()`).
    pub fn safe_area(mut self, insets: [f32; 4]) -> Self {
        self.safe_area = insets;
        self
    }

    /// Builds the full-window frame element.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let [top, right, bottom, left] = self.safe_area;

        let mut body = row().w_full().grow(1.0).min_h(0.0);
        if let Some(sb) = self.sidebar {
            body = body.child(sb);
        }
        body = body.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .h_full()
                .fill(at.surface)
                .child(self.content),
        );
        if let Some(insp) = self.inspector {
            body = body.child(insp);
        }

        let mut root = col()
            .w_full()
            .h_full()
            .fill(at.background)
            .pt(top)
            .pb(bottom)
            .px(right)
            .pl(left);
        if let Some(tb) = self.title_bar {
            root = root.child(tb);
        }
        if let Some(tb) = self.toolbar {
            root = root.child(tb);
        }
        root = root.child(body);
        if let Some(sb) = self.status_bar {
            root = root.child(sb);
        }
        root
    }
}

/// Workspace edge a [`DockPanel`] can be docked to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Dock {
    /// Leading (left) side column.
    Left,
    /// Horizontal strip along the bottom edge.
    Bottom,
    /// Trailing (right) side column.
    #[default]
    Right,
}

/// How a [`DockPanel`] is hosted: docked inside a workspace edge or detached in its own window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelPresentation {
    /// Docked along one edge of the workspace window.
    Docked(Dock),
    /// Hosted in an independent window wrapped by [`DetachedWindowFrame`].
    Detached,
}

/// Standard dockable workspace panel with shared header and automatic double-frame suppression
/// when [`PanelPresentation::Detached`].
pub struct DockPanel {
    title: String,
    presentation: PanelPresentation,
    extent: Option<f32>,
    surface: bool,
    bordered: bool,
    actions: Vec<El>,
    body: Option<El>,
}

impl DockPanel {
    /// Creates a panel titled `title` for `presentation`.
    pub fn new(title: impl Into<String>, presentation: PanelPresentation) -> Self {
        Self {
            title: title.into(),
            presentation,
            extent: None,
            surface: false,
            bordered: true,
            actions: Vec::new(),
            body: None,
        }
    }

    /// Sets the docked width (for left/right) or height (for bottom) in points.
    pub fn extent(mut self, extent: f32) -> Self {
        self.extent = Some(extent);
        self
    }

    /// Uses opaque `surface` fill instead of `chrome` while docked.
    pub fn surface(mut self) -> Self {
        self.surface = true;
        self
    }

    /// Controls whether the docked panel draws its own 1px canvas-facing hairline (defaults to
    /// `true`). Pass `false` when an adjacent [`DockSplitter`] already draws that 1px divider.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Adds a trailing header action shown while docked.
    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    /// Sets the panel body element.
    pub fn body(mut self, body: El) -> Self {
        self.body = Some(body);
        self
    }

    /// Builds the panel element.
    pub fn build(self, k: &Kit) -> El {
        let body = col().grow(1.0).min_w(0.0).min_h(0.0).w_full().h_full();
        let body = match self.body {
            Some(content) => body.child(content),
            None => body,
        };

        let PanelPresentation::Docked(dock) = self.presentation else {
            // Detached windows already own the outer frame and TitleBar: render body flush
            // edge-to-edge without a duplicate header or inner border.
            return body;
        };

        let at = atelier(k);
        let mut header = row()
            .w_full()
            .h(at.density.title_bar)
            .center_y()
            .px(at.spacing.sm)
            .gap(at.spacing.xs)
            .border_sides([0.0, 0.0, at.hairline, 0.0], at.separator)
            .child(
                text(self.title)
                    .font(TextStyle::new(
                        at.typography.size_sm,
                        at.typography.label_weight,
                    ))
                    .color(at.text)
                    .grow(1.0),
            );
        for action in self.actions {
            header = header.child(action);
        }

        let border_sides = if self.bordered {
            match dock {
                Dock::Left => [0.0, at.hairline, 0.0, 0.0],
                Dock::Right => [0.0, 0.0, 0.0, at.hairline],
                Dock::Bottom => [at.hairline, 0.0, 0.0, 0.0],
            }
        } else {
            [0.0; 4]
        };
        let mut pane = col()
            .min_w(0.0)
            .min_h(0.0)
            .border_sides(border_sides, at.border)
            .child(header)
            .child(body);
        pane = match (dock, self.extent) {
            (Dock::Left | Dock::Right, Some(w)) => pane.w(w).h_full(),
            (Dock::Left | Dock::Right, None) => pane.h_full(),
            (Dock::Bottom, Some(h)) => pane.w_full().h(h),
            (Dock::Bottom, None) => pane.w_full(),
        };
        if self.surface {
            pane.fill(at.surface)
        } else {
            apply_chrome(pane, k)
        }
    }
}

/// Visual resize divider separating a docked panel from the central canvas.
pub struct DockSplitter {
    dock: Dock,
    active: bool,
}

impl DockSplitter {
    /// Creates a splitter for `dock`.
    pub fn new(dock: Dock) -> Self {
        Self {
            dock,
            active: false,
        }
    }

    /// Highlights the splitter while hovered or actively dragged.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Builds the 1px hairline splitter element (highlighted in accent while active).
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let vertical = !matches!(self.dock, Dock::Bottom);
        let color = if self.active { at.accent } else { at.border };
        let thickness = if self.active { 2.0 } else { at.hairline };
        let line = el().fill(color);
        if vertical {
            line.w(thickness).h_full()
        } else {
            line.h(thickness).w_full()
        }
    }
}

/// Root frame for a detached panel window: [`TitleBar`] over a flush, zero-padding body so
/// detached panels never render a redundant double frame.
pub struct DetachedWindowFrame {
    title: String,
    leading: Vec<El>,
    trailing: Vec<El>,
    body: El,
}

impl DetachedWindowFrame {
    /// Creates a detached window frame around `body`.
    pub fn new(title: impl Into<String>, body: El) -> Self {
        Self {
            title: title.into(),
            leading: Vec::new(),
            trailing: Vec::new(),
            body,
        }
    }

    /// Adds a leading control to the detached title bar.
    pub fn leading(mut self, child: El) -> Self {
        self.leading.push(child);
        self
    }

    /// Adds a trailing control (such as a re-attach button) to the detached title bar.
    pub fn trailing(mut self, child: El) -> Self {
        self.trailing.push(child);
        self
    }

    /// Builds the detached window frame.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let mut bar = TitleBar::new().title(self.title);
        for child in self.leading {
            bar = bar.leading(child);
        }
        for child in self.trailing {
            bar = bar.trailing(child);
        }
        col()
            .w_full()
            .h_full()
            .fill(at.background)
            .child(bar.build(k))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .min_h(0.0)
                    .w_full()
                    .child(self.body),
            )
    }
}

/// How many pinned title-bar menu categories fit in `window_width`, matching
/// `atelier::app_menu::visible_pinned_count`.
pub fn visible_pinned_count(window_width: f32, pinned_total: usize) -> usize {
    let max_visible = if window_width >= 900.0 {
        pinned_total
    } else if window_width >= 760.0 {
        2
    } else if window_width >= 640.0 {
        1
    } else {
        0
    };
    pinned_total.min(max_visible)
}

/// One row displayed inside a Rune [`CommandPalette`] sheet.
#[derive(Clone, Debug)]
pub struct PaletteEntry {
    /// Section heading shown before the command label.
    pub group: String,
    /// Command label.
    pub label: String,
    /// Optional formatted shortcut hint.
    pub shortcut: Option<String>,
    /// Whether this row is highlighted as the active selection.
    pub selected: bool,
}

impl PaletteEntry {
    /// Creates an entry with `group` and `label`.
    pub fn new(group: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            group: group.into(),
            label: label.into(),
            shortcut: None,
            selected: false,
        }
    }

    /// Attaches a formatted shortcut hint.
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Marks this row as the currently highlighted match.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

/// Modal command palette sheet mirroring `atelier::CommandPalette`.
pub struct CommandPalette {
    query: String,
    placeholder: String,
    hint: String,
    entries: Vec<PaletteEntry>,
}

impl CommandPalette {
    /// Creates a command palette with `entries`.
    pub fn new(entries: Vec<PaletteEntry>) -> Self {
        Self {
            query: String::new(),
            placeholder: "Type a command…".into(),
            hint: "↑↓ navigate · Enter run · Esc close".into(),
            entries,
        }
    }

    /// Current query text shown in the search row.
    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.query = query.into();
        self
    }

    /// Placeholder shown when `query` is empty.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Footer keyboard hint.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Builds the command palette sheet.
    pub fn build(self, k: &Kit) -> El {
        let at = atelier(k);
        let search_text = if self.query.is_empty() {
            text(self.placeholder)
                .font(TextStyle::new(at.typography.size_sm, 400.0))
                .color(at.text_faint)
        } else {
            text(self.query)
                .font(TextStyle::new(at.typography.size_sm, 400.0))
                .color(at.text)
        };
        let search_row = row()
            .center_y()
            .gap(8.0)
            .px(12.0)
            .py(10.0)
            .border_sides([0.0, 0.0, at.hairline, 0.0], at.separator)
            .child(icon(IconName::Search.icon(), 15.0).color(at.text_muted))
            .child(search_text);

        let mut list = col().px(4.0).py(4.0).gap(2.0);
        for entry in &self.entries {
            let mut item = row()
                .center_y()
                .px(10.0)
                .py(6.0)
                .clip_rounded(at.shape.radius_sm);
            if entry.selected {
                item = item.fill(at.selected);
            }
            let mut left = row().center_y().gap(8.0);
            if !entry.group.is_empty() {
                left = left.child(
                    text(entry.group.clone())
                        .font(TextStyle::new(at.typography.size_xs, 400.0))
                        .color(at.text_muted),
                );
            }
            left = left.child(
                text(entry.label.clone())
                    .font(TextStyle::new(at.typography.size_sm, 400.0))
                    .color(at.text),
            );
            item = item.child(left).child(el().grow(1.0));
            if let Some(shortcut) = &entry.shortcut {
                item = item.child(crate::display::Kbd::new(shortcut.clone()).build(k));
            }
            list = list.child(item);
        }

        let footer = row()
            .center_y()
            .px(12.0)
            .py(7.0)
            .border_sides([at.hairline, 0.0, 0.0, 0.0], at.separator)
            .child(
                text(self.hint)
                    .font(TextStyle::new(at.typography.size_xs, 400.0))
                    .color(at.text_muted),
            )
            .child(el().grow(1.0))
            .child(
                text(format!("{}", self.entries.len()))
                    .font(TextStyle::new(at.typography.size_xs, 400.0))
                    .color(at.text_muted),
            );

        col()
            .w(540.0)
            .fill(at.overlay)
            .border(at.hairline, at.border)
            .clip_rounded(at.shape.radius_lg)
            .child(search_row)
            .child(list)
            .child(footer)
    }
}

/// Title-bar application menu strip (hamburger + responsive pinned category buttons) mirroring
/// `atelier::AppMenuHost::render_titlebar_controls`.
pub struct AppMenuBar {
    pinned_labels: Vec<String>,
    window_width: f32,
}

impl AppMenuBar {
    /// Creates an application menu strip with `pinned_labels` and the current `window_width`.
    pub fn new(pinned_labels: Vec<String>, window_width: f32) -> Self {
        Self {
            pinned_labels,
            window_width,
        }
    }

    /// Builds the title-bar menu strip.
    pub fn build(self, k: &Kit) -> El {
        let count = visible_pinned_count(self.window_width, self.pinned_labels.len());
        let mut strip = row().center_y().gap(2.0).child(
            Button::icon_only(IconName::Menu)
                .size(ControlSize::Small)
                .build(k),
        );
        for label in self.pinned_labels.into_iter().take(count) {
            strip = strip.child(Button::new(label).ghost().size(ControlSize::Small).build(k));
        }
        strip
    }
}
