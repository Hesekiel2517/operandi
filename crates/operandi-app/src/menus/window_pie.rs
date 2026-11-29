//! The Windows pie (`pie.windows`, "Pie: Windows" in the Input Map, on
//! Option+Space / Alt+Space): what the view panel under the pointer shows,
//! and the editors used beside the views, opened and closed from one
//! place. The pie itself is a form (assets/forms/pie.windows.json); every
//! slot is a command line (UIC-220/221), lit while what it opens is open
//! (UIC-223), so a second pick closes it.
//!
//! - 3D View: `operandi.panel.kind {3D View}`, the panel under the pointer
//!   (the pie activates it, as the View pie does) shows a 3D view in place.
//! - UV View: `operandi.panel.uvSplit`, the panel splits and a UV view
//!   takes its right half; the second pick closes that UV view and the
//!   panel gets its whole place back. View-area kinds may split the view
//!   area's frame tree.
//! - Mesh Stack (left), Shader Tree (right), Node View and Schematic
//!   (bottom): `operandi.panel.edge`, docked beside the view area, not in
//!   it (LAY-Q11 keeps side-column kinds out of view-area slots; the dock
//!   is a sibling of the view area's tile). Docking shrinks the views;
//!   undocking gives the room back to them alone, so they are exactly the
//!   size they were (operandi-layout `edge_dock.rs`). A panel taken from a
//!   sidebar tab group goes back to its place in that group. Several
//!   bottom docks share one row of tabs (provisional, WIN-PIE-Q1).
//! - Render and Preview: `operandi.window.toggle`, their own windows still
//!   (embedding them would mean rebuilding the Render window's
//!   window-level panels and the Preview's window lifecycle; WIN-PIE-Q3).
//!   A second pick closes them, Render too.
//!
//! Default key Option+Space (Alt+Space), as Leo asked (2026-11-29). This
//! deviates from UIC-63, which gives Alt+Space to the quick-access popover
//! (not built yet), so that popover needs another key: WIN-PIE-Q2 asks
//! the maintainer. Ctrl+Space stays the View pie (UIC-19).
//!
//! None of this is an undo step: it is layout, not scene.
use super::*;
use crate::command_handlers::Commands;
use crate::floating::Panel;
use crate::panel_dot::Dot;
use crate::panel_registry::{self, PanelKind};
use operandi_core::command_registry::{self as table, Area};
use operandi_core::command_runtime::{CommandState, HostHandler};
use operandi_layout::{Pane, Side, Slot};

/// The pie's id and the Input Map line that opens it.
pub const PIE: &str = "pie.windows";
pub const PIE_LINE: &str = "operandi.pie.open pie.windows";

pub const EDGE: &str = "operandi.panel.edge";
pub const UV_SPLIT: &str = "operandi.panel.uvSplit";
pub const WINDOW: &str = "operandi.window.toggle";

/// How much of the views' width a left or right dock takes, and of their
/// height a bottom dock (provisional, WIN-PIE-Q1).
const SIDE_SHARE: f32 = 0.22;
const BOTTOM_SHARE: f32 = 0.35;

/// What the pie docked and split this session, so closing puts things
/// back where they were.
#[derive(Default)]
pub(crate) struct WindowPie {
    docks: Vec<Dock>,
    splits: Vec<UvSplit>,
}

struct Dock {
    kind: PanelKind,
    side: Side,
    /// The layout before this dock, when docking first put the side
    /// columns into the dock tree; undocking the last dock puts it back.
    before: Option<(operandi_layout::Layout, Option<String>)>,
    /// The sidebar group it came out of: row, index, whether in front.
    from: Option<(Panel, usize, bool)>,
}

#[derive(Clone, Copy)]
struct UvSplit {
    source: u32,
    uv: u32,
}

/// Where a kind docks when the line names no side (Leo, 2026-11-29).
pub(crate) fn home_side(kind: PanelKind) -> Option<Side> {
    match kind {
        PanelKind::MeshStack => Some(Side::Left),
        PanelKind::ShaderTree => Some(Side::Right),
        PanelKind::NodeView | PanelKind::Schematic => Some(Side::Bottom),
        _ => None,
    }
}

fn side_named(name: &str) -> Option<Side> {
    match name.trim().to_ascii_lowercase().as_str() {
        "left" => Some(Side::Left),
        "right" => Some(Side::Right),
        "bottom" => Some(Side::Bottom),
        _ => None,
    }
}

fn side_word(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
        Side::Top => "top",
        Side::Bottom => "bottom",
    }
}

/// A line's words bound to `names`.
fn bound(command: &str, rest: &str, names: &[&str]) -> Result<Vec<Option<String>>> {
    let words = command::tokens(rest).map_err(str::to_owned)?;
    let b = operandi_core::command_args::bind(command, &words, names).map_err(|e| e.to_string())?;
    Ok(b.into_iter().map(|v| v.map(str::to_owned)).collect())
}

fn same_panes(a: &operandi_layout::Layout, b: &operandi_layout::Layout) -> bool {
    let sorted = |l: &operandi_layout::Layout| {
        let mut p = l.panes();
        p.sort();
        p
    };
    sorted(a) == sorted(b)
        && a.dock_tabs.keys().eq(b.dock_tabs.keys())
        && a.windows.len() == b.windows.len()
}

impl Operandi {
    // ------------------------------------------------------ edge docks

    /// `kind` is docked on its own in the main window.
    pub(crate) fn edge_docked(&self, kind: PanelKind) -> bool {
        self.registry_dock_pane(kind).is_some_and(|pane| {
            self.views.window_of(pane).is_none() && self.views.main.tiles.find_pane(&pane).is_some()
        })
    }

    /// Why `kind` can't dock now (`None`: it can).
    fn edge_unavailable(&self, kind: PanelKind) -> Option<String> {
        match kind {
            PanelKind::Schematic if !crate::anim_switch::enabled() => {
                Some("Animation is off (OPERANDI_ANIMATION=0 in the environment)".into())
            }
            PanelKind::NodeView if self.node_view_group().is_none() => {
                Some(crate::node_view_open::NOTHING_TO_SHOW.into())
            }
            _ => None,
        }
    }

    /// `operandi.panel.edge kind: side: on:`.
    fn edge_command(&mut self, rest: &str) -> Result<()> {
        let b = bound(EDGE, rest, &["kind", "side", "on"])?;
        let name = b[0].clone().unwrap_or_default();
        let kind = crate::layouts::kind_named(&name)
            .ok_or_else(|| format!("{EDGE}: no panel kind named {name}"))?;
        let side = match b[1].as_deref() {
            Some(s) => side_named(s)
                .ok_or_else(|| format!("{EDGE}: side is left, right or bottom, not {s}"))?,
            None => home_side(kind).ok_or_else(|| {
                format!("{EDGE}: {name} has no edge of its own; give side:left, right or bottom")
            })?,
        };
        let docked = self.edge_docked(kind);
        let on = crate::workbench::on_arg(b[2].as_deref())?.unwrap_or(!docked);
        match (on, docked) {
            (true, false) => self.dock_at_edge(kind, side),
            (false, true) => self.undock_edge(kind),
            _ => Ok(()),
        }
    }

    /// Dock `kind` on `side` of the view area.
    pub(crate) fn dock_at_edge(&mut self, kind: PanelKind, side: Side) -> Result<()> {
        if let Some(why) = self.edge_unavailable(kind) {
            return Err(why);
        }
        let name = panel_registry::panel_type(kind).name;
        // Out of a floating window first; out of a sidebar group (it goes
        // back there when it leaves the edge).
        if self.registry_dock_pane(kind).is_some() {
            self.close_registry_panel(kind)?;
        }
        let mut from = None;
        for row in [Panel::Items, Panel::Properties] {
            let group = self.sidebar_group(row);
            if let Some(index) = group.tabs.iter().position(|&k| k == kind) {
                if group.tabs.len() < 2 {
                    return Err(format!("{name} is its group's only tab"));
                }
                let front = group.front() == Some(kind);
                self.sidebar_group_mut(row).remove(kind);
                from = Some((row, index, front));
                break;
            }
        }
        let before = (!self.layouts.mixed_dock)
            .then(|| (self.views.clone(), self.layouts.group_piece.clone()));
        let mut next = self.views.clone();
        self.attach_dock_columns(&mut next)?;
        let (pane, source) = next.new_dock_tab(Slot::new(name));
        // A second bottom dock joins the first one's row of tabs.
        let row = (side == Side::Bottom)
            .then(|| {
                self.window_pie
                    .docks
                    .iter()
                    .filter(|d| d.side == Side::Bottom)
                    .find_map(|d| {
                        let p = self.registry_dock_pane(d.kind)?;
                        let tile = next.main.tiles.find_pane(&p)?;
                        Some(match next.main.tiles.parent_of(tile) {
                            Some(parent)
                                if matches!(
                                    next.main.tiles.get(parent),
                                    Some(egui_tiles::Tile::Container(egui_tiles::Container::Tabs(
                                        _
                                    )))
                                ) =>
                            {
                                parent
                            }
                            _ => tile,
                        })
                    })
            })
            .flatten();
        let result = match row {
            Some(row) => next.dock_tile_as_tab(source, row, usize::MAX),
            None => {
                let share = if side == Side::Bottom {
                    BOTTOM_SHARE
                } else {
                    SIDE_SHARE
                };
                next.dock_tile_beside_views(source, side, share)
            }
        };
        if let Err(e) = result {
            if let Some((row, index, front)) = from {
                self.put_back_in_group(kind, row, index, front);
            }
            return Err(e);
        }
        self.install_dock_tree(next);
        self.views.reveal_docked_tab(pane);
        self.layouts.right_collapsed = false;
        if kind == PanelKind::Schematic {
            self.schematic.open = false;
        }
        if kind == PanelKind::NodeView
            && let Some(group) = self.node_view_group()
        {
            self.open_group_nodes(group);
        }
        // Only the first dock can put the columns back as they were.
        let before = before.filter(|_| self.window_pie.docks.is_empty());
        self.window_pie.docks.retain(|d| d.kind != kind);
        self.window_pie.docks.push(Dock {
            kind,
            side,
            before,
            from,
        });
        self.status = format!("{name} docked on the {}", side_word(side));
        Ok(())
    }

    /// Take `kind` off its edge, giving its room back to the views.
    pub(crate) fn undock_edge(&mut self, kind: PanelKind) -> Result<()> {
        let name = panel_registry::panel_type(kind).name;
        let pane = self
            .registry_dock_pane(kind)
            .ok_or_else(|| format!("{name} isn't docked"))?;
        if self.panel_maximized == Some(pane) {
            self.panel_maximized = None;
        }
        let views: Vec<Pane> = self
            .views
            .panes()
            .into_iter()
            .filter(|p| p.view_key().is_some())
            .collect();
        let mut next = self.views.clone();
        next.remove_giving_room_to(pane, &views)?;
        if let Pane::DockTab(key) = pane {
            next.dock_tabs.remove(&key);
            if self.dots.active_side == Some(Dot::Tab(key)) {
                self.dots.active_side = None;
            }
        }
        let dock = self
            .window_pie
            .docks
            .iter()
            .position(|d| d.kind == kind)
            .map(|i| self.window_pie.docks.remove(i));
        match dock.as_ref().and_then(|d| d.before.as_ref()) {
            // Nothing else changed since the first dock: the columns go
            // back to how they were drawn before it.
            Some((before, piece)) if same_panes(&next, before) => {
                let mut restored = before.clone();
                restored.reserve_viewport_keys(next.peek_viewport_key());
                self.views = restored;
                self.layouts.mixed_dock = false;
                self.layouts.group_piece = piece.clone();
            }
            _ => self.install_dock_tree(next),
        }
        if let Some((row, index, front)) = dock.and_then(|d| d.from) {
            self.put_back_in_group(kind, row, index, front);
        }
        self.status = format!("{name} closed");
        Ok(())
    }

    fn put_back_in_group(&mut self, kind: PanelKind, row: Panel, index: usize, front: bool) {
        let group = self.sidebar_group_mut(row);
        if group.contains(kind) {
            return;
        }
        let at = index.min(group.tabs.len());
        group.tabs.insert(at, kind);
        if front {
            group.active = at;
        } else if group.active >= at && group.tabs.len() > 1 {
            group.active += 1;
        }
    }

    /// The Material Group Node View would show (node_view_open.rs).
    fn node_view_group(&self) -> Option<operandi_core::shader_tree::NodeId> {
        crate::node_view_open::group_to_show(self)
    }

    // ------------------------------------------------------ UV split

    /// Forget splits whose UV view is gone or shows something else now.
    fn live_splits(&self) -> impl Iterator<Item = UvSplit> + '_ {
        self.window_pie.splits.iter().copied().filter(|s| {
            matches!(self.views.pane_with_key(s.uv), Some(Pane::Uv(_)))
                && self.views.pane_with_key(s.source).is_some()
        })
    }

    /// The split panel `key` belongs to (as the panel split, or its UV
    /// view).
    fn uv_split_of(&self, key: u32) -> Option<UvSplit> {
        self.live_splits().find(|s| s.source == key || s.uv == key)
    }

    /// `operandi.panel.uvSplit panel: on:`.
    fn uv_split_command(&mut self, rest: &str) -> Result<()> {
        let b = bound(UV_SPLIT, rest, &["panel", "on"])?;
        let key = match b[0].as_deref() {
            Some(t) => t
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("{UV_SPLIT}: {t} isn't a panel number"))?,
            None => self.active_view,
        };
        let split = self.uv_split_of(key);
        let on = crate::workbench::on_arg(b[1].as_deref())?.unwrap_or(split.is_none());
        self.window_pie.splits = self.live_splits().collect();
        match (on, split) {
            (true, None) => self.open_uv_split(key),
            (false, Some(split)) => self.close_uv_split(split),
            _ => Ok(()),
        }
    }

    fn open_uv_split(&mut self, key: u32) -> Result<()> {
        let pane = self
            .views
            .pane_with_key(key)
            .ok_or("No view-area panel here")?;
        if !self.view_splits(key, Side::Right) {
            return Err("The view is too small to split that way".into());
        }
        let uv = self.copy_view(key);
        self.uv_views.entry(uv).or_default();
        let result = self.views.insert_beside(Pane::Uv(uv), pane, Side::Right);
        self.forget_unlisted_views();
        result?;
        self.activate_dot(Dot::View(uv));
        self.window_pie.splits.push(UvSplit { source: key, uv });
        self.status = "UV View opened beside the view".into();
        Ok(())
    }

    fn close_uv_split(&mut self, split: UvSplit) -> Result<()> {
        let source = self.view_pane_of(split.source);
        let uv = self.view_pane_of(split.uv);
        self.views.remove_giving_room_to(uv, &[source])?;
        self.uv_views.remove(&split.uv);
        self.forget_unlisted_views();
        self.activate_dot(Dot::View(split.source));
        self.window_pie.splits.retain(|s| s.uv != split.uv);
        self.status = "UV View closed".into();
        Ok(())
    }

    // ------------------------------------------------------ windows

    /// Whether the Render or Preview window is open; `None` for other names.
    fn window_open(&self, name: &str) -> Option<bool> {
        match name.trim().to_ascii_lowercase().as_str() {
            "render" => Some(self.render.open),
            "preview" => Some(self.preview.open),
            _ => None,
        }
    }

    /// `operandi.window.toggle window: on:`.
    fn window_command(&mut self, rest: &str) -> Result<()> {
        let b = bound(WINDOW, rest, &["window", "on"])?;
        let name = b[0].clone().unwrap_or_default();
        let open = self
            .window_open(&name)
            .ok_or_else(|| format!("{WINDOW}: window is Render or Preview, not {name}"))?;
        let on = crate::workbench::on_arg(b[1].as_deref())?.unwrap_or(!open);
        let render = name.trim().eq_ignore_ascii_case("render");
        match (on, open, render) {
            (true, false, true) => self.execute("Open Render Window"),
            (true, false, false) => {
                if !operandi_cycles::available() {
                    return Err(crate::command_handlers::NO_CYCLES.into());
                }
                self.open_preview();
            }
            (false, true, true) => self.close_render_window(),
            (false, true, false) => self.close_preview(),
            _ => {}
        }
        Ok(())
    }
}

const ON: table::Arg = table::opt("on", table::ArgType::Bool, table::Unit::None, None);
const EDGE_ARGS: &[table::Arg] = &[
    table::arg("kind", table::ArgType::Text, table::Unit::None),
    table::opt("side", table::ArgType::Text, table::Unit::None, None),
    ON,
];
const UV_SPLIT_ARGS: &[table::Arg] = &[
    table::opt("panel", table::ArgType::Int, table::Unit::None, None),
    ON,
];
const WINDOW_ARGS: &[table::Arg] = &[
    table::arg("window", table::ArgType::Text, table::Unit::None),
    ON,
];

/// Every command line the Windows pie's slots run, and their answers.
pub(crate) fn register(r: &mut Commands) {
    fn report(a: &mut Operandi, result: Result<()>) {
        if let Err(e) = result {
            a.status = e;
        }
    }
    for (entry, run) in [
        (
            table::script(
                EDGE,
                Area::View,
                "Docks the panel kind: (Mesh Stack, Shader Tree, Node View, Schematic) on side: (left, right or bottom; its own side without it) of the view area, outside it, or takes it off again: the views get exactly their room back (the Windows pie). Bare: toggles.",
            )
            .args(EDGE_ARGS)
            .example("operandi.panel.edge {Mesh Stack}"),
            (|a, c| {
                let r = a.edge_command(c.rest);
                report(a, r)
            }) as HostHandler<Operandi>,
        ),
        (
            table::script(
                UV_SPLIT,
                Area::View,
                "Splits view-area panel: (the active one without it) and opens a UV View in its right half, or closes that UV View again, the panel getting its whole place back (the Windows pie). Bare: toggles.",
            )
            .args(UV_SPLIT_ARGS)
            .example("operandi.panel.uvSplit"),
            |a, c| {
                let r = a.uv_split_command(c.rest);
                report(a, r)
            },
        ),
        (
            table::script(
                WINDOW,
                Area::View,
                "Opens or closes the window: Render or Preview (the Windows pie). Bare: toggles; closing the Render window cancels a render in progress.",
            )
            .args(WINDOW_ARGS)
            .example("operandi.window.toggle Render"),
            |a, c| {
                let r = a.window_command(c.rest);
                report(a, r)
            },
        ),
    ] {
        r.add_host_command(entry.operandi().ui(), run)
            .unwrap_or_else(|e| panic!("{e}"));
    }
    r.answer(EDGE, |a, c| {
        let kind = bound(EDGE, c.rest, &["kind", "side", "on"])
            .ok()
            .and_then(|b| b[0].clone())
            .and_then(|name| crate::layouts::kind_named(&name));
        let Some(kind) = kind else {
            return CommandState::unless(Some("No such panel kind"));
        };
        if a.edge_docked(kind) {
            return CommandState::lit(true);
        }
        CommandState {
            unavailable: a.edge_unavailable(kind),
            on: false,
            title: None,
        }
    })
    .unwrap_or_else(|e| panic!("{e}"));
    r.answer(UV_SPLIT, |a, c| {
        let key = bound(UV_SPLIT, c.rest, &["panel", "on"])
            .ok()
            .and_then(|b| b[0].clone())
            .and_then(|t| t.trim().parse::<u32>().ok())
            .unwrap_or(a.active_view);
        if a.views.pane_with_key(key).is_none() {
            return CommandState::unless(Some("No view-area panel here"));
        }
        CommandState::lit(a.uv_split_of(key).is_some())
    })
    .unwrap_or_else(|e| panic!("{e}"));
    r.answer(WINDOW, |a, c| {
        let name = bound(WINDOW, c.rest, &["window", "on"])
            .ok()
            .and_then(|b| b[0].clone())
            .unwrap_or_default();
        let preview = name.trim().eq_ignore_ascii_case("preview");
        CommandState {
            unavailable: (preview && !operandi_cycles::available())
                .then(|| crate::command_handlers::NO_CYCLES.to_owned()),
            on: a.window_open(&name).unwrap_or(false),
            title: None,
        }
    })
    .unwrap_or_else(|e| panic!("{e}"));
}
