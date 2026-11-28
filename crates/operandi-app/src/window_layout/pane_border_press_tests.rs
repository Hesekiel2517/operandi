//! #83: dragging a dock split's resize line next to a 3D view resizes the
//! panels and never reaches the active tool (UIC-71).
use super::tests::{draw, pointer};
use super::*;
use operandi_layout::Pane;

const SIZE: Vec2 = vec2(1440., 900.);

fn setup() -> (Operandi, Context) {
    let root = crate::layouts_tests::data_root();
    let ctx = Context::default();
    let mut a = crate::layouts_tests::launch(&root, &ctx);
    a.execute("layout.restore Model");
    for _ in 0..3 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    assert!(a.layouts.mixed_dock, "the factory layout is a dock tree");
    (a, ctx)
}

/// A point on the line between the toolbox column and the 3D view, at mid
/// height: 3 points inside the view, where the line's grab still reaches.
fn line(a: &Operandi) -> Pos2 {
    let tree = &a.views.main;
    let toolbox = tree
        .tiles
        .find_pane(&Pane::Toolbox)
        .and_then(|id| tree.tiles.rect(id))
        .expect("the toolbox is docked");
    let view = a.viewport_rect;
    assert!(view.left() - toolbox.right() < 3., "{toolbox:?} {view:?}");
    pos2(view.left() + 3., view.center().y)
}

/// Hover, press, drag `dx` over two frames, release.
fn drag(a: &mut Operandi, ctx: &Context, from: Pos2, dx: f32) {
    let to = from + vec2(dx, 0.);
    let mid = from + vec2(dx / 2., 0.);
    for events in [
        vec![Event::PointerMoved(from)],
        vec![pointer(from, true, Modifiers::NONE)],
        vec![Event::PointerMoved(mid)],
        vec![Event::PointerMoved(to)],
        vec![pointer(to, false, Modifiers::NONE)],
        vec![],
    ] {
        draw(a, ctx, SIZE, events);
    }
}

#[test]
fn dragging_a_pane_border_both_ways_never_runs_the_tool() {
    let (mut a, ctx) = setup();
    a.activate(Tool::Box);
    draw(&mut a, &ctx, SIZE, vec![]);
    let before = a.editor.scene.clone();
    let left = a.viewport_rect.left();
    // The issue's steps: right first, then (tool active) back left.
    let at = line(&a);
    drag(&mut a, &ctx, at, 60.);
    assert_eq!(a.editor.scene, before, "the drag right made nothing");
    assert!(
        a.viewport_rect.left() > left + 30.,
        "the border moved right"
    );
    let wider = a.viewport_rect.left();
    let at = line(&a);
    drag(&mut a, &ctx, at, -60.);
    assert_eq!(a.editor.scene, before, "the drag left made nothing");
    assert!(
        a.viewport_rect.left() < wider - 30.,
        "the border moved left"
    );
    assert!(
        a.editor
            .session
            .live
            .as_ref()
            .is_some_and(|l| l.tool == Tool::Box),
        "the tool stays"
    );
}

#[test]
fn a_drag_inside_the_view_still_runs_the_tool() {
    let (mut a, ctx) = setup();
    a.activate(Tool::Box);
    draw(&mut a, &ctx, SIZE, vec![]);
    let before = a.editor.scene.clone();
    let at = a.viewport_rect.center();
    drag(&mut a, &ctx, at, 60.);
    assert_ne!(a.editor.scene, before, "Box drew a box");
}
