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
    a.activate(Tool::Box);
    a.run(Command::Preview(Parameters {
        size: DVec3::splat(2.),
        ..Default::default()
    }));
    a.run(Command::Apply);
    a.run(Command::Drop);
    a.execute("operandi.toolbox.mode collapsed");
    idle(&mut a, &ctx);
    (a, ctx)
}

fn idle(a: &mut Operandi, ctx: &Context) {
    for _ in 0..3 {
        draw(a, ctx, SIZE, vec![]);
    }
}

fn leaf(a: &Operandi, pane: Pane) -> Rect {
    let tiles = &a.views.main.tiles;
    tiles.rect(tiles.find_pane(&pane).unwrap()).unwrap()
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
    assert!(
        view.left() > tools.right(),
        "TMB-09: the view starts after it"
    );
    // The strip shows without hovering, in the column (TMB-09).
    let create = a.toolbox_rects["Category Create"];
    assert!(tools.contains_rect(create), "{create:?} in {tools:?}");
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
    let list = a.toolbox_rects["Collapsed flyout tools"];
    assert!(a.form_rects.values().any(|r| list.contains_rect(*r)));
    // Another tab switches it.
    let edge = a.toolbox_rects["Category Edge"].center();
    hover(&mut a, &ctx, edge);
    assert_eq!(a.toolbar.flyout, Some(Category::Edge));
    // Moving away closes it.
    let far = leaf(&a, Pane::Viewport(a.active_view)).center();
    for _ in 0..40 {
        hover(&mut a, &ctx, far);
    }
    assert!(a.toolbar.flyout.is_none());
    assert!(a.toolbar.flyout_rect.is_none());
}

#[test]
fn picking_a_tool_keeps_the_pop_out_with_its_properties_until_dropped() {
    // TMB-30.
    let (mut a, ctx) = collapsed();
    let deform = a.toolbox_rects["Category Deform"].center();
    hover(&mut a, &ctx, deform);
    idle(&mut a, &ctx);
    let narrow = a.toolbar.flyout_rect.expect("open").width();
    let list = a.toolbox_rects["Collapsed flyout tools"];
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
    let kept = a.toolbar.flyout_rect.expect("kept");
    assert!(
        kept.width() > narrow + 100.,
        "Tool Properties beside the icons"
    );
    assert!(a.toolbar.flyout_locked);
    // Away and over other tabs: it stays, on the same tab.
    let far = leaf(&a, Pane::Viewport(a.active_view)).center();
    for _ in 0..40 {
        hover(&mut a, &ctx, far);
    }
    let polygon = a.toolbox_rects["Category Polygon"].center();
    hover(&mut a, &ctx, polygon);
    assert_eq!(a.toolbar.flyout, Some(Category::Deform));
    // Dropping the tool lets it go.
    a.run(Command::Drop);
    for _ in 0..40 {
        hover(&mut a, &ctx, far);
    }
    assert!(a.toolbar.flyout.is_none());
    assert!(!a.toolbar.flyout_locked);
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
    a.toolbar.hide_delay = Some(crate::toolbar_mode::STRIP_HIDE_SECONDS);
    idle(&mut a, &ctx);
    assert!(!a.line_state("operandi.toolbox.pinTabs").unwrap().on);
    let tools = leaf(&a, Pane::Toolbox);
    hover(&mut a, &ctx, tools.center());
    let pin = a.toolbox_rects["Pin tool tabs"].center();
    click(&mut a, &ctx, pin);
    assert!(a.tabs_pinned(), "{}", a.status);
    assert!(a.line_state("operandi.toolbox.pinTabs").unwrap().on);
    let far = leaf(&a, Pane::Viewport(a.active_view)).center();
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
