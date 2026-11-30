//! The three-mode tool bar (Sylvain's proposal, approved by Jason
//! 2026-11-28; rules TMB-01..42): the toolbox shows in Open (icon and name
//! per button, group labels, the Transform row, as before) or Compact (one
//! column of icons, Tool Properties beside it). Its tabs are a vertical
//! strip on the viewport side that shows while the pointer is over the
//! tool bar (TMB-06) and floats over the view, so the view never moves
//! (TMB-08). Collapsed (TMB-09..11, TMB-30) comes in the next step.
//!
//! The mode is the user's choice, saved per layout (TMB-21, TMB-24); there
//! is no style preference and no second code path (TMB-23, TMB-26).
use super::*;
use theme::chrome;

/// The tool bar's mode (TMB-01).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ToolbarMode {
    /// Icon and name per button, group labels, the Transform row and Mesh
    /// Cleanup / New Mesh; Tool Properties below the tools (TMB-01, TMB-28).
    #[default]
    Open,
    /// One column of icons, groups split by a space; Tool Properties as
    /// a popover while a tool is active (TMB-03, TMB-04, TMB-29).
    Compact,
    /// Only the tab strip, always shown in its own column; a tab opens its
    /// tools in a pop-out beside it (TMB-09, TMB-11, TMB-30;
    /// toolbar_collapsed.rs).
    Collapsed,
}

impl ToolbarMode {
    /// In the order the edge arrows step through them (TMB-13a).
    pub(crate) const ALL: [Self; 3] = [Self::Open, Self::Compact, Self::Collapsed];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Compact => "Compact",
            Self::Collapsed => "Collapsed",
        }
    }

    /// The next mode toward Collapsed (`narrower`) or back toward Open,
    /// stopping at the ends (TMB-13a).
    pub(crate) fn step(self, narrower: bool) -> Self {
        let at = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        let to = if narrower {
            (at + 1).min(Self::ALL.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        Self::ALL[to]
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|m| m.label().eq_ignore_ascii_case(name.trim()))
    }

    /// The layout file's word: none for Open, so files stay as they were.
    pub(crate) fn file_name(self) -> Option<String> {
        (self != Self::Open).then(|| self.label().to_lowercase())
    }

    /// A layout file's mode: Open without one, or with a word this build
    /// doesn't know (TMB-22).
    pub(crate) fn from_file(name: Option<&str>) -> Self {
        name.and_then(Self::named).unwrap_or_default()
    }
}

/// How the tool bar's buttons look in Compact or in Collapsed's pop-out
/// (the maintainer, 2026-11-30; TMB-03, TMB-11): set separately for each
/// mode, per layout, in the Form Editor (`operandi.toolbox.buttons`).
/// Open keeps each form's own look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BarButtons {
    /// The icon alone, the name in the tooltip (Compact's default).
    Icons,
    /// The icon, then the name (Collapsed's default).
    IconsText,
    /// The name alone.
    Text,
}

impl BarButtons {
    /// In the order the Form Editor lists them.
    pub(crate) const ALL: [Self; 3] = [Self::Icons, Self::IconsText, Self::Text];

    /// The name the Form Editor shows.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Icons => "Icons only",
            Self::IconsText => "Icons + Text",
            Self::Text => "Text only",
        }
    }

    /// The command's and the layout file's word.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Icons => "icons",
            Self::IconsText => "both",
            Self::Text => "text",
        }
    }

    pub(crate) fn named(word: &str) -> Option<Self> {
        let word = word.trim();
        Self::ALL
            .into_iter()
            .find(|b| b.word().eq_ignore_ascii_case(word) || b.label().eq_ignore_ascii_case(word))
    }

    /// The forms' icon mode that draws this look.
    pub(crate) fn icon_mode(self) -> crate::form::command_form::IconMode {
        use crate::form::command_form::IconMode;
        match self {
            Self::Icons => IconMode::Icon,
            Self::IconsText => IconMode::Both,
            Self::Text => IconMode::Text,
        }
    }
}

/// A layout's button looks, one for Compact and one for Collapsed (the
/// maintainer, 2026-11-30): saved with the layout next to its mode
/// (TMB-21); files without them get the defaults, today's looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarButtonStyles {
    pub(crate) compact: BarButtons,
    pub(crate) collapsed: BarButtons,
}

impl Default for BarButtonStyles {
    fn default() -> Self {
        Self {
            compact: BarButtons::Icons,
            collapsed: BarButtons::IconsText,
        }
    }
}

impl BarButtonStyles {
    /// The look for `mode`; Open has none of its own (`None`).
    pub(crate) fn of(self, mode: ToolbarMode) -> Option<BarButtons> {
        match mode {
            ToolbarMode::Open => None,
            ToolbarMode::Compact => Some(self.compact),
            ToolbarMode::Collapsed => Some(self.collapsed),
        }
    }

    /// The layout file's words: none for a default, so files stay as
    /// they were.
    pub(crate) fn compact_file_word(self) -> Option<String> {
        let default = Self::default().compact;
        (self.compact != default).then(|| self.compact.word().to_owned())
    }

    pub(crate) fn collapsed_file_word(self) -> Option<String> {
        let default = Self::default().collapsed;
        (self.collapsed != default).then(|| self.collapsed.word().to_owned())
    }

    /// A layout file's looks: the default for a missing word or one this
    /// build doesn't know.
    pub(crate) fn from_file(compact: Option<&str>, collapsed: Option<&str>) -> Self {
        let default = Self::default();
        Self {
            compact: compact
                .and_then(BarButtons::named)
                .unwrap_or(default.compact),
            collapsed: collapsed
                .and_then(BarButtons::named)
                .unwrap_or(default.collapsed),
        }
    }
}

/// The tool bar's timings (TMB-15, TMB-32; Preferences > Defaults > UI).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timing {
    /// How long the tabs stay after the pointer leaves; `None` keeps them
    /// (Never, or pinned).
    pub hide: Option<f64>,
    /// Compact's tool name delay, s.
    pub tooltip: f32,
    /// A stacked button's hold time, s.
    pub hold: f64,
}

thread_local! {
    /// Per thread like the toolbox icon scale, so parallel tests don't see
    /// each other's. Until preferences apply: the defaults, pinned in tests.
    static TIMING: std::cell::Cell<Timing> = const {
        std::cell::Cell::new(Timing {
            hide: if cfg!(test) { None } else { Some(STRIP_HIDE_SECONDS) },
            tooltip: 0.25,
            hold: 0.35,
        })
    };
}

pub(crate) fn set_timing(timing: Timing) {
    TIMING.with(|t| t.set(timing));
}

/// The tabs' hide delay; `None`: they stay.
pub(crate) fn hide_delay() -> Option<f64> {
    TIMING.with(|t| t.get().hide)
}

/// How soon a Compact tool shows its name (TMB-15).
pub(crate) fn tooltip_delay() -> f32 {
    TIMING.with(|t| t.get().tooltip)
}

/// How long a stacked button is held before its list opens (TMB-14, 32).
pub(crate) fn hold_seconds() -> f64 {
    TIMING.with(|t| t.get().hold)
}

/// Tests: set the tabs' hide delay alone.
#[cfg(test)]
pub(crate) fn set_hide_delay(hide: Option<f64>) {
    TIMING.with(|t| t.set(Timing { hide, ..t.get() }));
}

/// How long the strip stays after the pointer leaves the tool bar and the
/// strip (TMB-06, TMB-32's default).
pub(crate) const STRIP_HIDE_SECONDS: f64 = 0.35;
/// How long a tap on the bar's edge shows the strip on a touch screen or
/// pen tablet (TMB-07).
pub(crate) const TOUCH_SHOW_SECONDS: f64 = 4.;
/// How far either side of the bar's edge a tap shows the strip (TMB-07).
const EDGE_TAP_REACH: f32 = 10.;
/// How far beside the strip the pointer still counts as over it. The
/// strip itself sits flush against the bar (Sylvain, 2026-11-30): the
/// divider it once left room for no longer drags (#166).
const STRIP_GAP: f32 = operandi_layout::GAP + 5.;

/// The tool bar's hover strip, frame to frame.
pub(crate) struct ToolbarState {
    /// When the pointer was last over the tool bar or its shown strip.
    last_inside: f64,
    /// A tap on the bar's edge shows the strip until then (TMB-07).
    touch_until: f64,
    /// The strip's rect this frame while it shows (tests, and presses on
    /// it stay off the view under it).
    pub(crate) strip_rect: Option<Rect>,
    /// The grip line's rect this frame while the strip hides (TMB-07).
    pub(crate) grip_rect: Option<Rect>,
    /// The bar's width in Open, which Tool Properties' popover and
    /// Collapsed's list take, and Open goes back to (views.rs).
    pub(crate) popout_width: Option<f32>,
    /// The mode the docked column still has the width of: set when the
    /// mode changes, applied to the dock tree on the next frame.
    pub(crate) laid_mode: Option<ToolbarMode>,
    /// This frame hides part of the bar's column (views.rs keeps its
    /// splits as they are meanwhile).
    pub(crate) narrow_frame: bool,
    /// The tab strip's right edge is being dragged (keeps it showing).
    /// The gesture belongs to the bar, not to the strip that started it,
    /// so one drag goes on through every mode (Jason, 2026-11-29).
    pub(crate) strip_drag: bool,
    /// How far the strip's edge sits outside the bar's column when that
    /// drag started: the pointer's x less this is the width asked for.
    pub(crate) strip_drag_offset: f32,
    /// The form being drawn in Compact shows its buttons' keys.
    pub(crate) compact_keys: bool,
    /// Where the pointer was when this drag entered its mode (or pressed):
    /// every later snap needs the same travel from here (Jason,
    /// 2026-11-29: each mode breaks loose after about the same travel).
    pub(crate) strip_drag_anchor: Option<f32>,
    /// When the drag entered Compact on its way through: it holds there a
    /// moment so it doesn't overshoot (Jason, 2026-11-29).
    pub(crate) strip_drag_since: f64,
    /// The mode beyond Compact that drag is heading for.
    pub(crate) strip_drag_through: Option<ToolbarMode>,
    /// Open's width when that drag started.
    pub(crate) strip_drag_open: Option<f32>,
    /// Open's bar width the strip's edge asks for (applied next frame).
    pub(crate) resize_to: Option<f32>,
    /// The bar's width when an edge drag started: Open's width to keep
    /// if the drag snaps to Compact.
    pub(crate) edge_drag_width: Option<f32>,
    /// Tool Properties' popover this frame, while it shows.
    pub(crate) popout_rect: Option<Rect>,
    /// Where the popover was left: it comes back there (Jason,
    /// 2026-11-28). `None` until first shown.
    pub(crate) popout_at: Option<Pos2>,
    /// The popover's own size: set the first time it shows, then changed
    /// only by its corner grip (Jason, 2026-11-28).
    pub(crate) popout_size: Option<Vec2>,
    /// The form being drawn is the tool bar's, in Compact (toolbox_form.rs).
    pub(crate) drawing_compact: bool,
    /// The form being drawn is Collapsed's pop-out: one tool per row
    /// (toolbox_form.rs).
    pub(crate) drawing_list: bool,
    /// The form being drawn is Collapsed's pop-out: its buttons show no
    /// keys (they stay in the tooltips; Sylvain, 2026-11-30).
    pub(crate) drawing_popout: bool,
    /// The look of the buttons being drawn in Compact or in Collapsed's
    /// pop-out (`BarButtons`; Open draws each form's own).
    pub(crate) bar_icons: Option<crate::form::command_form::IconMode>,
    /// Compact's column width for its button look with names, fitted to
    /// the widest name in the set's tabs (`None`: icons only).
    pub(crate) compact_fit: Option<f32>,
    /// Collapsed: each tab's pop-out content height, as last drawn, so the
    /// pop-out is only as tall as its tools and opens in place.
    pub(crate) flyout_content: Vec<(crate::toolbox::Category, f32)>,
    /// Collapsed is drawing over the views (no panel of its own).
    pub(crate) collapsed_floating: bool,
    /// Collapsed: the strip's rect this frame.
    pub(crate) collapsed_strip: Option<Rect>,
    /// Collapsed: the tab whose tools pop out beside the strip (TMB-11).
    pub(crate) flyout: Option<toolbox::Category>,
    /// The pop-out's rect this frame, while it shows.
    pub(crate) flyout_rect: Option<Rect>,
    /// A tool was picked from the pop-out: it stays, with Tool Properties
    /// beside the icons, until the tool is dropped (TMB-30).
    pub(crate) flyout_locked: bool,
    /// A tool was active last frame (TMB-44: picking one closes the
    /// pop-out while Tool Properties is a panel elsewhere).
    pub(crate) flyout_tool: bool,
    /// When the pointer was last over the strip or the pop-out.
    pub(crate) flyout_inside_at: f64,
}

impl Default for ToolbarState {
    fn default() -> Self {
        Self {
            last_inside: f64::NEG_INFINITY,
            touch_until: f64::NEG_INFINITY,
            strip_rect: None,
            grip_rect: None,
            popout_width: None,
            laid_mode: None,
            narrow_frame: false,
            strip_drag: false,
            strip_drag_offset: 0.,
            compact_keys: false,
            strip_drag_anchor: None,
            strip_drag_since: 0.,
            strip_drag_through: None,
            strip_drag_open: None,
            resize_to: None,
            edge_drag_width: None,
            popout_rect: None,
            popout_at: None,
            popout_size: None,
            drawing_compact: false,
            drawing_list: false,
            drawing_popout: false,
            bar_icons: None,
            compact_fit: None,
            flyout_content: Vec::new(),
            collapsed_floating: false,
            collapsed_strip: None,
            flyout: None,
            flyout_rect: None,
            flyout_locked: false,
            flyout_tool: false,
            flyout_inside_at: f64::NEG_INFINITY,
        }
    }
}

/// The icon column's width in Compact: one cell plus the panel's inset
/// (TMB-04: never two buttons side by side).
pub(crate) fn compact_width() -> f32 {
    toolbox::cell_height() + 2. * toolbox::DOCK_PANEL_INSET
}

/// The tool bar's width in Collapsed: just the tab strip (TMB-09).
pub(crate) fn collapsed_width() -> f32 {
    toolbox::VERTICAL_TOOL_TABS_WIDTH + STRIP_EDGE_GRAB
}

/// A scroll the tool list's arrows asked for last frame: the offset to
/// show now.
pub(crate) fn take_scroll_jump(ui: &Ui) -> Option<f32> {
    ui.data_mut(|d| d.remove_temp::<f32>(Id::new("toolbox-body-jump")))
}

/// Open's width when a layout opened in Compact or Collapsed and has
/// never been Open this session.
pub(crate) const OPEN_DEFAULT: f32 = 245.;
/// How wide the tab strip's grip is: the visible bar down its right edge
/// that drags the tool bar's edge (Sylvain, 2026-11-30).
pub(crate) const STRIP_EDGE_GRAB: f32 = 3.;

/// The tabs' part of a tab strip: all of it but the grip on its right.
pub(crate) fn tabs_of(strip: Rect) -> Rect {
    Rect::from_min_max(
        strip.min,
        pos2(strip.right() - STRIP_EDGE_GRAB, strip.bottom()),
    )
}

/// The strip's grip, a bar down its right edge: darker than the strip,
/// a little lighter while the pointer is on it or dragging it.
pub(crate) fn paint_grip(ui: &Ui, grip: Rect, lit: bool) {
    let fill = if lit {
        chrome::hover()
    } else {
        chrome::border()
    };
    ui.painter().rect_filled(grip, 0., fill);
}
/// A share that is as good as no width (Collapsed's hidden column).
const SLIVER: f32 = 0.001;

/// The Tool Properties popover's height at most (Compact).
const POPOUT_HEIGHT: f32 = 560.;

/// The Tool Properties popover's smallest size, and its corner grip.
const POPOUT_MIN: Vec2 = vec2(180., 140.);
const GRIP: f32 = 12.;

/// How far the strip's edge is dragged before the bar snaps to the next
/// mode, the same for every step either way (TMB-13b; Jason, 2026-11-29).
const EDGE_SNAP: f32 = 40.;
/// How long one drag holds in Compact on its way through (Jason,
/// 2026-11-29: a brief pause, so the drag doesn't overshoot it).
const COMPACT_PAUSE: f64 = 0.3;

/// How tall a scroll cue at the top or bottom of the tool list is.
const CUE_HEIGHT: f32 = 12.;

/// The docked tool bar's column: its split (Toolbox above Tool
/// Properties), the side-by-side row it sits in, and Tool Properties.
pub(crate) struct BarColumn {
    pub row: egui_tiles::TileId,
    pub split: egui_tiles::TileId,
    pub props: egui_tiles::TileId,
}

/// The shipped arrangement only: Toolbox above Tool Properties in a
/// column of a side-by-side row with the views. Anything else keeps
/// Open's look (provisional).
pub(crate) fn bar_column(tree: &egui_tiles::Tree<operandi_layout::Pane>) -> Option<BarColumn> {
    use egui_tiles::{Container, LinearDir, Tile};
    use operandi_layout::Pane;
    let toolbox = tree.tiles.find_pane(&Pane::Toolbox)?;
    let props = tree.tiles.find_pane(&Pane::ToolProperties)?;
    let split = tree.tiles.parent_of(toolbox)?;
    if tree.tiles.parent_of(props) != Some(split) {
        return None;
    }
    match tree.tiles.get(split)? {
        Tile::Container(Container::Linear(l))
            if l.dir == LinearDir::Vertical && l.children == [toolbox, props] => {}
        _ => return None,
    }
    let row = tree.tiles.parent_of(split)?;
    match tree.tiles.get(row)? {
        Tile::Container(Container::Linear(l)) if l.dir == LinearDir::Horizontal => {}
        _ => return None,
    }
    Some(BarColumn { row, split, props })
}

/// Whether `id` is, or holds, a view-area pane (a view or empty panel).
fn holds_a_view(tree: &egui_tiles::Tree<operandi_layout::Pane>, id: egui_tiles::TileId) -> bool {
    match tree.tiles.get(id) {
        Some(egui_tiles::Tile::Pane(p)) => p.key().is_some(),
        Some(egui_tiles::Tile::Container(c)) => c.children().any(|&t| holds_a_view(tree, t)),
        None => false,
    }
}

/// The children of a container laid out this frame: visible ones, and
/// `also` though it is hidden (the bar's column in Collapsed).
fn laid_children(
    tree: &egui_tiles::Tree<operandi_layout::Pane>,
    id: egui_tiles::TileId,
) -> Vec<egui_tiles::TileId> {
    let Some(egui_tiles::Tile::Container(c)) = tree.tiles.get(id) else {
        return Vec::new();
    };
    c.children()
        .copied()
        .filter(|&c| tree.tiles.is_visible(c))
        .collect()
}

/// A side-by-side split's children with their widths in points, its
/// shares rewritten as those widths (the layout doesn't change: shares
/// are relative). `width`: the split's width, or its rect's.
fn widths_of(
    tree: &mut egui_tiles::Tree<operandi_layout::Pane>,
    id: egui_tiles::TileId,
    width: Option<f32>,
) -> Option<Vec<(egui_tiles::TileId, f32)>> {
    use egui_tiles::{Container, LinearDir, Tile};
    let width = match width {
        Some(w) => w,
        None => tree.tiles.rect(id)?.width(),
    };
    let kids = laid_children(tree, id);
    let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(id) else {
        return None;
    };
    if linear.dir != LinearDir::Horizontal || kids.is_empty() {
        return None;
    }
    let total: f32 = kids.iter().map(|&c| linear.shares[c]).sum();
    if total <= 0. {
        return None;
    }
    let available = width - operandi_layout::GAP * (kids.len() - 1) as f32;
    let widths: Vec<_> = kids
        .iter()
        .map(|&c| (c, available * linear.shares[c] / total))
        .collect();
    for &(c, w) in &widths {
        linear.shares.set_share(c, w.max(SLIVER));
    }
    Some(widths)
}

/// Give `tile` (`width` wide) `delta` more width, and inside it its child
/// nearest the bar, all the way down: the views next to the bar take the
/// change; panels beyond keep their width.
fn widen_near_bar(
    tree: &mut egui_tiles::Tree<operandi_layout::Pane>,
    tile: egui_tiles::TileId,
    width: f32,
    delta: f32,
    first: bool,
) {
    use egui_tiles::{Container, Tile};
    let Some(widths) = widths_of(tree, tile, Some(width)) else {
        return;
    };
    let near = if first { widths.first() } else { widths.last() };
    let Some(&(child, child_width)) = near else {
        return;
    };
    if let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(tile) {
        linear
            .shares
            .set_share(child, (child_width + delta).max(SLIVER));
    }
    widen_near_bar(tree, child, child_width, delta, first);
}

/// The bar column's width now, in points (0 while hidden).
pub(crate) fn bar_width(
    tree: &egui_tiles::Tree<operandi_layout::Pane>,
    bar: &BarColumn,
) -> Option<f32> {
    if !tree.tiles.is_visible(bar.split) {
        return Some(0.);
    }
    let rect = tree.tiles.rect(bar.row)?;
    let kids = laid_children(tree, bar.row);
    let egui_tiles::Tile::Container(egui_tiles::Container::Linear(linear)) =
        tree.tiles.get(bar.row)?
    else {
        return None;
    };
    let total: f32 = kids.iter().map(|&c| linear.shares[c]).sum();
    let available = rect.width() - operandi_layout::GAP * kids.len().saturating_sub(1) as f32;
    (total > 0.).then(|| available * linear.shares[bar.split] / total)
}

/// Set the bar column `to` points wide (Jason, 2026-11-28/29): the
/// difference goes to the views beside it, and the panels beyond keep
/// their width. A width of 0 leaves the column at Compact's width for
/// the frames it is hidden (Collapsed). The tree keeps this until the
/// mode changes again.
pub(crate) fn set_bar_width(
    tree: &mut egui_tiles::Tree<operandi_layout::Pane>,
    bar: &BarColumn,
    now: f32,
    to: f32,
) -> Option<()> {
    use egui_tiles::{Container, Tile};
    let kids = laid_children(tree, bar.row);
    // Laid out as if the column showed (it may be hidden in Collapsed).
    let mut kids_with = kids.clone();
    if !kids_with.contains(&bar.split)
        && let Some(Tile::Container(c)) = tree.tiles.get(bar.row)
    {
        kids_with = c
            .children()
            .copied()
            .filter(|&k| k == bar.split || tree.tiles.is_visible(k))
            .collect();
    }
    let at = kids_with.iter().position(|&c| c == bar.split)?;
    let right = kids_with[at + 1..]
        .iter()
        .copied()
        .find(|&c| holds_a_view(tree, c));
    let left = kids_with[..at]
        .iter()
        .rev()
        .copied()
        .find(|&c| holds_a_view(tree, c));
    let (neighbour, first) = match (right, left) {
        (Some(n), _) => (n, true),
        (None, Some(n)) => (n, false),
        (None, None) => return None,
    };
    let widths = widths_of(tree, bar.row, None)?;
    let neighbour_width = widths.iter().find(|(c, _)| *c == neighbour)?.1;
    let delta = now - to;
    // Collapsed: the hidden column keeps a sliver of share; the views
    // took its width.
    let column = to.max(SLIVER);
    if let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(bar.row) {
        linear.shares.set_share(bar.split, column);
        linear
            .shares
            .set_share(neighbour, (neighbour_width + delta).max(SLIVER));
    }
    widen_near_bar(tree, neighbour, neighbour_width, delta, first);
    Some(())
}

impl Operandi {
    /// A tool (or utility, or brush) is active: Tool Properties has
    /// something to show.
    pub(crate) fn tool_is_active(&self) -> bool {
        self.tool_properties_title() != "Tool Properties"
    }

    /// TMB-43, TMB-44: a Tool Properties panel is a tab somewhere (a panel
    /// group, a docked or floating tab): it is where tool properties show,
    /// and the tool bar shows none.
    pub(crate) fn tool_properties_elsewhere(&self) -> bool {
        use crate::panel_registry::PanelKind;
        let kind = PanelKind::ToolProperties;
        self.upper_frame.tabs.contains(&kind)
            || self.lower_frame.tabs.contains(&kind)
            || self
                .views
                .dock_tabs
                .values()
                .any(|slot| crate::layouts::kind_named(&slot.kind) == Some(kind))
    }

    /// Give the docked bar column its mode's width when the mode has
    /// changed (once; the tree keeps it), and hold Compact's width against
    /// divider drags. Remembers Open's width for going back.
    pub(crate) fn lay_bar(
        &mut self,
        tree: &mut egui_tiles::Tree<operandi_layout::Pane>,
        bar: &BarColumn,
    ) {
        let mode = self.toolbar_mode();
        // A layout just put on the window: what width does it have?
        let from = match self.toolbar.laid_mode {
            Some(laid) => laid,
            None => {
                let Some(now) = bar_width(tree, bar) else {
                    return;
                };
                let guess = if now < compact_width() * 0.5 {
                    ToolbarMode::Collapsed
                } else if now <= self.compact_bar_width() + 2. {
                    ToolbarMode::Compact
                } else {
                    ToolbarMode::Open
                };
                self.toolbar.laid_mode = Some(guess);
                guess
            }
        };
        if from == mode {
            match mode {
                ToolbarMode::Open if self.toolbar.resize_to.is_some() => {
                    let to = self.toolbar.resize_to.take().unwrap_or_default();
                    if let Some(now) = bar_width(tree, bar)
                        && (now - to).abs() > 0.25
                    {
                        set_bar_width(tree, bar, now, to);
                    }
                    self.toolbar.popout_width = Some(to);
                }
                ToolbarMode::Open => {
                    self.toolbar.popout_width = bar_width(tree, bar).or(self.toolbar.popout_width);
                }
                ToolbarMode::Compact => {
                    let want = self.compact_bar_width();
                    if let Some(now) = bar_width(tree, bar)
                        && (now - want).abs() > 0.5
                    {
                        set_bar_width(tree, bar, now, want);
                    }
                }
                ToolbarMode::Collapsed => {}
            }
            return;
        }
        // Collapsed keeps the column a sliver wide in the tree (it hides
        // while drawing), so its width now is what it measures.
        let now = bar_width(tree, bar);
        let Some(now) = now else {
            return;
        };
        if from == ToolbarMode::Open {
            self.toolbar.popout_width = Some(self.toolbar.edge_drag_width.take().unwrap_or(now));
        }
        let to = match mode {
            ToolbarMode::Open => self.toolbar.popout_width.unwrap_or(OPEN_DEFAULT),
            ToolbarMode::Compact => self.compact_bar_width(),
            ToolbarMode::Collapsed => 0.,
        };
        if set_bar_width(tree, bar, now, to).is_some() {
            self.toolbar.laid_mode = Some(mode);
        }
    }

    pub(crate) fn toolbar_mode(&self) -> ToolbarMode {
        self.layouts.toolbar_mode
    }

    /// TMB-05: only how the tool bar looks changes; the active tool and
    /// the shown tab stay.
    pub(crate) fn set_toolbar_mode(&mut self, mode: ToolbarMode) {
        self.layouts.toolbar_mode = mode;
        self.status = format!("Tool bar: {}", mode.label());
    }

    /// `operandi.toolbox.mode <mode>` (TMB-13d, TMB-27): Open, Compact or
    /// Collapsed; bare steps to the next, from Collapsed back to Open.
    pub(crate) fn toolbar_mode_line(&mut self, rest: &str) {
        let args = command::tokens(rest).unwrap_or_default();
        let wanted = operandi_core::command_args::bind("operandi.toolbox.mode", &args, &["mode"])
            .ok()
            .and_then(|b| b[0].map(str::to_owned));
        let mode = match wanted.as_deref() {
            None => match self.toolbar_mode() {
                ToolbarMode::Collapsed => ToolbarMode::Open,
                mode => mode.step(true),
            },
            Some(word) => match ToolbarMode::named(word) {
                Some(mode) => mode,
                None => {
                    self.status = format!(
                        "operandi.toolbox.mode: mode: is open, compact or collapsed, not {word}"
                    );
                    return;
                }
            },
        };
        self.set_toolbar_mode(mode);
    }

    /// Whether `operandi.toolbox.mode <rest>` names the mode showing.
    pub(crate) fn toolbar_mode_lit(&self, rest: &str) -> Option<bool> {
        let args = command::tokens(rest).ok()?;
        let b =
            operandi_core::command_args::bind("operandi.toolbox.mode", &args, &["mode"]).ok()?;
        Some(ToolbarMode::named(b[0]?)? == self.toolbar_mode())
    }

    /// The look of the tool bar's buttons in `mode` in this layout (the
    /// maintainer, 2026-11-30); `None` in Open, where each form keeps its
    /// own.
    pub(crate) fn bar_buttons(&self, mode: ToolbarMode) -> Option<BarButtons> {
        self.layouts.bar_buttons.of(mode)
    }

    /// Sets the look of the buttons in Compact or Collapsed for this
    /// layout. Only how the bar looks changes (TMB-05).
    pub(crate) fn set_bar_buttons(&mut self, mode: ToolbarMode, look: BarButtons) {
        match mode {
            ToolbarMode::Open => return,
            ToolbarMode::Compact => self.layouts.bar_buttons.compact = look,
            ToolbarMode::Collapsed => self.layouts.bar_buttons.collapsed = look,
        }
        // The pop-out's remembered heights were for the old look.
        self.toolbar.flyout_content.clear();
        self.status = format!("Tool bar: {} in {}", look.label(), mode.label());
    }

    /// `operandi.toolbox.buttons mode:<compact|collapsed>
    /// style:<icons|both|text>` (the maintainer, 2026-11-30).
    pub(crate) fn bar_buttons_line(&mut self, rest: &str) {
        let parsed = command::tokens(rest)
            .map_err(|e| e.to_string())
            .and_then(|args| {
                operandi_core::command_args::bind(
                    "operandi.toolbox.buttons",
                    &args,
                    &["mode", "style"],
                )
                .map(|b| (b[0].map(str::to_owned), b[1].map(str::to_owned)))
                .map_err(|e| e.to_string())
            });
        let (mode, style) = match parsed {
            Ok(words) => words,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let mode = match mode.as_deref().map(ToolbarMode::named) {
            Some(Some(m @ (ToolbarMode::Compact | ToolbarMode::Collapsed))) => m,
            _ => {
                self.status = format!(
                    "operandi.toolbox.buttons: mode: is compact or collapsed, not {}",
                    mode.as_deref().unwrap_or("missing")
                );
                return;
            }
        };
        let Some(look) = style.as_deref().and_then(BarButtons::named) else {
            self.status = format!(
                "operandi.toolbox.buttons: style: is icons, both or text, not {}",
                style.as_deref().unwrap_or("missing")
            );
            return;
        };
        self.set_bar_buttons(mode, look);
    }

    /// Whether `operandi.toolbox.buttons <rest>` names the look showing.
    pub(crate) fn bar_buttons_lit(&self, rest: &str) -> Option<bool> {
        let args = command::tokens(rest).ok()?;
        let b = operandi_core::command_args::bind(
            "operandi.toolbox.buttons",
            &args,
            &["mode", "style"],
        )
        .ok()?;
        let mode = ToolbarMode::named(b[0]?)?;
        Some(self.bar_buttons(mode)? == BarButtons::named(b[1]?)?)
    }

    /// Compact's column width: one icon cell, or with names, as wide as
    /// the widest name in the set's tabs needs (the maintainer,
    /// 2026-11-30), measured as the bar draws (`compact_fit`).
    pub(crate) fn compact_bar_width(&self) -> f32 {
        match self.layouts.bar_buttons.compact {
            BarButtons::Icons => compact_width(),
            _ => self.toolbar.compact_fit.unwrap_or_else(compact_width),
        }
    }

    /// Compact's Tool Properties (Jason, 2026-11-28): a popover, as
    /// Viewport Properties is (UIC-181), `width` wide, beside the icon
    /// `column` the first time. It shows while a tool is active and stays
    /// until the tool is dropped (no roll-off); its title strip drags it,
    /// and it comes back where it was left. The circle drops the tool.
    /// Returns its rect while it shows.
    pub(super) fn tool_properties_popout(
        &mut self,
        ui: &Ui,
        column: Rect,
        width: f32,
    ) -> Option<Rect> {
        let title = self.tool_properties_title();
        if !self.tool_is_active() {
            self.toolbar.popout_rect = None;
            return None;
        }
        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        // Where and how big it was left, kept across restarts.
        if self.toolbar.popout_size.is_none()
            && let Some([x, y, w, h]) = self.ui_preferences.tool_properties_popover
        {
            self.toolbar.popout_at = Some(pos2(x as f32, y as f32));
            self.toolbar.popout_size = Some(vec2(w as f32, h as f32).max(POPOUT_MIN));
        }
        // Its own size (Jason, 2026-11-28): set the first time it shows,
        // then only its corner grip changes it, never the window.
        let size = *self
            .toolbar
            .popout_size
            .get_or_insert(vec2(width, column.height().min(POPOUT_HEIGHT)));
        let size = size.min(screen.size() - vec2(16., 16.));
        let at = self
            .toolbar
            .popout_at
            .unwrap_or(pos2(column.right() + 8., column.top() + 8.));
        let mut action = crate::popup_title::TitleAction::None;
        let mut resized = Vec2::ZERO;
        let shown = egui::Area::new(Id::new("tool-properties-popout"))
            .order(egui::Order::Foreground)
            .constrain_to(screen)
            .fixed_pos(at)
            .fade_in(false)
            .show(&ctx, |ui| {
                let frame = egui::Frame::popup(ui.style()).fill(theme::popup_fill());
                let inner = size - frame.total_margin().sum();
                frame.show(ui, |ui| {
                    ui.set_min_size(inner);
                    ui.set_max_size(inner);
                    ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                    action = crate::popup_title::title_bar(ui, title, true);
                    let body = ui.available_rect_before_wrap();
                    self.tool_properties_panel(ui, body, false);
                });
                // The corner grip resizes it.
                let outer = ui.min_rect();
                let grip = Rect::from_min_max(outer.max - Vec2::splat(GRIP), outer.max);
                let response =
                    ui.interact(grip, Id::new("tool-properties-popout-grip"), Sense::drag());
                if response.dragged() {
                    resized = response.drag_delta();
                }
                if response.hovered() || response.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                self.toolbox_rects
                    .insert("Tool Properties popover grip".into(), grip);
                let stroke = Stroke::new(1.0f32, chrome::disabled_text());
                for i in 1..=3 {
                    let d = i as f32 * 3.;
                    ui.painter()
                        .line_segment([outer.max - vec2(d, 2.), outer.max - vec2(2., d)], stroke);
                }
            });
        let rect = shown.response.rect;
        self.toolbar.popout_rect = Some(rect);
        self.toolbar.popout_at = Some(rect.min);
        match action {
            crate::popup_title::TitleAction::Drag(delta) => {
                self.toolbar.popout_at = Some(rect.min + delta);
            }
            crate::popup_title::TitleAction::Circle => self.run(Command::Drop),
            crate::popup_title::TitleAction::None => {}
        }
        if resized != Vec2::ZERO
            && let Some(size) = &mut self.toolbar.popout_size
        {
            *size = (*size + resized).max(POPOUT_MIN);
        }
        // Saved once a move or resize is let go.
        if let (Some(at), Some(size)) = (self.toolbar.popout_at, self.toolbar.popout_size) {
            let place = [
                at.x.round() as i32,
                at.y.round() as i32,
                size.x.round() as i32,
                size.y.round() as i32,
            ];
            if self.ui_preferences.tool_properties_popover != Some(place)
                && !ctx.input(|i| i.pointer.any_down())
            {
                self.ui_preferences.tool_properties_popover = Some(place);
                self.save_ui_preferences();
            }
        }
        Some(rect)
    }

    /// The tool list's scroll cues (Jason, 2026-11-28): with no scroll bar,
    /// a small arrow at the top or bottom shows there are more tools that
    /// way; clicking it scrolls most of a page.
    pub(super) fn tool_scroll_cues<R>(
        &mut self,
        ui: &Ui,
        scrolled: &egui::scroll_area::ScrollAreaOutput<R>,
    ) {
        let view = scrolled.inner_rect;
        let offset = scrolled.state.offset.y;
        let end = (scrolled.content_size.y - view.height()).max(0.);
        for (up, key) in [(true, "Scroll tools up"), (false, "Scroll tools down")] {
            let more = if up { offset > 0.5 } else { offset < end - 0.5 };
            if !more {
                continue;
            }
            let rect = if up {
                Rect::from_min_size(view.min, vec2(view.width(), CUE_HEIGHT))
            } else {
                Rect::from_min_max(pos2(view.left(), view.bottom() - CUE_HEIGHT), view.max)
            };
            // Its own id per copy: the toolbox can draw twice in a frame (a
            // popover beside the docked one).
            let response = ui.interact(rect, ui.id().with(key), Sense::click());
            self.toolbox_rects.insert(key.into(), rect);
            let fill = if response.hovered() {
                chrome::hover()
            } else {
                chrome::header()
            };
            ui.painter().rect_filled(rect, 2., fill.gamma_multiply(0.9));
            let c = rect.center();
            let (w, h) = (5., 3.);
            let points = if up {
                vec![c + vec2(0., -h), c + vec2(w, h), c + vec2(-w, h)]
            } else {
                vec![c + vec2(0., h), c + vec2(-w, -h), c + vec2(w, -h)]
            };
            ui.painter().add(egui::Shape::convex_polygon(
                points,
                chrome::text(),
                Stroke::NONE,
            ));
            if response.on_hover_text(key).clicked() {
                let page = (view.height() * 0.8).max(CUE_HEIGHT);
                let to = if up { offset - page } else { offset + page }.clamp(0., end);
                ui.data_mut(|d| d.insert_temp(Id::new("toolbox-body-jump"), to));
                ui.ctx().request_repaint();
            }
        }
    }

    /// `operandi.toolbox.pinTabs on:<bool>` (Jason, 2026-11-28): pin the
    /// tool tabs so they stay showing (TMB-25), or let them hide again;
    /// bare toggles.
    pub(crate) fn pin_tabs_line(&mut self, rest: &str) {
        let args = command::tokens(rest).unwrap_or_default();
        let on = operandi_core::command_args::bind("operandi.toolbox.pinTabs", &args, &["on"])
            .ok()
            .and_then(|b| b[0].map(str::to_owned));
        let pinned = self.ui_preferences.tool_tabs_pinned;
        let pin = match on.as_deref() {
            None => !pinned,
            Some(word) => {
                match operandi_core::command_args::boolean("operandi.toolbox.pinTabs", word) {
                    Ok(on) => on,
                    Err(error) => {
                        self.status = error.to_string();
                        return;
                    }
                }
            }
        };
        self.ui_preferences.tool_tabs_pinned = pin;
        self.ui_preferences.apply();
        self.save_ui_preferences();
        self.status = if pin {
            "Tool tabs pinned"
        } else {
            "Tool tabs hide when not in use"
        }
        .into();
    }

    /// Whether the tool tabs are pinned (the command's lit state).
    pub(crate) fn tabs_pinned(&self) -> bool {
        self.ui_preferences.tool_tabs_pinned
    }

    /// TMB-13 (Jason, 2026-11-29): the tab strip's right edge is the tool
    /// bar's handle in every mode, with the resize cursor. Dragged, it
    /// resizes Open's bar and snaps between the modes: inward past Open's
    /// narrowest to Compact, further to Collapsed, outward back.
    /// `column` is the bar.
    pub(super) fn strip_edge(&mut self, ui: &Ui, strip: Rect, column: Rect) {
        let edge = Rect::from_min_max(
            pos2(strip.right() - STRIP_EDGE_GRAB, strip.top()),
            strip.max,
        );
        let response = ui.interact(edge, ui.id().with("tool-tab-strip-edge"), Sense::drag());
        self.toolbox_rects
            .insert("Tool tab strip edge".into(), edge);
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        paint_grip(
            ui,
            edge,
            response.hovered() || response.dragged() || self.toolbar.strip_drag,
        );
        if response.drag_started() {
            self.start_strip_drag(strip.right() - column.right());
        }
    }

    /// A press on the strip's edge (any mode) starts the bar's edge drag;
    /// `offset` is how far the edge sits outside the bar's column.
    pub(super) fn start_strip_drag(&mut self, offset: f32) {
        self.toolbar.strip_drag = true;
        self.toolbar.strip_drag_offset = offset;
        self.toolbar.strip_drag_anchor = None;
        self.toolbar.strip_drag_since = 0.;
        self.toolbar.strip_drag_through = None;
        self.toolbar.strip_drag_open = self.toolbar.popout_width;
    }

    /// TMB-13: the strip edge's drag, run once a frame whichever mode is
    /// showing. In Open it sizes the bar; past Open's narrowest it snaps
    /// to Compact, further in to Collapsed, and back out the same way, all
    /// in one drag: the strip that started it may be gone after a snap.
    /// `column_left` is the bar's left edge.
    pub(crate) fn strip_edge_gesture(&mut self, ctx: &egui::Context, column_left: f32) {
        if !self.toolbar.strip_drag {
            return;
        }
        let (down, pointer, pressed, now) = ctx.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.interact_pos(),
                i.pointer.press_origin(),
                i.time,
            )
        });
        if !down {
            self.toolbar.strip_drag = false;
            return;
        }
        ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        let Some(at) = pointer else {
            return;
        };
        let anchor = *self
            .toolbar
            .strip_drag_anchor
            .get_or_insert(pressed.unwrap_or(at).x);
        let mode = self.toolbar_mode();
        let open_min = operandi_layout::Pane::Toolbox.dock_min_size()[0];
        let width = at.x - column_left - self.toolbar.strip_drag_offset;
        let to = match mode {
            // Open follows the pointer down to its narrowest, then snaps.
            ToolbarMode::Open if width < open_min - EDGE_SNAP => ToolbarMode::Compact,
            ToolbarMode::Open => {
                self.toolbar.resize_to = Some(width.max(open_min));
                return;
            }
            ToolbarMode::Compact if at.x < anchor - EDGE_SNAP => ToolbarMode::Collapsed,
            ToolbarMode::Compact if at.x > anchor + EDGE_SNAP => ToolbarMode::Open,
            ToolbarMode::Collapsed if at.x > anchor + EDGE_SNAP => ToolbarMode::Compact,
            _ => return,
        };
        // Passing through Compact holds there a moment; turning back
        // doesn't wait.
        let paused = mode == ToolbarMode::Compact
            && now - self.toolbar.strip_drag_since < COMPACT_PAUSE
            && Some(to) == self.toolbar.strip_drag_through;
        if paused {
            ctx.request_repaint();
            return;
        }
        if mode == ToolbarMode::Open {
            // Open's width before the drag is what Open comes back to.
            self.toolbar.edge_drag_width = self.toolbar.strip_drag_open;
            self.toolbar.resize_to = None;
        }
        // The next snap counts its travel from here.
        self.toolbar.strip_drag_anchor = Some(at.x);
        self.toolbar.strip_drag_since = now;
        // The mode beyond Compact this drag is heading for.
        self.toolbar.strip_drag_through = (to == ToolbarMode::Compact).then_some(match mode {
            ToolbarMode::Open => ToolbarMode::Collapsed,
            _ => ToolbarMode::Open,
        });
        if to == ToolbarMode::Open {
            // Open comes back at its own width and the rest of the drag
            // sizes it from there, without a jump.
            let open = self.toolbar.popout_width.unwrap_or(OPEN_DEFAULT);
            self.toolbar.strip_drag_offset = at.x - column_left - open;
        }
        self.execute(&format!(
            "operandi.toolbox.mode {}",
            to.label().to_lowercase()
        ));
    }

    /// Jason, 2026-11-29: the divider between the tool bar's column and
    /// the views no longer drags or lights up; the bar is sized by its
    /// tab strip's edge only. Drawn after the dock tree, this takes the
    /// pointer over that divider before the split library's own line.
    pub(crate) fn block_bar_divider(
        &self,
        ui: &Ui,
        tree: &egui_tiles::Tree<operandi_layout::Pane>,
    ) {
        let Some(bar) = bar_column(tree) else {
            return;
        };
        if !tree.tiles.is_visible(bar.split) {
            return;
        }
        let Some(egui_tiles::Tile::Container(egui_tiles::Container::Linear(row))) =
            tree.tiles.get(bar.row)
        else {
            return;
        };
        let visible: Vec<_> = row
            .children
            .iter()
            .copied()
            .filter(|&c| tree.tiles.is_visible(c))
            .collect();
        let Some(next) = visible
            .iter()
            .position(|&c| c == bar.split)
            .and_then(|i| visible.get(i + 1))
        else {
            return;
        };
        let (Some(column), Some(next)) = (tree.tiles.rect(bar.split), tree.tiles.rect(*next))
        else {
            return;
        };
        let x = (column.right() + next.left()) / 2.;
        let reach = ui.style().interaction.resize_grab_radius_side + 1.;
        let line = Rect::from_min_max(
            pos2(x - reach, column.top()),
            pos2(x + reach, column.bottom()),
        );
        let _ = ui.interact(
            line,
            ui.id().with("tool-bar-divider-off"),
            Sense::click_and_drag(),
        );
    }

    /// Whether `at` is on the tool bar's strip or pop-out, which float
    /// over the view: presses there are theirs (TMB-08).
    pub(crate) fn over_toolbar_float(&self, at: Pos2) -> bool {
        // The strip edge's drag owns the pointer until release, wherever
        // the strip has moved to.
        self.toolbar.strip_drag
            || [
                self.toolbar.strip_rect,
                self.toolbar.popout_rect,
                self.toolbar.flyout_rect,
            ]
            .into_iter()
            .flatten()
            .any(|r| r.contains(at))
    }

    /// The toolbox's own tab strip (TMB-02, TMB-06..08): a vertical strip
    /// on the viewport side of `column` (the tool bar, Tool Properties
    /// beside it in Compact), floating over the view in its own layer so
    /// the view never moves and a press on it never reaches the view. It
    /// shows while the pointer is over the tool bar or the strip and for
    /// the hide delay after; while hidden a thin grip line marks the bar's
    /// edge, and a tap there on a touch screen shows it for a few seconds.
    pub(super) fn tool_tab_strip(
        &mut self,
        ui: &mut Ui,
        categories: &toolbox::CategoryTabs,
        column: Rect,
    ) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        // Flush with the view's left edge: only the 1 pt line between the
        // panes separates it from the tools (Sylvain, 2026-11-30).
        let left = column.right() + operandi_layout::GAP;
        // Below the views' header row, so the view's own grip and menus
        // at its top-left corner stay in reach while the strip shows.
        // The whole height of the view it floats over (Sylvain,
        // 2026-11-30), not only the tool list's.
        let bottom = self
            .view_rects
            .values()
            .find(|r| r.contains(pos2(left + 1., column.top() + 1.)))
            .map_or(column.bottom(), |r| r.bottom());
        let top = (column.top() + crate::viewport_buttons::HEADER_CLEARANCE).min(bottom);
        // The tabs, then the grip beside them, so the grip never covers
        // the open tab's blue edge (UIC-100).
        let strip = Rect::from_min_max(
            pos2(left, top),
            pos2(left + toolbox::CATEGORY_HIT_WIDTH + STRIP_EDGE_GRAB, bottom),
        );
        let edge = Rect::from_min_max(
            pos2(column.right() - EDGE_TAP_REACH, column.top()),
            pos2(column.right() + EDGE_TAP_REACH, column.bottom()),
        );
        let tapped = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(e, egui::Event::Touch { phase: egui::TouchPhase::Start, pos, .. }
                    if edge.contains(*pos))
            })
        });
        if tapped {
            self.toolbar.touch_until = now + TOUCH_SHOW_SECONDS;
        }
        // Ctrl+Tab opening a tab brings the strip up too (tool_tab_cycle.rs).
        if ctx.data(|d| d.get_temp::<bool>(crate::tool_tab_cycle::reveal_id())) == Some(true) {
            self.toolbar.last_inside = now;
        }
        let was_shown = self.toolbar.strip_rect.is_some();
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let inside = pointer.is_some_and(|p| {
            column.contains(p) || (was_shown && strip.expand2(vec2(STRIP_GAP, 0.)).contains(p))
        });
        if inside {
            self.toolbar.last_inside = now;
        }
        // A panel being dragged to dock looks for targets under the strip,
        // which lets the pointer through meanwhile.
        let dragging = self.dots.drag.is_some();
        // UI build mode shows every panel's drag pad, the strip's too.
        let shown = self.dots.build_mode
            || self.toolbar.strip_drag
            || match hide_delay() {
                None => true,
                Some(delay) => {
                    let until = (self.toolbar.last_inside + delay).max(self.toolbar.touch_until);
                    if now < until {
                        if !inside {
                            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                                (until - now).max(0.01),
                            ));
                        }
                        true
                    } else {
                        false
                    }
                }
            };
        if !shown {
            self.toolbar.strip_rect = None;
            // The strip keeps working from the keyboard (Ctrl+Tab) while
            // hidden: the tab cycle looks for a strip.
            self.toolbox_rects
                .insert("Category strip (hidden)".into(), strip);
            // TMB-07: a thin grip line marks the bar's edge.
            let grip = Rect::from_center_size(
                pos2(column.right() - 2., column.center().y),
                vec2(2., 40_f32.min(column.height())),
            );
            ui.painter().rect_filled(grip, 1., chrome::border());
            self.toolbar.grip_rect = Some(grip);
            return;
        }
        self.toolbar.grip_rect = None;
        self.toolbar.strip_rect = Some(strip);
        egui::Area::new(Id::new("toolbox-tab-strip"))
            .order(egui::Order::Middle)
            .fixed_pos(strip.min)
            .constrain(false)
            .fade_in(false)
            .interactable(
                !dragging
                    || self
                        .dots
                        .drag
                        .as_ref()
                        .is_some_and(|d| d.dot == crate::panel_dot::Dot::ToolTabs),
            )
            .show(&ctx, |ui| {
                ui.set_clip_rect(strip);
                chrome::apply(ui);
                ui.painter().rect_filled(strip, 0., chrome::header());
                let full = strip;
                if strip.height() < categories.compact {
                    // A short bar scrolls its tabs (as the docked strip does).
                    let mut child = ui.new_child(UiBuilder::new().max_rect(strip));
                    ScrollArea::vertical()
                        .id_salt("toolbox-tab-strip-scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(&mut child, |ui| {
                            let tabs = Rect::from_min_size(
                                ui.cursor().min,
                                vec2(tabs_of(strip).width(), categories.compact),
                            );
                            self.vertical_tool_tabs(ui, tabs, categories);
                        });
                } else {
                    self.vertical_tool_tabs(ui, tabs_of(strip), categories);
                }
                // UIC-100: the active tab opens into the tools; a line runs
                // down the strip's inner edge either side of it.
                let shown = self.shown_category().unwrap_or(self.category);
                let open = self
                    .toolbox_rects
                    .get(&format!(
                        "Category {} surface",
                        self.category_tab_label(shown)
                    ))
                    .copied()
                    .unwrap_or(Rect::from_min_max(strip.min, strip.min));
                let x = strip.left() + 0.5;
                for (from, to) in [(full.top(), open.top()), (open.bottom(), full.bottom())] {
                    if to > from {
                        ui.painter().line_segment(
                            [pos2(x, from), pos2(x, to)],
                            Stroke::new(1.0f32, chrome::border()),
                        );
                    }
                }
                // TMB-13 (Jason, 2026-11-29): the strip's right edge is
                // the bar's handle in every mode.
                self.strip_edge(ui, full, column);
                // UIC-193: the strip's own hover grip, on its layer.
                if !self.is_floating(floating::Panel::Toolbox) {
                    let dot = crate::panel_dot::Dot::ToolTabs;
                    self.panel_dot(
                        ui,
                        dot,
                        strip,
                        Some(crate::panel_dot::header_edge(strip, 16.)),
                    );
                    // UI build mode: the strip's drag pad sits just above
                    // the pad of the view it floats over.
                    let under = self
                        .view_rects
                        .iter()
                        .find(|(_, r)| r.contains(strip.center()))
                        .map(|(&key, _)| key);
                    if self.dots.build_mode
                        && let Some(view) = under
                    {
                        let pad = |dot| {
                            egui::LayerId::new(
                                egui::Order::Foreground,
                                Id::new(("panel-dot", dot)).with("build-pad"),
                            )
                        };
                        ui.ctx()
                            .set_sublayer(pad(crate::panel_dot::Dot::View(view)), pad(dot));
                    }
                }
            });
    }
}
