//! Several falloffs per Mesh Stack operation (GitHub #118,
//! meshop_tool_chain.rs): each op's Falloffs row stacks falloff rows, each
//! with its own Enable, Invert and Blend, evaluated bottom first.
//!
//! Acceptance criteria (the issue's tests 1-7):
//! 1. Two falloffs with Add give the clamped sum, in either order;
//!    Subtract depends on the order.
//! 2. Each of the six blends, with the top row's Invert off and on, gives
//!    the spec's formula against a known bottom weight (F-3, F-4).
//! 3. A disabled row is skipped; all rows disabled = the op is unshaped,
//!    as with no falloff; rows that weigh 0 make the op do nothing (F-5).
//! 4. One falloff item shared by two ops on two meshes, with different
//!    Blend and Invert per row, gives each op its own result (F-2).
//! 5. An old scene (links with only falloff and blend) opens and gives the
//!    same mesh; unchanged scenes save as before (F-7).
//! 6. Add, link, unlink, reorder and row edits are one undo step each;
//!    undo, redo and save/reopen agree (F-8).
//! 7. Linking the same falloff twice into one op is refused (F-1).
//!
//! Also: new rows' default Blend (F-6) and the script commands.
use crate::mesh_stack_tools::{add, add_falloff, cube, ok, with_base};
use glam::DVec3;
use operandi_core::mesh_stack_editor::OpRef;
use operandi_core::meshop_tool_chain::{ChainLink, FalloffBlend, FalloffEdit};
use operandi_core::*;
use serde_json::json;

/// Weight 2/3 at the cube's top (y = 0.5) and 1/3 at its bottom.
fn along_y() -> Falloff {
    Falloff::Linear(LinearFalloff {
        start: DVec3::new(0., 1.5, 0.),
        end: DVec3::new(0., -1.5, 0.),
        ..Default::default()
    })
}
/// The same along X: 2/3 at x = 0.5, 1/3 at x = -0.5.
fn along_x() -> Falloff {
    Falloff::Linear(LinearFalloff {
        start: DVec3::new(1.5, 0., 0.),
        end: DVec3::new(-1.5, 0., 0.),
        ..Default::default()
    })
}
/// Far above the cube: weight 0 at every point.
fn nowhere() -> Falloff {
    Falloff::Linear(LinearFalloff {
        start: DVec3::new(0., 10., 0.),
        end: DVec3::new(0., 9., 0.),
        ..Default::default()
    })
}
/// Pushing 0.1·√3 along the averaged normals moves every cube corner
/// from ±0.5 to ±0.6, so a corner's move tells its weight.
fn grow() -> serde_json::Value {
    json!({ "dist": 0.1 * 3f64.sqrt() })
}
fn edit(e: &mut Editor, edit: FalloffEdit) -> Result<()> {
    e.dispatch(Command::MeshOpFalloff(Box::new(edit)))
}
fn links(e: &Editor, op: OpRef) -> Vec<ChainLink> {
    let s = e.scene.item(op.item).unwrap().mesh_stack.as_ref().unwrap();
    s.ops[s.index_of(op.op).unwrap()].falloffs.clone()
}
fn set_row(
    e: &mut Editor,
    op: OpRef,
    falloff: u64,
    enable: Option<bool>,
    invert: Option<bool>,
    blend: Option<FalloffBlend>,
) -> Result<()> {
    edit(
        e,
        FalloffEdit::SetRow {
            op,
            falloff,
            enable,
            invert,
            blend,
        },
    )
}
/// Each cube corner's weight, from how far the Push moved it.
fn weights(e: &Editor, item: u64) -> Vec<f64> {
    let c = cube();
    ok(e, item)
        .vertices
        .iter()
        .zip(&c.vertices)
        .map(|(p, was)| p.distance(*was) / (was.length() * 0.2))
        .collect()
}
/// A cube with a Push whose Falloffs are `rows`, bottom first; returns the
/// editor, the mesh, the op and the falloff items.
fn stacked(rows: &[Falloff]) -> (Editor, u64, OpRef, Vec<u64>) {
    let (mut e, id) = with_base(cube());
    let op = add(&mut e, id, "xfrm.push.item", grow());
    let ids = rows.iter().map(|f| add_falloff(&mut e, op, *f)).collect();
    (e, id, op, ids)
}
/// The weights one falloff alone gives.
fn alone(f: Falloff) -> Vec<f64> {
    let (e, id, _, _) = stacked(&[f]);
    weights(&e, id)
}
fn close(got: &[f64], want: &[f64], what: &str) {
    assert_eq!(got.len(), want.len());
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() < 1e-9, "{what}: point {i}: got {g}, want {w}");
    }
}

/// Test 1: Add is the clamped sum in either order; Subtract isn't.
#[test]
fn two_falloffs_add_up_in_either_order() {
    let (a, b) = (alone(along_y()), alone(along_x()));
    // The two ramps differ point by point, and some sums pass 1.
    assert!(a.iter().zip(&b).any(|(x, y)| x + y > 1.));
    let sum: Vec<f64> = a.iter().zip(&b).map(|(x, y)| (x + y).min(1.)).collect();
    let (e, id, _, _) = stacked(&[along_y(), along_x()]);
    close(&weights(&e, id), &sum, "y then x, Add");
    let (e, id, _, _) = stacked(&[along_x(), along_y()]);
    close(&weights(&e, id), &sum, "x then y, Add");
    // Subtract: bottom minus top, so the order matters.
    let (mut e, id, op, f) = stacked(&[along_y(), along_x()]);
    set_row(&mut e, op, f[1], None, None, Some(FalloffBlend::Subtract)).unwrap();
    let y_minus_x = weights(&e, id);
    let (mut e, id, op, f) = stacked(&[along_x(), along_y()]);
    set_row(&mut e, op, f[1], None, None, Some(FalloffBlend::Subtract)).unwrap();
    let x_minus_y = weights(&e, id);
    let want: Vec<f64> = a.iter().zip(&b).map(|(x, y)| (x - y).max(0.)).collect();
    close(&y_minus_x, &want, "y minus x");
    assert!(
        y_minus_x
            .iter()
            .zip(&x_minus_y)
            .any(|(p, q)| (p - q).abs() > 0.1),
        "Subtract depends on the order"
    );
}

/// Test 2: the blend grid. Bottom weight a, top row's weight b (1 - b
/// when inverted), for each of the six blends (F-3, F-4).
#[test]
fn every_blend_with_and_without_invert() {
    let (a, b) = (alone(along_y()), alone(along_x()));
    let blends = [
        FalloffBlend::Override,
        FalloffBlend::Add,
        FalloffBlend::Subtract,
        FalloffBlend::Multiply,
        FalloffBlend::Min,
        FalloffBlend::Max,
    ];
    assert_eq!(FalloffBlend::ALL, blends, "the spec's order (F-4)");
    for blend in blends {
        for invert in [false, true] {
            let (mut e, id, op, f) = stacked(&[along_y(), along_x()]);
            set_row(&mut e, op, f[1], None, Some(invert), Some(blend)).unwrap();
            let want: Vec<f64> = a
                .iter()
                .zip(&b)
                .map(|(&a, &b)| {
                    let b = if invert { 1. - b } else { b };
                    match blend {
                        FalloffBlend::Override => b,
                        FalloffBlend::Add => (a + b).min(1.),
                        FalloffBlend::Subtract => (a - b).max(0.),
                        FalloffBlend::Multiply => a * b,
                        FalloffBlend::Min => a.min(b),
                        FalloffBlend::Max => a.max(b),
                    }
                })
                .collect();
            close(
                &weights(&e, id),
                &want,
                &format!("{blend:?}, invert {invert}"),
            );
        }
    }
    // The bottom row starts the result: its Blend changes nothing, its
    // Invert does.
    let (mut e, id, op, f) = stacked(&[along_y()]);
    set_row(&mut e, op, f[0], None, None, Some(FalloffBlend::Subtract)).unwrap();
    close(&weights(&e, id), &a, "bottom row's Blend is unused");
    set_row(&mut e, op, f[0], None, Some(true), None).unwrap();
    let inverted: Vec<f64> = a.iter().map(|w| 1. - w).collect();
    close(&weights(&e, id), &inverted, "bottom row inverted");
}

/// Test 3 (F-5): disabled rows are skipped; with every row off the op is
/// unshaped, as with no falloff; rows on but weighing 0 stop the op.
#[test]
fn disabled_rows_are_skipped_and_none_on_means_no_falloff() {
    let a = alone(along_y());
    let (mut e, id, op, f) = stacked(&[along_y(), along_x()]);
    set_row(&mut e, op, f[1], Some(false), None, None).unwrap();
    close(&weights(&e, id), &a, "top row off");
    // The bottom row off: the top row is the first one on, so it starts
    // the result and its Blend (Add) is unused.
    set_row(&mut e, op, f[1], Some(true), None, None).unwrap();
    set_row(&mut e, op, f[0], Some(false), None, None).unwrap();
    close(&weights(&e, id), &alone(along_x()), "bottom row off");
    // Every row off: as if the op had no falloff (full move everywhere).
    set_row(&mut e, op, f[1], Some(false), None, None).unwrap();
    let (mut plain, pid) = with_base(cube());
    add(&mut plain, pid, "xfrm.push.item", grow());
    assert_eq!(ok(&e, id), ok(&plain, pid));
    // Rows on that weigh 0 everywhere: the op does nothing.
    let (e, id, _, _) = stacked(&[nowhere()]);
    assert_eq!(ok(&e, id), cube());
}

/// Test 4 (F-2): Blend and Invert belong to the row under each op, so one
/// shared falloff can Subtract on one op and be inverted on another.
#[test]
fn a_shared_falloff_blends_its_own_way_on_each_op() {
    let (a, b) = (alone(along_y()), alone(along_x()));
    let (mut e, one) = with_base(cube());
    let op1 = add(&mut e, one, "xfrm.push.item", grow());
    add_falloff(&mut e, op1, along_y());
    let shared = add_falloff(&mut e, op1, along_x());
    set_row(
        &mut e,
        op1,
        shared,
        None,
        None,
        Some(FalloffBlend::Subtract),
    )
    .unwrap();
    // A second mesh, its own Push and ramp, and the shared falloff on top.
    e.scene.new_mesh().unwrap();
    let two = e.scene.items.iter().rev().find(|i| i.is_mesh()).unwrap().id;
    e.scene.item_mut(two).unwrap().mesh = cube().into();
    let op2 = add(&mut e, two, "xfrm.push.item", grow());
    add_falloff(&mut e, op2, along_y());
    edit(
        &mut e,
        FalloffEdit::Link {
            op: op2,
            falloff: shared,
        },
    )
    .unwrap();
    set_row(
        &mut e,
        op2,
        shared,
        None,
        Some(true),
        Some(FalloffBlend::Add),
    )
    .unwrap();
    let minus: Vec<f64> = a.iter().zip(&b).map(|(x, y)| (x - y).max(0.)).collect();
    let plus_inverted: Vec<f64> = a
        .iter()
        .zip(&b)
        .map(|(x, y)| (x + 1. - y).min(1.))
        .collect();
    close(&weights(&e, one), &minus, "first op: Subtract");
    close(
        &weights(&e, two),
        &plus_inverted,
        "second op: Add, inverted",
    );
    // The first op's row kept its own settings.
    let row = links(&e, op1)[1];
    assert_eq!(
        (row.blend, row.invert, row.enable),
        (FalloffBlend::Subtract, false, true)
    );
    assert_eq!(e.scene.falloff_users(shared), [op1, op2]);
}

/// Test 5 (F-7): a scene saved before rows had settings (links with only
/// `falloff` and `blend`, native v69) opens and evaluates as before:
/// the first link starts the weight, each later one blends in. Unchanged
/// scenes still save that way.
#[test]
fn an_old_scene_opens_unchanged() {
    let (a, b) = (alone(along_y()), alone(along_x()));
    let (mut e, id, op, f) = stacked(&[along_y(), along_x()]);
    set_row(&mut e, op, f[1], None, None, Some(FalloffBlend::Subtract)).unwrap();
    // As an older build saved it: the bottom link with the default Add.
    set_row(&mut e, op, f[0], None, None, Some(FalloffBlend::Add)).unwrap();
    let mut doc: serde_json::Value =
        serde_json::from_slice(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert!(doc["version"].as_u64().unwrap() < 74, "no new fields used");
    /// The first `falloffs` list anywhere in the saved document.
    fn find_falloffs(v: &serde_json::Value) -> Option<serde_json::Value> {
        match v {
            serde_json::Value::Object(m) => m
                .get("falloffs")
                .filter(|f| f.is_array())
                .cloned()
                .or_else(|| m.values().find_map(find_falloffs)),
            serde_json::Value::Array(a) => a.iter().find_map(find_falloffs),
            _ => None,
        }
    }
    let saved = find_falloffs(&doc).expect("the op's falloff rows are saved");
    assert_eq!(
        saved,
        json!([{ "falloff": f[0] }, { "falloff": f[1], "blend": "subtract" }]),
        "links save as before"
    );
    doc["version"] = json!(69);
    let reopened = persistence::decode(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let e2 = Editor {
        scene: reopened,
        ..Default::default()
    };
    let want: Vec<f64> = a.iter().zip(&b).map(|(x, y)| (x - y).max(0.)).collect();
    close(&weights(&e2, id), &want, "old scene");
    let row = links(&e2, op)[0];
    assert!(row.enable && !row.invert, "old links open on, not inverted");
    // A row setting an older build can't read raises the version, and a
    // file claiming an older version with one is refused.
    set_row(&mut e, op, f[1], None, Some(true), None).unwrap();
    let mut doc: serde_json::Value =
        serde_json::from_slice(&persistence::encode(&e.scene).unwrap()).unwrap();
    assert_eq!(doc["version"], json!(74));
    doc["version"] = json!(73);
    assert!(persistence::decode(&serde_json::to_vec(&doc).unwrap()).is_err());
}

/// Test 6 (F-8): each edit is one undo step; undo gives back the scene
/// from before and redo the one after, byte for byte; save/reopen keeps
/// the rows. Edits that change nothing record nothing.
#[test]
fn row_edits_undo_redo_and_save() {
    let (mut e, id) = with_base(cube());
    let op = add(&mut e, id, "xfrm.push.item", grow());
    let bytes = |e: &Editor| persistence::encode(&e.scene).unwrap();
    let step = |e: &mut Editor, change: FalloffEdit| {
        let (before, undo) = (bytes(e), e.history.undo.len());
        edit(e, change.clone()).unwrap();
        assert_eq!(e.history.undo.len(), undo + 1, "{change:?}: one step");
        let after = bytes(e);
        assert_ne!(before, after, "{change:?} changed something");
        e.dispatch(Command::Undo).unwrap();
        assert_eq!(bytes(e), before, "{change:?}: undo");
        e.dispatch(Command::Redo).unwrap();
        assert_eq!(bytes(e), after, "{change:?}: redo");
    };
    use operandi_core::meshop_tool_chain::FalloffKind::{Linear, Radial};
    step(&mut e, FalloffEdit::Add { op, kind: Linear });
    step(&mut e, FalloffEdit::Add { op, kind: Radial });
    let ids: Vec<u64> = links(&e, op).iter().map(|l| l.falloff).collect();
    let (low, high) = (ids[0], ids[1]);
    let row = |falloff, enable, invert, blend| FalloffEdit::SetRow {
        op,
        falloff,
        enable,
        invert,
        blend,
    };
    step(&mut e, row(high, None, None, Some(FalloffBlend::Max)));
    step(&mut e, row(low, None, Some(true), None));
    step(&mut e, row(high, Some(false), None, None));
    step(
        &mut e,
        FalloffEdit::Move {
            op,
            falloff: high,
            position: 0,
        },
    );
    assert_eq!(
        links(&e, op).iter().map(|l| l.falloff).collect::<Vec<_>>(),
        [high, low]
    );
    step(&mut e, FalloffEdit::Unlink { op, falloff: low });
    step(&mut e, FalloffEdit::Link { op, falloff: low });
    // No change, no step.
    let undo = e.history.undo.len();
    edit(
        &mut e,
        row(high, Some(false), None, Some(FalloffBlend::Max)),
    )
    .unwrap();
    edit(
        &mut e,
        FalloffEdit::Move {
            op,
            falloff: high,
            position: 0,
        },
    )
    .unwrap();
    assert_eq!(e.history.undo.len(), undo);
    // Save and reopen keep every row setting.
    let reopened = persistence::decode(&bytes(&e)).unwrap();
    let e2 = Editor {
        scene: reopened,
        ..Default::default()
    };
    assert_eq!(links(&e2, op), links(&e, op));
    assert_eq!(ok(&e2, id), ok(&e, id));
}

/// Test 7 (F-1): one falloff can't be linked twice into one op; other bad
/// row edits are refused too, and refusals change nothing.
#[test]
fn bad_row_edits_are_refused() {
    let (mut e, _, op, f) = stacked(&[along_y(), along_x()]);
    let before = e.scene.clone();
    let err = edit(&mut e, FalloffEdit::Link { op, falloff: f[0] }).unwrap_err();
    assert!(err.contains("already"), "{err}");
    assert!(
        edit(
            &mut e,
            FalloffEdit::Move {
                op,
                falloff: f[0],
                position: 2,
            }
        )
        .is_err(),
        "past the top"
    );
    assert!(set_row(&mut e, op, 999, Some(false), None, None).is_err());
    assert!(
        edit(
            &mut e,
            FalloffEdit::Move {
                op,
                falloff: 999,
                position: 0,
            }
        )
        .is_err()
    );
    assert_eq!(e.scene, before);
}

/// F-1, F-6: adding stacks a row on top. A new bottom row gets Override,
/// a new row above others Add.
#[test]
fn new_rows_go_on_top_with_their_default_blend() {
    let (mut e, _, op, f) = stacked(&[along_y(), along_x(), nowhere()]);
    let rows = links(&e, op);
    assert_eq!(rows.iter().map(|l| l.falloff).collect::<Vec<_>>(), f);
    assert_eq!(
        rows.iter().map(|l| l.blend).collect::<Vec<_>>(),
        [FalloffBlend::Override, FalloffBlend::Add, FalloffBlend::Add]
    );
    assert!(rows.iter().all(|l| l.enable && !l.invert));
    // Emptied, a link is the bottom row again.
    for id in &f {
        edit(&mut e, FalloffEdit::Unlink { op, falloff: *id }).unwrap();
    }
    edit(&mut e, FalloffEdit::Link { op, falloff: f[2] }).unwrap();
    assert_eq!(links(&e, op)[0].blend, FalloffBlend::Override);
}

/// The script commands: meshop.falloffLinkSet and meshop.falloffMove.
#[test]
fn script_commands_set_and_move_rows() {
    let (mut e, _, op, f) = stacked(&[along_y(), along_x()]);
    let at = format!("op:{}:{}", op.item, op.op);
    let run = |e: &mut Editor, line: String| {
        command_line::run_line(e, &line)
            .expect("a headless command")
            .map(|_| ())
    };
    run(
        &mut e,
        format!(
            "meshop.falloffLinkSet op:{at} falloff:{} enable:false invert:true blend:multiply",
            f[1]
        ),
    )
    .unwrap();
    let row = links(&e, op)[1];
    assert_eq!(
        (row.enable, row.invert, row.blend),
        (false, true, FalloffBlend::Multiply)
    );
    run(
        &mut e,
        format!("meshop.falloffMove op:{at} falloff:{} position:0", f[1]),
    )
    .unwrap();
    assert_eq!(links(&e, op)[0].falloff, f[1]);
    let err = run(
        &mut e,
        format!(
            "meshop.falloffLinkSet op:{at} falloff:{} blend:average",
            f[1]
        ),
    )
    .unwrap_err();
    assert!(err.contains("override"), "names the choices: {err}");
}
