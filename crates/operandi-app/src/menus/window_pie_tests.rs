//! The Windows pie (window_pie.rs): its key and form, docking the editors
//! beside the view area and back to exactly the old size, the UV split,
//! and the Render / Preview toggles.
use super::*;
use crate::layouts_tests::{SIZE, data_root, frames, launch};
use crate::panel_dot::Dot;
use crate::panel_registry::PanelKind;
use crate::tests::draw_held;
use crate::window_pie::{EDGE, PIE, PIE_LINE, UV_SPLIT, WINDOW};
use operandi_layout::Pane;

fn app() -> (Operandi, Context) {
    let ctx = Context::default();
    let mut a = launch(&data_root(), &ctx);
    frames(&mut a, &ctx, 2);
    (a, ctx)
}

fn slot_line(a: &Operandi, label: &str) -> String {
    let pie = a.pie_named(PIE).expect("the Windows pie is a form");
    (0..crate::pie_menu::SLOTS)
        .filter_map(|i| pie.slot(i))
        .find(|e| e.label == label)
        .unwrap_or_else(|| panic!("no {label} slot"))
        .command
        .clone()
}

fn lit(a: &Operandi, line: &str) -> bool {
    a.line_state(line).expect("a known line").on
}

fn view_rect(a: &Operandi) -> Rect {
    a.view_rects[&a.active_view]
}

fn close(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() < 0.6 && (a.max - b.max).length() < 0.6
}

/// The drawn rect of `kind`'s dock tab.
fn dock_rect(a: &Operandi, kind: PanelKind) -> Rect {
    let Some(Pane::DockTab(key)) = a.registry_dock_pane(kind) else {
        panic!("{kind:?} isn't docked");
    };
    a.dot_panel_rect(Dot::Tab(key)).expect("the dock drew")
}

/// Whether `kind`'s dock sits inside the view area's tile (LAY-Q11 says
/// it must not).
fn inside_view_area(a: &Operandi, kind: PanelKind) -> bool {
    let tree = &a.views.main;
    let area = a.views.view_area_tile().expect("a view area");
    let pane = a.registry_dock_pane(kind).unwrap();
    let mut tile = tree.tiles.find_pane(&pane).unwrap();
    while let Some(parent) = tree.tiles.parent_of(tile) {
        if parent == area {
            return true;
        }
        tile = parent;
    }
    false
}

#[test]
fn option_space_opens_the_windows_pie_a_form_of_command_lines() {
    let (mut a, ctx) = app();
    assert_eq!(a.bindings[PIE_LINE], "Alt+Space");
    // The View pie keeps Ctrl+Space (UIC-19).
    assert_eq!(a.bindings[crate::pie_menu::VIEW_LINE], "Ctrl+Space");
    assert_eq!(a.action_label(PIE_LINE), "Pie: Windows");
    let pie = a.pie_named(PIE).unwrap();
    let labels: Vec<&str> = (0..crate::pie_menu::SLOTS)
        .filter_map(|i| pie.slot(i))
        .map(|e| e.label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "3D View",
            "UV View",
            "Shader Tree",
            "Schematic",
            "Node View",
            "Preview",
            "Mesh Stack",
            "Render"
        ]
    );
    // Every slot is a known command line (UIC-221).
    for i in 0..crate::pie_menu::SLOTS {
        let e = pie.slot(i).unwrap();
        assert!(a.line_state(&e.command).is_some(), "unknown {}", e.command);
    }
    let held = Modifiers::ALT;
    let space = Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: held,
    };
    let at = view_rect(&a).center();
    draw_held(&mut a, &ctx, SIZE, vec![Event::PointerMoved(at)], held);
    draw_held(&mut a, &ctx, SIZE, vec![space], held);
    assert_eq!(a.pie.as_ref().map(|p| p.pie.name.as_str()), Some(PIE));
}

#[test]
fn each_editor_docks_on_its_side_and_gives_the_views_their_room_back() {
    let mut cases = vec![
        (PanelKind::MeshStack, "Mesh Stack"),
        (PanelKind::ShaderTree, "Shader Tree"),
    ];
    if crate::anim_switch::enabled() {
        cases.push((PanelKind::Schematic, "Schematic"));
    }
    for (kind, label) in cases {
        let (mut a, ctx) = app();
        let line = slot_line(&a, label);
        let before = view_rect(&a);
        let tabs = a.upper_frame.tabs.clone();
        let mixed = a.layouts.mixed_dock;
        assert!(!lit(&a, &line), "{label}: not lit before");
        a.execute(&line);
        frames(&mut a, &ctx, 2);
        assert!(a.edge_docked(kind), "{label}: {}", a.status);
        assert!(lit(&a, &line), "{label}: lit while docked (UIC-223)");
        assert!(!inside_view_area(&a, kind), "{label}: beside the views");
        let now = view_rect(&a);
        let dock = dock_rect(&a, kind);
        match kind {
            PanelKind::MeshStack => {
                assert!(dock.right() <= now.left() + 1., "{label}: {dock:?} {now:?}");
                assert!(now.width() < before.width() - 50.);
            }
            PanelKind::ShaderTree => {
                assert!(dock.left() >= now.right() - 1., "{label}: {dock:?} {now:?}");
                assert!(now.width() < before.width() - 50.);
            }
            _ => {
                assert!(dock.top() >= now.bottom() - 1., "{label}: {dock:?} {now:?}");
                assert!(now.height() < before.height() - 50.);
            }
        }
        // Out of its sidebar group while docked, so it shows once.
        assert!(!a.upper_frame.contains(kind), "{label}");
        a.execute(&line);
        frames(&mut a, &ctx, 2);
        assert!(!a.edge_docked(kind), "{label}: {}", a.status);
        assert!(!lit(&a, &line));
        assert!(
            close(view_rect(&a), before),
            "{label}: {:?} != {before:?}",
            view_rect(&a)
        );
        assert_eq!(a.upper_frame.tabs, tabs, "{label}: back in its tab group");
        assert_eq!(a.layouts.mixed_dock, mixed, "{label}");
    }
}

#[test]
fn two_editors_at_once_close_in_any_order_to_the_old_size() {
    let (mut a, ctx) = app();
    let before = view_rect(&a);
    let mesh = slot_line(&a, "Mesh Stack");
    let shader = slot_line(&a, "Shader Tree");
    a.execute(&mesh);
    a.execute(&shader);
    frames(&mut a, &ctx, 2);
    assert!(a.edge_docked(PanelKind::MeshStack) && a.edge_docked(PanelKind::ShaderTree));
    let both = view_rect(&a);
    assert!(both.width() < before.width() - 100.);
    // The first one docked closes first: the other keeps its place.
    a.execute(&mesh);
    frames(&mut a, &ctx, 2);
    assert!(!a.edge_docked(PanelKind::MeshStack));
    assert!(a.edge_docked(PanelKind::ShaderTree));
    assert!((view_rect(&a).right() - both.right()).abs() < 0.6);
    a.execute(&shader);
    frames(&mut a, &ctx, 2);
    assert!(
        close(view_rect(&a), before),
        "{:?} != {before:?}",
        view_rect(&a)
    );
}

#[test]
fn bottom_editors_share_one_row_of_tabs() {
    if !crate::anim_switch::enabled() {
        return;
    }
    let (mut a, ctx) = app();
    let before = view_rect(&a);
    a.execute(&format!("{EDGE} Schematic"));
    a.execute(&format!("{EDGE} kind:{{Mesh Stack}} side:bottom"));
    frames(&mut a, &ctx, 2);
    let tree = &a.views.main;
    let parent = |kind| {
        let pane = a.registry_dock_pane(kind).unwrap();
        tree.tiles.parent_of(tree.tiles.find_pane(&pane).unwrap())
    };
    assert_eq!(parent(PanelKind::Schematic), parent(PanelKind::MeshStack));
    a.execute(&format!("{EDGE} Schematic"));
    a.execute(&format!("{EDGE} kind:{{Mesh Stack}} on:false"));
    frames(&mut a, &ctx, 2);
    assert!(
        close(view_rect(&a), before),
        "{:?} != {before:?}",
        view_rect(&a)
    );
}

#[test]
fn node_view_docks_below_or_says_what_to_select() {
    let (mut a, ctx) = app();
    let line = slot_line(&a, "Node View");
    let state = a.line_state(&line).unwrap();
    if crate::node_view_open::group_to_show(&a).is_none() {
        assert_eq!(
            state.unavailable.as_deref(),
            Some(crate::node_view_open::NOTHING_TO_SHOW)
        );
        a.execute(&line);
        assert!(!a.edge_docked(PanelKind::NodeView));
        return;
    }
    let before = view_rect(&a);
    a.execute(&line);
    frames(&mut a, &ctx, 3);
    assert!(a.edge_docked(PanelKind::NodeView), "{}", a.status);
    assert!(dock_rect(&a, PanelKind::NodeView).top() >= view_rect(&a).bottom() - 1.);
    a.execute(&line);
    frames(&mut a, &ctx, 2);
    assert!(!a.edge_docked(PanelKind::NodeView));
    assert!(
        close(view_rect(&a), before),
        "{:?} != {before:?}",
        view_rect(&a)
    );
}

#[test]
fn uv_view_splits_the_panel_and_closes_back_to_its_place() {
    let (mut a, ctx) = app();
    let line = slot_line(&a, "UV View");
    assert_eq!(line, UV_SPLIT);
    let source = a.active_view;
    let before = view_rect(&a);
    assert!(!lit(&a, &line));
    a.execute(&line);
    frames(&mut a, &ctx, 2);
    let uv = a.active_view;
    assert_ne!(uv, source, "{}", a.status);
    assert!(matches!(a.views.pane_with_key(uv), Some(Pane::Uv(_))));
    let (left, right) = (a.view_rects[&source], a.view_rects[&uv]);
    assert!(
        right.left() >= left.right() - 1.,
        "the UV view is on the right"
    );
    assert!((left.width() - before.width() / 2.).abs() < 2.);
    // Lit over either half.
    assert!(lit(&a, &line));
    // The second pick, over the UV view, closes it.
    a.execute(&line);
    frames(&mut a, &ctx, 2);
    assert!(a.views.pane_with_key(uv).is_none());
    assert_eq!(a.active_view, source);
    assert!(
        close(view_rect(&a), before),
        "{:?} != {before:?}",
        view_rect(&a)
    );
    assert!(!lit(&a, &line));
}

#[test]
fn three_d_view_swaps_the_panel_in_place() {
    let (mut a, ctx) = app();
    let before = view_rect(&a);
    let key = a.active_view;
    a.execute(&format!("operandi.panel.kind {{UV View}} panel:{key}"));
    frames(&mut a, &ctx, 2);
    assert!(matches!(
        a.views.pane_with_key(a.active_view),
        Some(Pane::Uv(_))
    ));
    a.execute(&slot_line(&a, "3D View"));
    frames(&mut a, &ctx, 2);
    assert!(matches!(
        a.views.pane_with_key(a.active_view),
        Some(Pane::Viewport(_))
    ));
    assert!(close(view_rect(&a), before));
}

#[test]
fn render_and_preview_open_and_a_second_pick_closes_them() {
    let (mut a, _ctx) = app();
    let render = slot_line(&a, "Render");
    assert!(!a.render.open);
    a.execute(&render);
    assert!(a.render.open && lit(&a, &render));
    a.execute(&render);
    assert!(!a.render.open && !lit(&a, &render), "{}", a.status);
    let preview = slot_line(&a, "Preview");
    if !operandi_cycles::available() {
        assert!(a.line_state(&preview).unwrap().unavailable.is_some());
        return;
    }
    a.execute(&preview);
    assert!(a.preview.open && lit(&a, &preview));
    a.execute(&format!("{WINDOW} window:Preview on:false"));
    assert!(!a.preview.open);
}
