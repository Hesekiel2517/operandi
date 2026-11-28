//! Falloffs in the Mesh Stack panel (MSF-02..04, mesh_stack_falloff_ui.rs):
//! the Tool Chain rows, the Add browser and the falloff's Properties tab.
use super::tests::{draw, pointer};
use super::*;
use crate::mesh_stack_ui::OpKey;
use operandi_core::mesh_stack_editor::OpRef;

const SIZE: Vec2 = vec2(1440., 900.);

/// An empty mesh with a Quantize op, Mesh Stack tab in front.
fn stacked() -> (Operandi, Context, OpRef) {
    let mut a = Operandi::empty();
    a.run(Command::NewMesh);
    a.run(Command::MeshOpCreate("xfrm.push.item".into()));
    let item = a.editor.scene.items[0].id;
    let op = a.editor.scene.items[0].mesh_stack.as_ref().unwrap().ops[0].id;
    let page = a
        .upper_frame
        .tabs
        .iter()
        .position(|k| *k == panel_registry::PanelKind::MeshStack)
        .expect("the Mesh Stack tab is in the default layout");
    a.upper_frame.show_page(page);
    let ctx = Context::default();
    theme::install(&ctx);
    for _ in 0..3 {
        draw(&mut a, &ctx, SIZE, vec![]);
    }
    (a, ctx, OpRef { item, op })
}
fn click(a: &mut Operandi, ctx: &Context, at: Pos2) {
    draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    draw(
        a,
        ctx,
        SIZE,
        vec![
            pointer(at, true, Modifiers::NONE),
            pointer(at, false, Modifiers::NONE),
        ],
    );
    draw(a, ctx, SIZE, vec![]);
}
fn keys(a: &Operandi) -> Vec<OpKey> {
    a.mesh_stack_tree.rects.iter().map(|(k, _)| *k).collect()
}
fn rect_of(a: &Operandi, key: OpKey) -> Rect {
    a.mesh_stack_tree
        .rects
        .iter()
        .find(|(k, _)| *k == key)
        .unwrap_or_else(|| panic!("{key:?} in {:?}", keys(a)))
        .1
}

/// Closed while the op has no falloff; its arrow opens the Tool Chain
/// with the (Add Tool Chain) row, which opens the Add browser.
#[test]
fn the_tool_chain_opens_from_the_op_row_and_offers_add() {
    let (mut a, ctx, op) = stacked();
    assert!(!keys(&a).contains(&OpKey::Chain(op.item, op.op)));
    a.mesh_stack_toggled.insert((op.item, op.op));
    draw(&mut a, &ctx, SIZE, vec![]);
    assert_eq!(
        keys(&a),
        [
            OpKey::Op(op.item, op.op),
            OpKey::Chain(op.item, op.op),
            OpKey::AddFalloff(op.item, op.op),
            OpKey::Base(op.item),
        ]
    );
    let add = rect_of(&a, OpKey::AddFalloff(op.item, op.op)).center();
    click(&mut a, &ctx, add);
    assert_eq!(a.add_falloff_target, Some(op));
    assert!(
        a.add_browsers
            .get(crate::mesh_stack_falloff_ui::ADD_FALLOFF)
            .is_some_and(|b| b.0.open)
    );
}

/// A pick from the browser adds a falloff, opens the chain, and the op's
/// Properties gain a tab named after the falloff.
#[test]
fn an_added_falloff_shows_in_the_list_and_gets_its_own_tab() {
    let (mut a, ctx, op) = stacked();
    let edit = crate::mesh_stack_falloff_ui::picked_edit("new:radial", op).unwrap();
    a.run(Command::MeshOpFalloff(Box::new(edit)));
    draw(&mut a, &ctx, SIZE, vec![]);
    let f = a
        .editor
        .scene
        .items
        .iter()
        .find(|i| i.is_falloff())
        .unwrap()
        .clone();
    assert_eq!(f.name, "Radial Falloff");
    assert!(keys(&a).contains(&OpKey::Falloff(op.item, op.op, f.id)));
    let row = rect_of(&a, OpKey::Falloff(op.item, op.op, f.id)).center();
    click(&mut a, &ctx, row);
    assert_eq!(a.mesh_stack_falloff, Some((op, f.id)));
    assert_eq!(a.mesh_op_tabs(), ["Mesh Op", "Radial Falloff"]);
    assert_eq!(a.properties_tab, "Radial Falloff");
    // The falloff's rows are drawn on its tab.
    crate::ui_inventory::take_rects();
    draw(&mut a, &ctx, SIZE, vec![]);
    let rects = crate::ui_inventory::take_rects();
    assert!(rects.contains_key("Falloff Type"), "{:?}", rects.keys());
    assert!(rects.contains_key("Remove Falloff"));
}

/// An existing falloff is offered under Existing, and picking it links it.
#[test]
fn the_browser_offers_existing_falloffs_to_share() {
    let (mut a, _, op) = stacked();
    a.run_command_line("meshop.falloffAdd type:linear");
    a.run(Command::MeshOpCreate("xfrm.push.item".into()));
    let other = OpRef {
        item: op.item,
        op: a.editor.meshop_row.unwrap().op.unwrap(),
    };
    let catalog = crate::mesh_stack_falloff_ui::falloff_catalog(&a.editor.scene);
    let existing: Vec<&str> = catalog
        .entries
        .iter()
        .filter(|e| e.folder == ["Existing"])
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(existing.len(), 1);
    let edit = crate::mesh_stack_falloff_ui::picked_edit(existing[0], other).unwrap();
    a.run(Command::MeshOpFalloff(Box::new(edit)));
    let f = a
        .editor
        .scene
        .items
        .iter()
        .find(|i| i.is_falloff())
        .unwrap()
        .id;
    assert_eq!(a.editor.scene.falloff_users(f), [op, other]);
}

/// A falloff item selected in the Items list has its own Falloff tab, and
/// the retired Falloff step isn't offered by Add Operator.
#[test]
fn a_falloff_item_has_its_own_tab_and_the_old_step_is_gone() {
    let (mut a, _, _) = stacked();
    a.run_command_line("meshop.falloffAdd type:cylinder");
    let f = a
        .editor
        .scene
        .items
        .iter()
        .find(|i| i.is_falloff())
        .unwrap()
        .id;
    a.run(Command::SelectItem(Some(f)));
    assert_eq!(
        a.property_tabs().first(),
        Some(&crate::mesh_stack_falloff_ui::FALLOFF_TAB)
    );
    assert!(
        !crate::mesh_stack_ui::operator_catalog()
            .entries
            .iter()
            .any(|e| e.id == "falloff.meshop.item")
    );
}
