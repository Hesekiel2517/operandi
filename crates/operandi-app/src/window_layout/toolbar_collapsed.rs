//! The Collapsed tool bar (TMB-09, TMB-11, TMB-30; toolbar_mode.rs has
//! the modes): only the tab strip, always shown in its own column, the
//! view starting after it. Hovering or clicking a tab opens a pop-out
//! beside the strip with that tab's tools, icons and names as in Open
//! (revised 2026-11-28). Moving away
//! closes it while no tool has been picked; picking a tool adds its Tool
//! Properties beside the icons and keeps the pop-out open until the tool
//! is dropped, and while it is kept, hovering other tabs doesn't switch
//! it.
use super::*;
use crate::toolbar_mode::STRIP_HIDE_SECONDS;
use theme::chrome;

/// Tool Properties' width in the pop-out, and the tool list's, when the
/// bar has never been open in this layout.
const PROPERTIES_WIDTH: f32 = 260.;
const OPEN_WIDTH: f32 = 240.;
/// How far outside the strip and the pop-out the pointer may stray before
/// it counts as leaving.
const SLACK: f32 = 8.;

impl Operandi {
    pub(super) fn collapsed_toolbar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let area = ui.max_rect();
        // The tabs start under the views' header row, as Open's and
        // Compact's strip does (Jason, 2026-11-29; TMB-08).
        let top = (area.top() + crate::viewport_buttons::HEADER_CLEARANCE
            - toolbox::DOCK_PANEL_INSET)
            .min(area.bottom());
        let strip = Rect::from_min_max(
            pos2(area.left(), top),
            pos2(area.left() + toolbox::CATEGORY_HIT_WIDTH, area.bottom()),
        );
        self.panel_dot(
            ui,
            crate::panel_dot::Dot::Side(floating::Panel::Toolbox),
            area.expand(toolbox::DOCK_PANEL_INSET),
            Some(crate::panel_dot::header_edge(
                area.expand(toolbox::DOCK_PANEL_INSET),
                16.,
            )),
        );
        let categories = self.tool_categories(ui);
        if categories.is_empty() {
            self.toolbar.flyout = None;
            self.toolbar.flyout_rect = None;
            return;
        }
        let shown = self.category;
        self.vertical_tool_tabs(ui, strip, &categories);
        // TMB-13a: the side tab sticks out of the strip's edge.
        let edge = area.right() + toolbox::DOCK_PANEL_INSET;
        self.side_tab(&ctx, edge, area.center().y, false);
        // A click on a tab shows it (TMB-10); a click or a hover opens its
        // pop-out unless one is kept for a tool (TMB-11, TMB-30).
        let clicked = self.category != shown;
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let hovered = pointer.and_then(|p| {
            categories.entries().find(|&c| {
                self.toolbox_rects
                    .get(&format!("Category {}", self.category_tab_label(c)))
                    .is_some_and(|r| r.contains(p))
            })
        });
        let tool = self.tool_is_active();
        let props_away = self.tool_properties_elsewhere();
        // Picking a tool closes the pop-out (Jason, 2026-11-29, replacing
        // TMB-30's Tool Properties beside the list): its properties come
        // up in Compact's popover instead, or in the Tool Properties panel
        // when one is elsewhere (TMB-44).
        if !tool {
            self.toolbar.flyout_tool = false;
        } else {
            if self.toolbar.flyout.is_some() && !self.toolbar.flyout_tool {
                self.toolbar.flyout = None;
            }
            self.toolbar.flyout_tool = true;
        }
        self.toolbar.flyout_locked = false;
        if !self.toolbar.flyout_locked
            && let Some(tab) = hovered.or(clicked.then_some(self.category))
        {
            self.toolbar.flyout = Some(tab);
            self.category = tab;
        }
        let inside = pointer.is_some_and(|p| {
            strip.expand(SLACK).contains(p)
                || self
                    .toolbar
                    .flyout_rect
                    .is_some_and(|r| r.expand(SLACK).contains(p))
        });
        if inside {
            self.toolbar.flyout_inside_at = now;
        }
        // A pop-up opened from a button (a flyout's list) hangs outside it.
        let menu_open = egui::Popup::is_any_open(&ctx);
        if !self.toolbar.flyout_locked
            && !menu_open
            && now - self.toolbar.flyout_inside_at > STRIP_HIDE_SECONDS
        {
            self.toolbar.flyout = None;
        } else if !inside && self.toolbar.flyout.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(STRIP_HIDE_SECONDS));
        }
        // The Tool Properties popover, beside the strip the first time.
        if props_away {
            self.toolbar.popout_rect = None;
        } else {
            let column = Rect::from_min_max(
                area.min - Vec2::splat(toolbox::DOCK_PANEL_INSET),
                area.max + Vec2::splat(toolbox::DOCK_PANEL_INSET),
            );
            let width = self.toolbar.popout_width.unwrap_or(PROPERTIES_WIDTH);
            self.tool_properties_popout(ui, column, width);
        }
        let Some(tab) = self.toolbar.flyout else {
            self.toolbar.flyout_rect = None;
            return;
        };
        self.collapsed_flyout(&ctx, area, strip, tab);
    }

    /// The pop-out beside the strip: the tab's tools with their names, and
    /// Tool Properties beside them while a tool picked here is active.
    fn collapsed_flyout(&mut self, ctx: &Context, area: Rect, strip: Rect, tab: toolbox::Category) {
        // TMB-11 (revised 2026-11-28): the tools with their names, as wide
        // as the bar in Open.
        let icons = self.toolbar.popout_width.unwrap_or(OPEN_WIDTH);
        let properties = self
            .toolbar
            .flyout_locked
            .then(|| self.toolbar.popout_width.unwrap_or(PROPERTIES_WIDTH));
        let width = icons + properties.unwrap_or(0.);
        let at = pos2(
            strip.right() + toolbox::DOCK_PANEL_INSET + operandi_layout::GAP,
            area.top() - toolbox::DOCK_PANEL_INSET,
        );
        let rect = Rect::from_min_size(
            at,
            vec2(width, area.height() + 2. * toolbox::DOCK_PANEL_INSET),
        );
        self.toolbar.flyout_rect = Some(rect);
        egui::Area::new(Id::new("collapsed-tool-flyout"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect);
                chrome::apply(ui);
                // The whole rect is the pop-out's: the view never takes a
                // press on an empty part of it.
                ui.allocate_rect(rect, Sense::hover());
                ui.painter().rect_filled(rect, 0., chrome::background());
                ui.painter().rect_stroke(
                    rect,
                    0.,
                    Stroke::new(1.0f32, chrome::border()),
                    StrokeKind::Inside,
                );
                let list = Rect::from_min_size(rect.min, vec2(icons, rect.height()))
                    .shrink(toolbox::DOCK_PANEL_INSET);
                self.toolbox_rects
                    .insert("Collapsed flyout tools".into(), list);
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .id_salt("collapsed-flyout-list")
                        .max_rect(list),
                );
                child.set_clip_rect(list);
                let form = toolbox::form_for(tab);
                let jump = crate::toolbar_mode::take_scroll_jump(&child);
                let mut scroll = ScrollArea::vertical()
                    .id_salt("collapsed-flyout-body")
                    .auto_shrink([false, false])
                    .max_height(list.height())
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                if let Some(offset) = jump {
                    scroll = scroll.vertical_scroll_offset(offset);
                }
                let scrolled = scroll.show(&mut child, |ui| {
                    self.toolbar.drawing_list = true;
                    self.draw_form(ui, form);
                    self.toolbar.drawing_list = false;
                });
                self.tool_scroll_cues(&child, &scrolled);
                if properties.is_some() {
                    let props = Rect::from_min_max(pos2(rect.left() + icons, rect.top()), rect.max)
                        .shrink(toolbox::DOCK_PANEL_INSET);
                    ui.painter().vline(
                        props.left() - toolbox::DOCK_PANEL_INSET,
                        rect.y_range(),
                        Stroke::new(1.0f32, chrome::border()),
                    );
                    self.tool_properties_panel(ui, props, false);
                }
            });
    }
}
