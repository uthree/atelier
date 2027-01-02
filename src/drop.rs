//! Drop targets for files dragged in from the desktop.
//!
//! A [`DropZone`] lights its border while files it can read are dragged over it and stays dark for
//! a drag holding nothing it understands, so a folder or a PDF says beforehand that it will not be
//! taken. What it can read is decided by extension, the way the file dialogs filter: reading every
//! file's header first would make a person wait on a hundred-megabyte SoundFont before anything
//! said a drop was coming.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::text::{Label, TextColor, TextSize};
use crate::theme::ActiveTheme;

/// Files let go over a [`DropZone`], split by whether it reads them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DroppedFiles {
    /// The files it reads, in the order they were dropped.
    pub accepted: Vec<PathBuf>,
    /// The ones it does not, to say so ("Not audio: notes.pdf").
    pub rejected: Vec<PathBuf>,
}

/// Split `paths` by extension: those whose extension is one of `accepts` (compared without
/// case, without the dot) and the rest. An empty `accepts` takes every file.
pub fn sort_dropped(paths: &[PathBuf], accepts: &[SharedString]) -> DroppedFiles {
    let mut dropped = DroppedFiles::default();
    for path in paths {
        if reads(path, accepts) {
            dropped.accepted.push(path.clone());
        } else {
            dropped.rejected.push(path.clone());
        }
    }
    dropped
}

/// Recursively expands dropped files and folders up to `max_depth` and `max_files`, skipping
/// dotfiles/dot-directories and deduplicating by canonical path.
pub fn collect_dropped_paths(
    roots: &[PathBuf],
    max_depth: usize,
    max_files: usize,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for root in roots {
        collect_recursive(root, 0, max_depth, max_files, &mut seen, &mut out);
        if out.len() >= max_files {
            break;
        }
    }
    out
}

fn is_hidden_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

fn collect_recursive(
    path: &Path,
    depth: usize,
    max_depth: usize,
    max_files: usize,
    seen: &mut std::collections::HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if out.len() >= max_files || is_hidden_name(path) {
        return;
    }
    if path.is_dir() {
        if depth >= max_depth {
            return;
        }
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        let mut children: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .collect();
        children.sort();
        for child in children {
            collect_recursive(&child, depth + 1, max_depth, max_files, seen, out);
            if out.len() >= max_files {
                break;
            }
        }
    } else if path.is_file() {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if seen.insert(canonical) {
            out.push(path.to_path_buf());
        }
    }
}

/// Full-window translucent drop-feedback card shown while dragging files from the desktop.
#[derive(IntoElement)]
pub struct DropOverlay {
    title: SharedString,
    detail: Option<SharedString>,
    accepted: bool,
}

impl DropOverlay {
    /// Creates a drop feedback overlay with `title`.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            accepted: true,
        }
    }

    /// Secondary description line shown below the title.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Sets whether the dragged files are accepted (`true`, accent border) or unsupported
    /// (`false`, danger border).
    pub fn accepted(mut self, accepted: bool) -> Self {
        self.accepted = accepted;
        self
    }
}

impl RenderOnce for DropOverlay {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let border_color = if self.accepted {
            theme.colors.accent
        } else {
            theme.colors.danger
        };
        let icon_name = if self.accepted {
            crate::icon::IconName::Folder
        } else {
            crate::icon::IconName::Alert
        };

        div()
            .absolute()
            .inset_0()
            .bg(theme.colors.scrim)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .px(px(24.))
                    .py(px(18.))
                    .rounded(theme.shape.radius_lg)
                    .bg(theme.colors.overlay)
                    .border_2()
                    .border_color(border_color)
                    .shadow(theme.elevation.high.clone())
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        crate::icon::Icon::new(icon_name)
                            .size(px(24.))
                            .color(border_color),
                    )
                    .child(
                        Label::new(self.title)
                            .size(TextSize::Medium)
                            .color(TextColor::Default),
                    )
                    .when_some(self.detail, |el, detail| {
                        el.child(
                            Label::new(detail)
                                .size(TextSize::Small)
                                .color(TextColor::Muted),
                        )
                    }),
            )
    }
}

fn reads(path: &Path, accepts: &[SharedString]) -> bool {
    if accepts.is_empty() {
        return true;
    }
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            accepts.iter().any(|accepted| {
                accepted
                    .trim_start_matches('.')
                    .eq_ignore_ascii_case(extension)
            })
        })
}

type DropHandler = Rc<dyn Fn(&DroppedFiles, &mut Window, &mut App) + 'static>;

/// A region that takes files dragged in from the desktop: a list that makes a new row of each
/// file, a row whose file a drop replaces, a whole window.
///
/// ```ignore
/// DropZone::new("pads")
///     .accepts(["wav", "flac", "aiff"])
///     .hint("Drop audio files to add pads")
///     .on_drop(cx.listener(|this, dropped: &DroppedFiles, _, cx| this.add_pads(&dropped.accepted, cx)))
///     .children(rows)
/// ```
///
/// It lays its children out as a column. Its border is always there, transparent until a drag
/// it can read arrives, so nothing moves under the pointer that is about to let go. A drop with
/// nothing it reads still calls [`DropZone::on_drop`], with everything in `rejected`, so the
/// application can say why.
#[derive(IntoElement)]
pub struct DropZone {
    id: ElementId,
    base: gpui::Div,
    accepts: Vec<SharedString>,
    hint: Option<SharedString>,
    ring: bool,
    children: usize,
    on_drop: Option<DropHandler>,
}

impl DropZone {
    /// A drop target.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            base: div(),
            accepts: Vec::new(),
            hint: None,
            ring: false,
            children: 0,
            on_drop: None,
        }
    }

    /// The extensions it reads, without the dot: `["wav", "flac"]`. Without any it reads every
    /// file.
    pub fn accepts<S: Into<SharedString>>(
        mut self,
        extensions: impl IntoIterator<Item = S>,
    ) -> Self {
        self.accepts = extensions.into_iter().map(Into::into).collect();
        self
    }

    /// What a drop here does, shown in a dashed box while the zone has no children.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Lie over the whole of a `relative()` parent, a window or a panel, as a ring that lights
    /// while a drag it reads is over it. The parent's own content stays in charge of the
    /// pointer until a drag arrives.
    pub fn ring(mut self) -> Self {
        self.ring = true;
        self
    }

    /// Called when files are let go over it.
    pub fn on_drop(
        mut self,
        handler: impl Fn(&DroppedFiles, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drop = Some(Rc::new(handler));
        self
    }
}

impl Styled for DropZone {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for DropZone {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        let elements: Vec<AnyElement> = elements.into_iter().collect();
        self.children += elements.len();
        self.base.extend(elements)
    }
}

impl RenderOnce for DropZone {
    fn render(mut self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let (accent, wash) = (colors.accent, colors.accent_wash);
        let empty = self.children == 0 && !self.ring;
        let hint = self.hint.clone();
        let accepts = Rc::new(std::mem::take(&mut self.accepts));
        let over_accepts = accepts.clone();
        let on_drop = self.on_drop.clone();
        crate::focus::selector(self.base.id(self.id.clone()), &self.id)
            .relative()
            .flex()
            .flex_col()
            .rounded(theme.shape.radius_md)
            .border_2()
            .border_color(gpui::transparent_black())
            .when(self.ring, |zone| zone.absolute().inset_0().rounded(px(0.)))
            .when(empty, |zone| {
                zone.border_dashed()
                    .border_color(colors.border_strong)
                    .min_h(px(72.))
                    .items_center()
                    .justify_center()
                    .children(hint.clone().map(|hint| {
                        Label::new(hint)
                            .size(TextSize::Small)
                            .color(TextColor::Muted)
                    }))
            })
            .drag_over::<ExternalPaths>(move |style, paths, _, _| {
                if paths.paths().iter().any(|path| reads(path, &over_accepts)) {
                    style.border_color(accent).bg(wash)
                } else {
                    style
                }
            })
            .on_drop(move |paths: &ExternalPaths, window, cx| {
                let dropped = sort_dropped(paths.paths(), &accepts);
                if let Some(on_drop) = &on_drop {
                    on_drop(&dropped, window, cx);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_is_read_by_extension_whatever_its_case() {
        let accepts: Vec<SharedString> = vec!["wav".into(), ".FLAC".into()];
        let paths = [
            PathBuf::from("/takes/Kick.WAV"),
            PathBuf::from("/takes/notes.pdf"),
            PathBuf::from("/takes/pad.flac"),
            PathBuf::from("/takes/folder"),
        ];
        let dropped = sort_dropped(&paths, &accepts);
        assert_eq!(
            dropped.accepted,
            vec![
                PathBuf::from("/takes/Kick.WAV"),
                PathBuf::from("/takes/pad.flac")
            ]
        );
        assert_eq!(
            dropped.rejected,
            vec![
                PathBuf::from("/takes/notes.pdf"),
                PathBuf::from("/takes/folder")
            ]
        );
        assert_eq!(sort_dropped(&paths, &[]).accepted.len(), 4);
    }
}
