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
    /// One column of icons, groups split by a space; Tool Properties
    /// beside it, the panel's full height (TMB-03, TMB-04, TMB-29).
    Compact,
}

impl ToolbarMode {
    pub(crate) const ALL: [Self; 2] = [Self::Open, Self::Compact];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Compact => "Compact",
        }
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

/// How long the strip stays after the pointer leaves the tool bar and the
/// strip (TMB-06, TMB-32's default).
pub(crate) const STRIP_HIDE_SECONDS: f64 = 0.35;
/// How long a tap on the bar's edge shows the strip on a touch screen or
/// pen tablet (TMB-07).
pub(crate) const TOUCH_SHOW_SECONDS: f64 = 4.;
/// How far either side of the bar's edge a tap shows the strip (TMB-07).
const EDGE_TAP_REACH: f32 = 10.;
/// The strip's gap from the bar: room for the column's resize line, which
/// keeps working beside the strip.
const STRIP_GAP: f32 = operandi_layout::GAP + 5.;

/// The tool bar's hover strip, frame to frame.
pub(crate) struct ToolbarState {
    /// When the pointer was last over the tool bar or its shown strip.
    last_inside: f64,
    /// A tap on the bar's edge shows the strip until then (TMB-07).
    touch_until: f64,
    /// The strip hide delay (TMB-32); `None` is Never: the tabs always
    /// show (TMB-25). The preference arrives with step 2; tests start
    /// with Never so the tabs are there to click, and the strip's own
    /// tests set the delay.
    pub(crate) hide_delay: Option<f64>,
    /// The strip's rect this frame while it shows (tests, and presses on
    /// it stay off the view under it).
    pub(crate) strip_rect: Option<Rect>,
    /// The grip line's rect this frame while the strip hides (TMB-07).
    pub(crate) grip_rect: Option<Rect>,
    /// The whole left column (icons and Tool Properties) while Compact
    /// lays the docked pair side by side this frame (views.rs).
    pub(crate) column_rect: Option<Rect>,
    /// The form being drawn is the tool bar's, in Compact (toolbox_form.rs).
    pub(crate) drawing_compact: bool,
}

impl Default for ToolbarState {
    fn default() -> Self {
        Self {
            last_inside: f64::NEG_INFINITY,
            touch_until: f64::NEG_INFINITY,
            hide_delay: if cfg!(test) {
                None
            } else {
                Some(STRIP_HIDE_SECONDS)
            },
            strip_rect: None,
            grip_rect: None,
            column_rect: None,
            drawing_compact: false,
        }
    }
}

/// The icon column's width in Compact: one cell plus the panel's inset
/// (TMB-04: never two buttons side by side).
pub(crate) fn compact_width() -> f32 {
    toolbox::cell_height() + 2. * toolbox::DOCK_PANEL_INSET
}

/// What Compact changed in a dock tree this frame, to put back after
/// drawing (`lay_compact_column`).
pub(crate) struct CompactColumn {
    split: egui_tiles::TileId,
    shares: egui_tiles::Shares,
}

/// TMB-29: in Compact, the docked Toolbox / Tool Properties pair (one
/// above the other, the shipped arrangement) lays out side by side for
/// this frame: the icon column, then Tool Properties the panel's full
/// height. The column keeps its width. The saved tree never changes:
/// [`restore_compact_column`] puts the split back after drawing, so Open
/// shows it exactly as it was (TMB-05, TMB-21). `None` when the tree has
/// no such pair.
pub(crate) fn lay_compact_column(
    tree: &mut egui_tiles::Tree<operandi_layout::Pane>,
) -> Option<(CompactColumn, Rect)> {
    use egui_tiles::{Container, LinearDir, Tile};
    use operandi_layout::Pane;
    let toolbox = tree.tiles.find_pane(&Pane::Toolbox)?;
    let props = tree.tiles.find_pane(&Pane::ToolProperties)?;
    let split = tree.tiles.parent_of(toolbox)?;
    if tree.tiles.parent_of(props) != Some(split)
        || !tree.tiles.is_visible(toolbox)
        || !tree.tiles.is_visible(props)
    {
        return None;
    }
    let rect = tree.tiles.rect(split)?;
    let visible: Vec<_> = match tree.tiles.get(split)? {
        Tile::Container(Container::Linear(l)) if l.dir == LinearDir::Vertical => l
            .children
            .iter()
            .copied()
            .filter(|&c| tree.tiles.is_visible(c))
            .collect(),
        _ => return None,
    };
    // Only the pair, icons first; anything else docked there keeps Open's
    // arrangement (provisional).
    if visible != [toolbox, props] {
        return None;
    }
    let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(split) else {
        return None;
    };
    let shares = linear.shares.clone();
    let icons = compact_width();
    let rest = (rect.width() - icons - operandi_layout::GAP).max(1.);
    linear.dir = LinearDir::Horizontal;
    linear.shares.set_share(toolbox, icons);
    linear.shares.set_share(props, rest);
    Some((CompactColumn { split, shares }, rect))
}

/// Put back what [`lay_compact_column`] changed.
pub(crate) fn restore_compact_column(
    tree: &mut egui_tiles::Tree<operandi_layout::Pane>,
    column: CompactColumn,
) {
    use egui_tiles::{Container, LinearDir, Tile};
    if let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(column.split) {
        linear.dir = LinearDir::Vertical;
        linear.shares = column.shares;
    }
}

impl Operandi {
    pub(crate) fn toolbar_mode(&self) -> ToolbarMode {
        self.layouts.toolbar_mode
    }

    /// TMB-05: only how the tool bar looks changes; the active tool and
    /// the shown tab stay.
    pub(crate) fn set_toolbar_mode(&mut self, mode: ToolbarMode) {
        self.layouts.toolbar_mode = mode;
        self.status = format!("Tool bar: {}", mode.label());
    }

    /// `operandi.toolbox.mode <mode>` (TMB-13d, TMB-27): Open or Compact;
    /// bare steps to the next mode.
    pub(crate) fn toolbar_mode_line(&mut self, rest: &str) {
        let args = command::tokens(rest).unwrap_or_default();
        let wanted = operandi_core::command_args::bind("operandi.toolbox.mode", &args, &["mode"])
            .ok()
            .and_then(|b| b[0].map(str::to_owned));
        let mode = match wanted.as_deref() {
            None => match self.toolbar_mode() {
                ToolbarMode::Open => ToolbarMode::Compact,
                ToolbarMode::Compact => ToolbarMode::Open,
            },
            Some(word) => match ToolbarMode::named(word) {
                Some(mode) => mode,
                None => {
                    self.status =
                        format!("operandi.toolbox.mode: mode: is open or compact, not {word}");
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
        let left = column.right() + STRIP_GAP;
        // Below the views' header row, so the view's own grip and menus
        // at its top-left corner stay in reach while the strip shows.
        let top = (column.top() + crate::viewport_buttons::HEADER_CLEARANCE).min(column.bottom());
        let strip = Rect::from_min_max(
            pos2(left, top),
            pos2(left + toolbox::CATEGORY_HIT_WIDTH, column.bottom()),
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
            || match self.toolbar.hide_delay {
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
                if strip.height() < categories.compact {
                    // A short bar scrolls its tabs (as the docked strip does).
                    let mut child = ui.new_child(UiBuilder::new().max_rect(strip));
                    ScrollArea::vertical()
                        .id_salt("toolbox-tab-strip-scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(&mut child, |ui| {
                            let tabs = Rect::from_min_size(
                                ui.cursor().min,
                                vec2(strip.width(), categories.compact),
                            );
                            self.vertical_tool_tabs(ui, tabs, categories);
                        });
                } else {
                    self.vertical_tool_tabs(ui, strip, categories);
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
                for (from, to) in [(strip.top(), open.top()), (open.bottom(), strip.bottom())] {
                    if to > from {
                        ui.painter().line_segment(
                            [pos2(x, from), pos2(x, to)],
                            Stroke::new(1.0f32, chrome::border()),
                        );
                    }
                }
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
