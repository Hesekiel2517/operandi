//! The Collapsed tool bar (TMB-09, TMB-10, TMB-11, TMB-30).
use super::tests::draw;
use super::*;
use crate::toolbar_mode::{ToolbarMode, collapsed_width};
use crate::toolbox::Category;
use operandi_layout::Pane;

const SIZE: Vec2 = vec2(1440., 900.);

fn collapsed() -> (Operandi, Context) {
    let root = crate::layouts_tests::data_root();
    let ctx = Context::default();
    let mut a = crate::layouts_tests::launch(&root, &ctx);
    with_box(&mut a);
    a.execute("operandi.toolbox.mode collapsed");
    idle(&mut a, &ctx);
    (a, ctx)
}

/// A box to work on (as tests::box_app makes).
fn with_box(a: &mut Operandi) {
    a.activate(Tool::Box);
    a.run(Command::Preview(Parameters {
        size: DVec3::splat(2.),
        ..Default::default()
    }));
    a.run(Command::Apply);
    a.run(Command::Drop);
}

fn idle(a: &mut Operandi, ctx: &Context) {
    for _ in 0..3 {
        draw(a, ctx, SIZE, vec![]);
    }
}

fn leaf(a: &Operandi, pane: Pane) -> Rect {
    let tiles = &a.views.main.tiles;
    let id = tiles.find_pane(&pane).unwrap();
    // Collapsed hides the bar's pane: the strip floating over the view
    // stands in for it (Jason, 2026-11-29).
    if pane == Pane::Toolbox
        && a.toolbar_mode() == ToolbarMode::Collapsed
        && let Some(strip) = a.toolbar.collapsed_strip
    {
        let view = tiles
            .rect(tiles.find_pane(&Pane::Viewport(a.active_view)).unwrap())
            .unwrap();
        return Rect::from_min_max(
            pos2(view.left(), view.top()),
            pos2(view.left() + collapsed_width(), view.bottom()),
        )
        .union(strip);
    }
    tiles.rect(id).unwrap()
}

fn hover(a: &mut Operandi, ctx: &Context, at: Pos2) {
    draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
}

fn click(a: &mut Operandi, ctx: &Context, at: Pos2) {
    hover(a, ctx, at);
    for pressed in [true, false] {
        draw(
            a,
            ctx,
            SIZE,
            vec![crate::tests::pointer(at, pressed, Modifiers::NONE)],
        );
    }
}

#[test]
fn collapsed_is_only_the_strip_and_the_view_starts_after_it() {
    let (a, _ctx) = collapsed();
    assert_eq!(a.toolbar_mode(), ToolbarMode::Collapsed);
    let tools = leaf(&a, Pane::Toolbox);
    assert!((tools.width() - collapsed_width()).abs() < 1.5, "{tools:?}");
    let view = leaf(&a, Pane::Viewport(a.active_view));
    // Jason, 2026-11-29: the view takes the whole width; the strip floats
    // over its left edge.
    assert!(view.left() <= tools.left() + 1., "{view:?} vs {tools:?}");
    // The strip shows without hovering (TMB-09).
    let create = a.toolbox_rects["Category Create"];
    assert!(tools.contains_rect(create), "{create:?} in {tools:?}");
    assert!(view.contains_rect(create), "over the view");
    // Under the view's header row, as in Open and Compact.
    let header = view.top() + crate::viewport_buttons::HEADER_CLEARANCE;
    assert!(
        (create.top() - header).abs() < 1.5,
        "{create:?} vs {header}"
    );
    assert!(
        a.toolbar.flyout_rect.is_none(),
        "no pop-out until a tab is hovered"
    );
    assert!(!a.toolbox_rects.contains_key("Move"));
}

#[test]
fn hovering_a_tab_opens_its_tools_beside_the_strip_and_leaving_closes_it() {
    // TMB-11.
    let (mut a, ctx) = collapsed();
    let polygon = a.toolbox_rects["Category Polygon"].center();
    hover(&mut a, &ctx, polygon);
    idle(&mut a, &ctx);
    assert_eq!(a.toolbar.flyout, Some(Category::Polygon));
    assert_eq!(a.category, Category::Polygon, "TMB-10: that tab shows");
    let flyout = a.toolbar.flyout_rect.expect("the pop-out");
    let tools = leaf(&a, Pane::Toolbox);
    assert!(flyout.left() >= tools.right() - 1.);
    let list = a.toolbox_rects["Collapsed flyout tools"].expand(1.);
    assert!(a.form_rects.values().any(|r| list.contains_rect(*r)));
    // TMB-11 (revised): icons and names, as in Open.
    assert!(list.width() > 150., "{list:?}");
    assert!(
        a.form_rects
            .values()
            .any(|r| list.contains_rect(*r) && r.width() > 100.)
    );
    // Another tab switches it.
    let edge = a.toolbox_rects["Category Edge"].center();
    hover(&mut a, &ctx, edge);
    assert_eq!(a.toolbar.flyout, Some(Category::Edge));
    // Moving away closes it.
    let far = leaf(&a, Pane::Viewport(a.active_view)).right_center() - vec2(60., 0.);
    for _ in 0..40 {
        hover(&mut a, &ctx, far);
    }
    assert!(a.toolbar.flyout.is_none());
    assert!(a.toolbar.flyout_rect.is_none());
}

#[test]
fn picking_a_tool_closes_the_pop_out_and_opens_the_properties_popover() {
    // Jason, 2026-11-29 (replacing TMB-30's Tool Properties beside the
    // list): Collapsed brings up the same Tool Properties popover as
    // Compact, until the tool is dropped.
    let (mut a, ctx) = collapsed();
    let deform = a.toolbox_rects["Category Deform"].center();
    hover(&mut a, &ctx, deform);
    idle(&mut a, &ctx);
    let list = a.toolbox_rects["Collapsed flyout tools"].expand(1.);
    let (line, button) = a
        .form_rects
        .iter()
        .filter(|(_, r)| list.contains_rect(**r))
        .map(|(k, r)| (k.clone(), *r))
        .min_by(|x, y| x.1.top().total_cmp(&y.1.top()))
        .expect("a tool button");
    let scene = a.editor.scene.clone();
    click(&mut a, &ctx, button.center());
    idle(&mut a, &ctx);
    assert!(a.tool_is_active(), "{line} started a tool: {}", a.status);
    assert_eq!(a.editor.scene, scene, "the click reached no view");
    assert!(a.toolbar.flyout.is_none(), "the pop-out closed");
    let popover = a.toolbar.popout_rect.expect("Tool Properties pops over");
    let far = leaf(&a, Pane::Viewport(a.active_view)).right_center() - vec2(60., 0.);
    for _ in 0..40 {
        hover(&mut a, &ctx, far);
    }
    assert_eq!(a.toolbar.popout_rect, Some(popover), "stays until dropped");
    hover(&mut a, &ctx, far);
    draw(&mut a, &ctx, SIZE, vec![crate::tests::key(Key::Q)]);
    idle(&mut a, &ctx);
    assert!(!a.tool_is_active(), "{line} dropped: {}", a.status);
    assert!(a.toolbar.popout_rect.is_none());
}

#[test]
fn the_mode_steps_and_collapsed_is_saved_with_the_layout() {
    // TMB-13d, TMB-21.
    assert_eq!(ToolbarMode::Open.step(true), ToolbarMode::Compact);
    assert_eq!(ToolbarMode::Compact.step(true), ToolbarMode::Collapsed);
    assert_eq!(ToolbarMode::Collapsed.step(true), ToolbarMode::Collapsed);
    assert_eq!(ToolbarMode::Collapsed.step(false), ToolbarMode::Compact);
    assert_eq!(ToolbarMode::Open.step(false), ToolbarMode::Open);
    let (mut a, ctx) = collapsed();
    let saved = a.capture_layout().unwrap();
    assert_eq!(saved.toolbar_mode.as_deref(), Some("collapsed"));
    a.execute("operandi.toolbox.mode");
    idle(&mut a, &ctx);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Open, "bare wraps to Open");
    a.apply_layout_doc(&saved).unwrap();
    assert_eq!(a.toolbar_mode(), ToolbarMode::Collapsed);
}

#[test]
fn the_strip_arrows_step_the_modes() {
    // TMB-13a: left steps toward Collapsed, right back toward Open.
    let (mut a, ctx) = collapsed();
    a.execute("operandi.toolbox.mode open");
    idle(&mut a, &ctx);
    let tools = leaf(&a, Pane::Toolbox);
    hover(&mut a, &ctx, tools.center());
    let narrower = a.toolbox_rects["Narrower tool bar"].center();
    click(&mut a, &ctx, narrower);
    idle(&mut a, &ctx);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Compact, "{}", a.status);
    let narrower = a.toolbox_rects["Narrower tool bar"].center();
    click(&mut a, &ctx, narrower);
    idle(&mut a, &ctx);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Collapsed);
    // At the end the left arrow does nothing; the right one goes back.
    let narrower = a.toolbox_rects["Narrower tool bar"].center();
    click(&mut a, &ctx, narrower);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Collapsed);
    let wider = a.toolbox_rects["Wider tool bar"].center();
    click(&mut a, &ctx, wider);
    idle(&mut a, &ctx);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Compact);
}

#[test]
fn the_pin_dot_keeps_the_tabs_showing() {
    // Jason, 2026-11-28: a dot at the top of the strip pins it.
    let (mut a, ctx) = collapsed();
    a.execute("operandi.toolbox.mode open");
    a.ui_preferences.tool_tabs_pinned = false;
    a.ui_preferences.apply();
    idle(&mut a, &ctx);
    assert!(!a.line_state("operandi.toolbox.pinTabs").unwrap().on);
    let tools = leaf(&a, Pane::Toolbox);
    hover(&mut a, &ctx, tools.center());
    let pin = a.toolbox_rects["Pin tool tabs"].center();
    click(&mut a, &ctx, pin);
    assert!(a.tabs_pinned(), "{}", a.status);
    assert!(a.line_state("operandi.toolbox.pinTabs").unwrap().on);
    let far = leaf(&a, Pane::Viewport(a.active_view)).right_center() - vec2(60., 0.);
    for _ in 0..40 {
        hover(&mut a, &ctx, far);
    }
    assert!(a.toolbar.strip_rect.is_some(), "pinned: still showing");
    a.execute("operandi.toolbox.pinTabs");
    assert!(!a.tabs_pinned());
    for _ in 0..40 {
        hover(&mut a, &ctx, far);
    }
    assert!(a.toolbar.strip_rect.is_none(), "unpinned: hidden again");
    // Collapsed always shows its strip: no pin dot there.
    a.execute("operandi.toolbox.mode collapsed");
    a.toolbox_rects.clear();
    idle(&mut a, &ctx);
    assert!(!a.toolbox_rects.contains_key("Pin tool tabs"));
}

#[test]
fn timing_preferences_drive_the_strip_tooltips_and_holds() {
    // TMB-15, TMB-32, TMB-25.
    use crate::ui_preferences::{NEVER, UiPreferences};
    let mut p = UiPreferences::default();
    p.tool_tabs_pinned = false;
    p.tool_tab_hide_ms = 1000;
    p.compact_tooltip_ms = 100;
    p.stack_hold_ms = 600;
    p.apply();
    assert_eq!(crate::toolbar_mode::hide_delay(), Some(1.));
    assert_eq!(crate::toolbar_mode::tooltip_delay(), 0.1);
    assert_eq!(crate::toolbar_mode::hold_seconds(), 0.6);
    let mut never = p;
    never.tool_tab_hide_ms = NEVER;
    never.apply();
    assert_eq!(crate::toolbar_mode::hide_delay(), None, "Never keeps them");
    let mut pinned = p;
    pinned.tool_tabs_pinned = true;
    pinned.apply();
    assert_eq!(crate::toolbar_mode::hide_delay(), None, "pinned keeps them");
    // Shipped defaults (outside tests the tabs start unpinned).
    let d = UiPreferences::default();
    assert_eq!(
        (d.tool_tab_hide_ms, d.compact_tooltip_ms, d.stack_hold_ms),
        (350, 250, 350)
    );
    let mut odd = d;
    odd.tool_tab_hide_ms = 300;
    assert!(!crate::prefs_file::PrefsFile::valid(&odd));
    // Older files without the fields read the defaults.
    let old: UiPreferences = serde_json::from_str(r#"{"version":1}"#).unwrap();
    assert_eq!(old.tool_tab_hide_ms, 350);
}

#[test]
fn the_popover_comes_back_where_it_was_after_a_restart() {
    let root = crate::layouts_tests::data_root();
    let ctx = Context::default();
    let mut a = crate::layouts_tests::launch(&root, &ctx);
    with_box(&mut a);
    a.execute("operandi.toolbox.mode compact");
    a.activate(Tool::Move);
    idle(&mut a, &ctx);
    let first = a.toolbar.popout_rect.expect("shown");
    a.toolbar.popout_at = Some(first.min + vec2(200., 50.));
    a.toolbar.popout_size = Some(first.size() + vec2(40., 0.));
    idle(&mut a, &ctx);
    let left = a.toolbar.popout_rect.unwrap();
    let saved = a.ui_preferences.tool_properties_popover.expect("saved");
    assert_eq!(saved[0], left.min.x.round() as i32);
    let ctx2 = Context::default();
    let mut b = crate::layouts_tests::launch(&root, &ctx2);
    b.ui_preferences = a.ui_preferences;
    with_box(&mut b);
    b.execute("operandi.toolbox.mode compact");
    b.activate(Tool::Move);
    idle(&mut b, &ctx2);
    let back = b.toolbar.popout_rect.expect("shown");
    assert!((back.min - left.min).length() < 1.5, "{back:?} vs {left:?}");
    assert!((back.size() - left.size()).length() < 1.5);
}

/// The tool bar's edge: the left column's divider with the views, or in
/// Collapsed the floating strip's outer edge.
fn edge(a: &Operandi) -> Pos2 {
    if let Some(edge) = a.toolbox_rects.get("Collapsed strip edge")
        && a.toolbar_mode() == ToolbarMode::Collapsed
    {
        return pos2(edge.center().x, edge.top() + 60.);
    }
    let tools = leaf(a, Pane::Toolbox);
    let view = leaf(a, Pane::Viewport(a.active_view));
    // Above the side tab, which sits at mid-height.
    pos2((tools.right() + view.left()) / 2., view.top() + 120.)
}

fn drag_edge(a: &mut Operandi, ctx: &Context, to_x: f32) {
    let from = edge(a);
    let to = pos2(to_x, from.y);
    hover(a, ctx, from);
    draw(
        a,
        ctx,
        SIZE,
        vec![crate::tests::pointer(from, true, Modifiers::NONE)],
    );
    for step in 1..=10 {
        hover(a, ctx, from.lerp(to, step as f32 / 10.));
    }
    draw(
        a,
        ctx,
        SIZE,
        vec![crate::tests::pointer(to, false, Modifiers::NONE)],
    );
    idle(a, ctx);
}

#[test]
fn dragging_the_edge_inward_snaps_to_compact_then_collapsed_and_back() {
    // TMB-13b.
    let (mut a, ctx) = collapsed();
    a.execute("operandi.toolbox.mode open");
    idle(&mut a, &ctx);
    let left = leaf(&a, Pane::Toolbox).left();
    let open = a.capture_layout().unwrap();
    let items = leaf(&a, Pane::Items).width();
    drag_edge(&mut a, &ctx, left + 120.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Compact, "{}", a.status);
    assert!(
        (leaf(&a, Pane::Items).width() - items).abs() < 1.5,
        "the right panels stay"
    );
    let bar = leaf(&a, Pane::Toolbox).width();
    assert!(
        (bar - crate::toolbar_mode::compact_width()).abs() < 1.5,
        "the icon column after the drag: {bar}"
    );
    for _ in 0..30 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    let bar = leaf(&a, Pane::Toolbox).width();
    assert!(
        (bar - crate::toolbar_mode::compact_width()).abs() < 1.5,
        "and it stays: {bar}"
    );
    let right = leaf(&a, Pane::Items);
    drag_edge(&mut a, &ctx, left + 5.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Collapsed);
    // Jason's report, 2026-11-29: the right panels kept their size.
    assert!((leaf(&a, Pane::Items).width() - right.width()).abs() < 1.5);
    drag_edge(&mut a, &ctx, left + 90.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Compact);
    drag_edge(&mut a, &ctx, left + 260.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Open);
    // Back in Open the drag carries on resizing the bar.
    let _ = open;
    assert!(leaf(&a, Pane::Toolbox).width() >= 199.);
}

#[test]
fn double_clicking_the_edge_toggles_collapsed_and_the_mode_before() {
    // TMB-13c.
    let (mut a, ctx) = collapsed();
    a.execute("operandi.toolbox.mode compact");
    idle(&mut a, &ctx);
    let at = edge(&a);
    let double = |a: &mut Operandi| {
        hover(a, &ctx, at);
        for _ in 0..2 {
            for pressed in [true, false] {
                draw(
                    a,
                    &ctx,
                    SIZE,
                    vec![crate::tests::pointer(at, pressed, Modifiers::NONE)],
                );
            }
        }
        idle(a, &ctx);
    };
    double(&mut a);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Collapsed, "{}", a.status);
    assert!(!a.layouts.left_collapsed, "the bar didn't fold to a line");
    // Past the double-click time before the next one.
    for _ in 0..40 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    let at2 = edge(&a);
    let mut a2 = a;
    hover(&mut a2, &ctx, at2);
    for _ in 0..2 {
        for pressed in [true, false] {
            draw(
                &mut a2,
                &ctx,
                SIZE,
                vec![crate::tests::pointer(at2, pressed, Modifiers::NONE)],
            );
        }
    }
    idle(&mut a2, &ctx);
    assert_eq!(
        a2.toolbar_mode(),
        ToolbarMode::Compact,
        "back to the mode before"
    );
}

#[test]
fn a_tool_properties_panel_elsewhere_is_the_only_one() {
    // TMB-43..45.
    let (mut a, ctx) = collapsed();
    a.execute("operandi.toolbox.mode open");
    idle(&mut a, &ctx);
    let props = leaf(&a, Pane::ToolProperties);
    a.execute("operandi.panel.show kind:{Tool Properties}");
    idle(&mut a, &ctx);
    assert!(a.tool_properties_elsewhere(), "{}", a.status);
    assert!(
        a.upper_frame
            .tabs
            .contains(&crate::panel_registry::PanelKind::ToolProperties),
        "a tab beside Items"
    );
    // Open: no Tool Properties under the tools; the bar runs down to where
    // they were.
    let tools = leaf(&a, Pane::Toolbox);
    assert!((tools.bottom() - props.bottom()).abs() < 1.5, "{tools:?}");
    // TMB-45: picking a tool doesn't switch tabs to it.
    let front = a.upper_frame.front();
    a.activate(Tool::Move);
    idle(&mut a, &ctx);
    assert_eq!(a.upper_frame.front(), front);
    // Compact: no popover, and the bar narrows to its icons (Jason's
    // report, 2026-11-29: it kept Tool Properties' room).
    a.execute("operandi.toolbox.mode compact");
    idle(&mut a, &ctx);
    assert!(a.toolbar.popout_rect.is_none());
    let narrow = leaf(&a, Pane::Toolbox).width();
    assert!(
        (narrow - crate::toolbar_mode::compact_width()).abs() < 1.5,
        "{narrow}"
    );
    let view = leaf(&a, Pane::Viewport(a.active_view)).center();
    hover(&mut a, &ctx, view);
    draw(&mut a, &ctx, SIZE, vec![crate::tests::key(Key::Q)]);
    // Collapsed: the pop-out lists tools only and closes once one is
    // picked.
    a.execute("operandi.toolbox.mode collapsed");
    idle(&mut a, &ctx);
    let strip = leaf(&a, Pane::Toolbox).width();
    assert!((strip - collapsed_width()).abs() < 1.5, "{strip}");
    let deform = a.toolbox_rects["Category Deform"].center();
    hover(&mut a, &ctx, deform);
    idle(&mut a, &ctx);
    let list = a.toolbox_rects["Collapsed flyout tools"].expand(1.);
    let button = a
        .form_rects
        .values()
        .filter(|r| list.contains_rect(**r))
        .min_by(|x, y| x.top().total_cmp(&y.top()))
        .copied()
        .expect("a tool");
    click(&mut a, &ctx, button.center());
    idle(&mut a, &ctx);
    assert!(a.tool_is_active());
    assert!(a.toolbar.flyout.is_none(), "closed once a tool was picked");
    assert!(a.toolbar.popout_rect.is_none(), "the panel is the only one");
}

#[test]
fn the_pop_out_lists_one_tool_per_row_with_its_name_under_the_headers() {
    // TMB-11 (revised 2026-11-29): even the Create tab's primitives, which
    // Open puts four to a row, get a row each with icon and name.
    let (mut a, ctx) = collapsed();
    let create = a.toolbox_rects["Category Create"].center();
    hover(&mut a, &ctx, create);
    idle(&mut a, &ctx);
    let list = a.toolbox_rects["Collapsed flyout tools"].expand(1.);
    let rows: Vec<Rect> = a
        .form_rects
        .values()
        .copied()
        .filter(|r| list.contains_rect(*r))
        .collect();
    assert!(
        rows.len() > 5,
        "{} rows; list {list:?}; some {:?}",
        rows.len(),
        a.form_rects.iter().take(4).collect::<Vec<_>>()
    );
    for r in &rows {
        assert!(r.width() > list.width() - 20., "a full-width row: {r:?}");
    }
    let header = a.toolbox_rects["Primitives"];
    assert!(list.contains_rect(header), "the group header shows");
    let cube = a.toolbox_rects["Cube"];
    assert!(cube.top() > header.bottom());
}

#[test]
fn the_right_panels_resize_in_every_mode() {
    // Jason's report, 2026-11-29: in Compact the right column's edge
    // didn't move.
    for mode in ["open", "compact", "collapsed"] {
        let (mut a, ctx) = collapsed();
        a.execute(&format!("operandi.toolbox.mode {mode}"));
        idle(&mut a, &ctx);
        let items = leaf(&a, Pane::Items);
        let view = leaf(&a, Pane::Viewport(a.active_view));
        let edge = pos2((view.right() + items.left()) / 2., items.center().y + 100.);
        let to = edge - vec2(120., 0.);
        hover(&mut a, &ctx, edge);
        draw(
            &mut a,
            &ctx,
            SIZE,
            vec![crate::tests::pointer(edge, true, Modifiers::NONE)],
        );
        for step in 1..=6 {
            hover(&mut a, &ctx, edge.lerp(to, step as f32 / 6.));
        }
        draw(
            &mut a,
            &ctx,
            SIZE,
            vec![crate::tests::pointer(to, false, Modifiers::NONE)],
        );
        idle(&mut a, &ctx);
        let wider = leaf(&a, Pane::Items).width();
        assert!(
            wider > items.width() + 60.,
            "{mode}: {} -> {wider}",
            items.width()
        );
    }
}

#[test]
fn only_an_open_tool_properties_tab_counts_as_elsewhere() {
    // TMB-44: the tool bar's own Tool Properties isn't a panel elsewhere,
    // and neither is a tab that was opened and closed again.
    let (mut a, ctx) = collapsed();
    a.execute("operandi.toolbox.mode open");
    idle(&mut a, &ctx);
    assert!(a.views.panes().contains(&Pane::ToolProperties));
    assert!(!a.tool_properties_elsewhere(), "the built-in one");
    a.execute("operandi.panel.show kind:{Tool Properties}");
    idle(&mut a, &ctx);
    assert!(a.tool_properties_elsewhere());
    a.upper_frame
        .remove(crate::panel_registry::PanelKind::ToolProperties);
    idle(&mut a, &ctx);
    assert!(!a.tool_properties_elsewhere(), "closed again");
    // And a saved layout reopened without it.
    let saved = a.capture_layout().unwrap();
    a.apply_layout_doc(&saved).unwrap();
    idle(&mut a, &ctx);
    assert!(!a.tool_properties_elsewhere());
}

#[test]
fn the_panels_hold_still_frame_after_frame_in_every_mode() {
    // Jason's report, 2026-11-29: the sizes drifted while the bar was
    // narrow; and Open comes back exactly as it was.
    let (mut a, ctx) = collapsed();
    a.execute("operandi.toolbox.mode open");
    idle(&mut a, &ctx);
    let tools = leaf(&a, Pane::Toolbox);
    let items = leaf(&a, Pane::Items);
    for mode in ["compact", "collapsed"] {
        a.execute(&format!("operandi.toolbox.mode {mode}"));
        idle(&mut a, &ctx);
        let view = leaf(&a, Pane::Viewport(a.active_view));
        for _ in 0..60 {
            draw(&mut a, &ctx, SIZE, vec![]);
        }
        let now = leaf(&a, Pane::Items);
        assert!(
            (now.width() - items.width()).abs() < 1.,
            "{mode}: {items:?} -> {now:?}"
        );
        let later = leaf(&a, Pane::Viewport(a.active_view));
        assert!(
            (later.right() - view.right()).abs() < 1.,
            "{mode}: {view:?} -> {later:?}"
        );
    }
    a.execute("operandi.toolbox.mode open");
    idle(&mut a, &ctx);
    assert!((leaf(&a, Pane::Toolbox).width() - tools.width()).abs() < 1.);
    assert!((leaf(&a, Pane::Items).width() - items.width()).abs() < 1.);
}

#[test]
fn compact_is_the_icon_column_wide_however_it_is_reached() {
    // Jason's report, 2026-11-29: the icon column squeezed thin.
    let want = crate::toolbar_mode::compact_width();
    let check = |a: &Operandi, how: &str| {
        let bar = leaf(a, Pane::Toolbox).width();
        assert!((bar - want).abs() < 1.5, "{how}: {bar}");
    };
    // From Collapsed by the side tab's out arrow.
    let (mut a, ctx) = collapsed();
    let wider = a.toolbox_rects["Wider tool bar"].center();
    click(&mut a, &ctx, wider);
    idle(&mut a, &ctx);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Compact, "{}", a.status);
    check(&a, "out arrow");
    // From Collapsed by dragging the strip's edge outward.
    a.execute("operandi.toolbox.mode collapsed");
    idle(&mut a, &ctx);
    let x = edge(&a).x;
    drag_edge(&mut a, &ctx, x + 60.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Compact, "{}", a.status);
    check(&a, "edge drag out");
    // With Tool Properties as a panel elsewhere.
    a.execute("operandi.panel.show kind:{Tool Properties}");
    idle(&mut a, &ctx);
    check(&a, "panel elsewhere");
    // After a few round trips.
    for mode in ["open", "collapsed", "compact", "open", "compact"] {
        a.execute(&format!("operandi.toolbox.mode {mode}"));
        idle(&mut a, &ctx);
    }
    for _ in 0..30 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    check(&a, "round trips");
}

#[test]
fn the_bar_opens_and_closes_cleanly_again_and_again() {
    // Jason's report, 2026-11-29: the bar stopped collapsing and opening
    // properly. Ten rounds through every mode, by command and by the
    // side tab: each mode has its width and the others hold theirs.
    let (mut a, ctx) = collapsed();
    a.execute("operandi.toolbox.mode open");
    idle(&mut a, &ctx);
    let open = leaf(&a, Pane::Toolbox).width();
    let items = leaf(&a, Pane::Items).width();
    let check = |a: &Operandi, round: usize| {
        let bar = leaf(a, Pane::Toolbox).width();
        let want = match a.toolbar_mode() {
            ToolbarMode::Open => open,
            ToolbarMode::Compact => crate::toolbar_mode::compact_width(),
            ToolbarMode::Collapsed => collapsed_width(),
        };
        assert!(
            (bar - want).abs() < 1.5,
            "round {round} {:?}: {bar} not {want}",
            a.toolbar_mode()
        );
        let right = leaf(a, Pane::Items).width();
        assert!(
            (right - items).abs() < 1.,
            "round {round}: right panels {right} not {items}"
        );
    };
    for round in 0..10 {
        for mode in [
            "compact",
            "collapsed",
            "open",
            "collapsed",
            "compact",
            "open",
        ] {
            a.execute(&format!("operandi.toolbox.mode {mode}"));
            idle(&mut a, &ctx);
            check(&a, round);
        }
        // The side tab's arrows.
        for narrower in [true, true, false, false] {
            let key = if narrower {
                "Narrower tool bar"
            } else {
                "Wider tool bar"
            };
            let at = a.toolbox_rects[key].center();
            click(&mut a, &ctx, at);
            idle(&mut a, &ctx);
            check(&a, round);
        }
    }
    assert_eq!(a.toolbar_mode(), ToolbarMode::Open);
}
