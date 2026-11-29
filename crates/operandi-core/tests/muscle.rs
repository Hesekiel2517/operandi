//! Muscles, demo slice (spec muscles-2026-11-28, MU-01..51): the Muscle
//! step, Muscle Push, jiggle, the commands and the Auto Rig hookup.
use glam::DVec3;
use operandi_core::mesh_stack::{MeshOp, MeshStack, OpKind, OpStatus};
use operandi_core::muscle::{self, MUSCLE_OP, MuscleValues, PUSH_OP, Shape};
use operandi_core::skin::{self, SkinValues};
use operandi_core::*;
use serde_json::{Value, json};
use std::f64::consts::FRAC_PI_2;

fn ok(e: &mut Editor, text: &str) {
    if let Err(err) = command_line::run_line(e, text).expect("headless") {
        panic!("{text}: {err}");
    }
}

fn err(e: &mut Editor, text: &str) -> String {
    command_line::run_line(e, text)
        .expect("headless")
        .expect_err("should be refused")
}

fn last(e: &Editor) -> u64 {
    e.scene.items.last().unwrap().id
}

/// Picks `ids` in order (the last is the primary).
fn pick(e: &mut Editor, ids: &[u64]) {
    let (primary, earlier) = ids.split_last().unwrap();
    e.scene.select_item(Some(*primary));
    e.scene.selection.also = earlier.to_vec();
}

/// An arm along X: shoulder at (-0.3,0,0), elbow at the origin, wrist at
/// (0.3,0,0). Turning the elbow about Z folds the wrist up towards +Y.
struct Arm {
    e: Editor,
    shoulder: u64,
    elbow: u64,
    wrist: u64,
}

fn arm() -> Arm {
    let mut e = Editor::default();
    let add = |e: &mut Editor, at: &str, parent: Option<u64>| {
        let parent = parent.map_or(String::new(), |p| format!(" parent:{p}"));
        ok(
            e,
            &format!("operandi.skel.add position:{at}{parent} preserveAlignment:true"),
        );
        last(e)
    };
    let shoulder = add(&mut e, "-0.3,0,0", None);
    let elbow = add(&mut e, "0,0,0", Some(shoulder));
    let wrist = add(&mut e, "0.3,0,0", Some(elbow));
    Arm {
        e,
        shoulder,
        elbow,
        wrist,
    }
}

/// The arm with a muscle from shoulder to wrist; the muscle's id.
fn arm_with_muscle() -> (Arm, u64) {
    let mut a = arm();
    pick(&mut a.e, &[a.shoulder, a.wrist]);
    ok(&mut a.e, "operandi.muscle.add");
    let m = last(&a.e);
    (a, m)
}

fn bend(a: &mut Arm, angle: f64) {
    a.e.scene.item_mut(a.elbow).unwrap().transform.rotation.z = angle;
}

fn values(e: &Editor, item: u64) -> MuscleValues {
    muscle::muscle_op(&e.scene, item).expect("a muscle").1
}

fn set(e: &mut Editor, item: u64, type_id: &str, change: Value) {
    let stack = e.scene.item_mut(item).unwrap().mesh_stack.as_mut().unwrap();
    let op = stack
        .ops
        .iter_mut()
        .find(|o| o.kind.type_id() == type_id)
        .unwrap();
    let mut v = op.kind.values();
    for (k, x) in change.as_object().unwrap() {
        v[k] = x.clone();
    }
    op.kind = OpKind::Op {
        type_id: type_id.into(),
        values: v,
    };
}

fn shown(e: &Editor, item: u64) -> Mesh {
    let s = e.evaluated(evaluate::Purpose::Final);
    s.item(item).unwrap().mesh.open().clone()
}

fn statuses(e: &Editor, item: u64) -> Vec<OpStatus> {
    e.mesh_stack
        .current(&e.scene, e.scene.item(item).unwrap())
        .unwrap()
        .statuses
}

/// The radius of ring `ring` (1..segments) of a muscle's shown mesh
/// around the line from its first point to its last.
fn ring_radius(mesh: &Mesh, sides: usize, ring: usize) -> f64 {
    let (a, b) = (mesh.vertices[0], *mesh.vertices.last().unwrap());
    let p = mesh.vertices[1 + (ring - 1) * sides];
    let along = (b - a).normalize();
    let out = p - a;
    (out - along * out.dot(along)).length()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

fn query(e: &Editor) -> Value {
    let text = command_exec::answer(e, "operandi.muscle.query", &Default::default())
        .expect("a query")
        .expect("it answers");
    serde_json::from_str(&text).unwrap()
}

// ------------------------------------------------------------ the Muscle step

#[test]
fn mu01_mu16_add_muscle_runs_between_the_two_picked_items() {
    let (mut a, m) = arm_with_muscle();
    let item = a.e.scene.item(m).unwrap();
    // MU-01: an ordinary mesh item with a Muscle step, selected.
    assert!(item.is_mesh() && muscle::is_muscle(item));
    assert_eq!(a.e.scene.selection.item, Some(m));
    let v = values(&a.e, m);
    assert_eq!((v.start, v.end), (a.shoulder, a.wrist));
    // MU-12: the Rest Length is their distance when it was made.
    near(v.rest_length, 0.6);
    // MU-10: the capsule runs from Start to End; a point at each end and
    // segments - 1 rings of sides points.
    let mesh = shown(&a.e, m);
    mesh.validate().unwrap();
    assert_eq!(mesh.vertices.len(), 2 + 11 * 12);
    assert!(mesh.vertices[0].distance(DVec3::new(-0.3, 0., 0.)) < 1e-9);
    assert!(
        mesh.vertices
            .last()
            .unwrap()
            .distance(DVec3::new(0.3, 0., 0.))
            < 1e-9
    );
    assert_eq!(statuses(&a.e, m), vec![OpStatus::Ok]);
    // One undo step takes it away again.
    a.e.dispatch(Command::Undo).unwrap();
    assert!(a.e.scene.item(m).is_none());
    a.e.dispatch(Command::Redo).unwrap();
    assert!(a.e.scene.item(m).is_some_and(muscle::is_muscle));
}

#[test]
fn mu16_add_muscle_with_nothing_picked_makes_two_locators_30cm_apart() {
    let mut e = Editor::default();
    e.scene.select_item(None);
    ok(&mut e, "operandi.muscle.add");
    let m = last(&e);
    let v = values(&e, m);
    let (start, end) = (e.scene.item(v.start).unwrap(), e.scene.item(v.end).unwrap());
    assert!(start.is_group_locator() && end.is_group_locator());
    near(v.rest_length, 0.3);
    assert_eq!(shown(&e, m).vertices.len(), 2 + 11 * 12);
    // One picked item is neither none nor two.
    pick(&mut e, &[v.start]);
    assert!(err(&mut e, "operandi.muscle.add").contains("two items"));
}

#[test]
fn mu11_fat_in_the_middle_thinner_at_the_ends_and_offsets_move_the_ends() {
    let (mut a, m) = arm_with_muscle();
    let mesh = shown(&a.e, m);
    near(ring_radius(&mesh, 12, 6), 0.035);
    assert!(ring_radius(&mesh, 12, 1) < ring_radius(&mesh, 12, 3));
    assert!(ring_radius(&mesh, 12, 3) < ring_radius(&mesh, 12, 6));
    near(ring_radius(&mesh, 12, 1), ring_radius(&mesh, 12, 11));
    // Offsets: the muscle starts a quarter of the way down and stops a
    // tenth short.
    set(
        &mut a.e,
        m,
        MUSCLE_OP,
        json!({"offsetStart": 0.25, "offsetEnd": 0.1, "sides": 6, "segments": 4}),
    );
    let mesh = shown(&a.e, m);
    assert_eq!(mesh.vertices.len(), 2 + 3 * 6);
    assert!(mesh.vertices[0].distance(DVec3::new(-0.15, 0., 0.)) < 1e-9);
    assert!(
        mesh.vertices
            .last()
            .unwrap()
            .distance(DVec3::new(0.24, 0., 0.))
            < 1e-9
    );
}

#[test]
fn mu13_shorter_is_fatter_longer_is_thinner_and_bulge_scales_it() {
    let (mut a, m) = arm_with_muscle();
    let rest_end = ring_radius(&shown(&a.e, m), 12, 1);
    bend(&mut a, FRAC_PI_2);
    // Shoulder to wrist is now 0.3 * sqrt(2).
    let ratio: f64 = 0.6 / (0.3 * 2f64.sqrt());
    let mesh = shown(&a.e, m);
    near(ring_radius(&mesh, 12, 6), 0.035 * ratio.sqrt());
    // The ends change less than the middle: a bulge, not a fat tube.
    let end_gain = ring_radius(&mesh, 12, 1) / rest_end;
    assert!(end_gain > 1. && end_gain < 1.1, "{end_gain}");
    // Bulge 50% is half the exponent; 0% never changes thickness.
    set(&mut a.e, m, MUSCLE_OP, json!({"bulge": 0.5}));
    near(
        ring_radius(&shown(&a.e, m), 12, 6),
        0.035 * ratio.powf(0.25),
    );
    set(&mut a.e, m, MUSCLE_OP, json!({"bulge": 0.}));
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035);
    // Longer than rest: thinner. Rest measured bent, then straightened.
    set(&mut a.e, m, MUSCLE_OP, json!({"bulge": 1.}));
    pick(&mut a.e, &[m]);
    ok(&mut a.e, "operandi.muscle.setRest");
    bend(&mut a, 0.);
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035 / ratio.sqrt());
}

#[test]
fn mu14_tension_adds_fatness_with_no_joint_moving() {
    let (mut a, m) = arm_with_muscle();
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.5}));
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035 * 1.5);
}

#[test]
fn mu12_set_rest_measures_the_length_again() {
    let (mut a, m) = arm_with_muscle();
    bend(&mut a, FRAC_PI_2);
    assert!(ring_radius(&shown(&a.e, m), 12, 6) > 0.04);
    pick(&mut a.e, &[m]);
    let steps = a.e.history.undo.len();
    ok(&mut a.e, "operandi.muscle.setRest");
    assert_eq!(a.e.history.undo.len(), steps + 1);
    near(values(&a.e, m).rest_length, 0.3 * 2f64.sqrt());
    near(ring_radius(&shown(&a.e, m), 12, 6), 0.035);
    // The Properties button writes the same value.
    let op = muscle::muscle_op(&a.e.scene, m).unwrap().0;
    bend(&mut a, 0.);
    near(
        muscle_commands::rest_length(&a.e.scene, m, op)
            .unwrap()
            .as_f64()
            .unwrap(),
        0.6,
    );
    a.e.dispatch(Command::Undo).unwrap();
    near(values(&a.e, m).rest_length, 0.6);
}

#[test]
fn mu15_no_start_or_end_or_both_in_one_place_makes_nothing_and_says_so() {
    let (mut a, m) = arm_with_muscle();
    let noted = |e: &Editor, word: &str| match &statuses(e, m)[0] {
        OpStatus::Noted(notes) => {
            assert!(
                notes[0].problem && notes[0].text.contains(word),
                "{notes:?}"
            )
        }
        other => panic!("expected a note, got {other:?}"),
    };
    set(&mut a.e, m, MUSCLE_OP, json!({"end": 0}));
    assert!(shown(&a.e, m).vertices.is_empty());
    noted(&a.e, "Pick a Start and an End");
    // A deleted item is a missing one.
    set(&mut a.e, m, MUSCLE_OP, json!({"end": 999_999}));
    assert!(shown(&a.e, m).vertices.is_empty());
    noted(&a.e, "Pick a Start and an End");
    // Both in the same place.
    let shoulder = a.shoulder;
    set(&mut a.e, m, MUSCLE_OP, json!({"end": shoulder}));
    assert!(shown(&a.e, m).vertices.is_empty());
    noted(&a.e, "same place");
}

#[test]
fn mu01_moving_the_muscle_item_leaves_the_capsule_between_its_ends() {
    let (mut a, m) = arm_with_muscle();
    a.e.scene.item_mut(m).unwrap().transform.translation = DVec3::new(1., 2., 3.);
    let s = a.e.evaluated(evaluate::Purpose::Final);
    let first = s.world_point(m, s.item(m).unwrap().mesh.open().vertices[0]);
    assert!(first.distance(DVec3::new(-0.3, 0., 0.)) < 1e-9);
}

// ------------------------------------------------------------ Muscle Push

/// The first of a [`skin_mesh`]'s loose points (after its box's eight).
const P: usize = 8;

/// A skin mesh: a box far from the arm plus loose points at `points`
/// (numbered from [`P`]), with or without a skin step; its id.
fn skin_mesh(a: &mut Arm, points: &[DVec3], bound: bool) -> u64 {
    a.e.scene.new_mesh().unwrap();
    let id = last(&a.e);
    let mut m = primitive::cube_geometry(DVec3::new(5., 5., 5.), DVec3::splat(0.1)).unwrap();
    m.vertices.extend_from_slice(points);
    let item = a.e.scene.item_mut(id).unwrap();
    item.mesh = m.into();
    if bound {
        let mut values = SkinValues::default();
        values.add(a.shoulder, "Shoulder");
        item.mesh_stack = Some(MeshStack {
            ops: vec![MeshOp {
                id: 0,
                enabled: true,
                kind: OpKind::Op {
                    type_id: skin::SKIN_OP.into(),
                    values: serde_json::to_value(values).unwrap(),
                },
                selection: None,
                selops: Vec::new(),
                falloffs: Vec::new(),
            }],
            next_id: 1,
        });
    }
    id
}

fn op_types(e: &Editor, item: u64) -> Vec<String> {
    e.scene
        .item(item)
        .unwrap()
        .mesh_stack
        .as_ref()
        .map(|s| s.ops.iter().map(|o| o.kind.type_id().to_owned()).collect())
        .unwrap_or_default()
}

#[test]
fn mu20_mu23_attach_adds_a_push_step_after_the_skin_once() {
    let (mut a, m) = arm_with_muscle();
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.04, 0.)], true);
    // A deformer added on top earlier stays on top: the push goes right
    // after the skin.
    pick(&mut a.e, &[skin_id]);
    a.e.dispatch(Command::MeshOpCreate("deform.wrap.item".into()))
        .unwrap();
    pick(&mut a.e, &[m, skin_id]);
    let steps = a.e.history.undo.len();
    ok(&mut a.e, "operandi.muscle.attach");
    assert_eq!(a.e.history.undo.len(), steps + 1);
    assert_eq!(
        op_types(&a.e, skin_id),
        vec![skin::SKIN_OP, PUSH_OP, "deform.wrap.item"]
    );
    assert_eq!(muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles, [m]);
    // Again with the same muscle: nothing happens, no undo step.
    ok(&mut a.e, "operandi.muscle.attach");
    assert_eq!(a.e.history.undo.len(), steps + 1);
    assert_eq!(muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles, [m]);
    // A second muscle extends the same step.
    pick(&mut a.e, &[a.shoulder, a.elbow]);
    ok(&mut a.e, "operandi.muscle.add");
    let second = last(&a.e);
    ok(
        &mut a.e,
        &format!("operandi.muscle.attach item:{skin_id} muscles:{second}"),
    );
    assert_eq!(
        muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles,
        [m, second]
    );
    assert_eq!(op_types(&a.e, skin_id).len(), 3);
    // Refusals: a muscle as the skin, a mesh that isn't a muscle.
    assert!(
        err(
            &mut a.e,
            &format!("operandi.muscle.attach item:{m} muscles:{second}")
        )
        .contains("is a muscle")
    );
    assert!(
        err(
            &mut a.e,
            &format!("operandi.muscle.attach item:{skin_id} muscles:{skin_id}")
        )
        .contains("isn't a muscle")
    );
    // Undo and redo.
    a.e.dispatch(Command::Undo).unwrap();
    assert_eq!(muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles, [m]);
    a.e.dispatch(Command::Redo).unwrap();
    assert_eq!(
        muscle::push_op(&a.e.scene, skin_id).unwrap().1.muscles,
        [m, second]
    );
}

#[test]
fn mu21_the_skin_is_pushed_out_by_the_gain_in_radius_fading_over_reach() {
    let (mut a, m) = arm_with_muscle();
    // Points over the middle of the bent muscle's line would move with
    // the bend; keep the arm straight and fatten with Tension instead.
    let points = [
        DVec3::new(0., 0.02, 0.),   // inside the muscle
        DVec3::new(0., 0.05, 0.),   // within Reach of its surface
        DVec3::new(0., 0.0649, 0.), // at the edge of Reach
        DVec3::new(0., 0.08, 0.),   // beyond Reach
        DVec3::new(0., 0., 0.03),   // inside, another side
    ];
    let skin_id = skin_mesh(&mut a, &points, false);
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    // At rest nothing moves.
    let rest = shown(&a.e, skin_id);
    for (i, p) in points.iter().enumerate() {
        assert!(rest.vertices[P + i].distance(*p) < 1e-12);
    }
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    let gain = 0.035 * 0.4;
    let moved = shown(&a.e, skin_id);
    // Inside: the whole gain, straight out from the centre line.
    assert!(moved.vertices[P].distance(DVec3::new(0., 0.02 + gain, 0.)) < 1e-9);
    assert!(moved.vertices[P + 4].distance(DVec3::new(0., 0., 0.03 + gain)) < 1e-9);
    // In the Reach band: part of it (half way out, a smooth step gives
    // exactly half).
    near(moved.vertices[P + 1].y - 0.05, gain * 0.5);
    // At the edge almost nothing, beyond it nothing.
    assert!(moved.vertices[P + 2].y - 0.0649 < gain * 0.001);
    assert_eq!(moved.vertices[P + 3], points[3]);
    // Strength scales it.
    set(&mut a.e, skin_id, PUSH_OP, json!({"strength": 0.5}));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02 + gain * 0.5);
    set(&mut a.e, skin_id, PUSH_OP, json!({"strength": 1.}));
    // A thinning muscle pulls the skin in by the same rule.
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": -0.2}));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02 - 0.035 * 0.2);
    // A weight map limits it to its points.
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    {
        let item = a.e.scene.item_mut(skin_id).unwrap();
        let mut mesh = item.mesh.open().clone();
        mesh.attributes
            .point_weights
            .insert("Arm".into(), [(P as u32, 0.25)].into());
        item.mesh = mesh.into();
    }
    set(&mut a.e, skin_id, PUSH_OP, json!({"weightMap": "Arm"}));
    let weighted = shown(&a.e, skin_id);
    near(weighted.vertices[P].y, 0.02 + gain * 0.25);
    assert_eq!(weighted.vertices[P + 4], points[4]);
}

#[test]
fn mu21_two_muscles_pushes_add_up() {
    let (mut a, m) = arm_with_muscle();
    pick(&mut a.e, &[a.shoulder, a.wrist]);
    ok(&mut a.e, "operandi.muscle.add");
    let second = last(&a.e);
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.02, 0.)], false);
    ok(
        &mut a.e,
        &format!("operandi.muscle.attach item:{skin_id} muscles:{m},{second}"),
    );
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    set(&mut a.e, second, MUSCLE_OP, json!({"tension": 0.2}));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02 + 0.035 * 0.6);
}

#[test]
fn mu21_push_fades_smoothly_and_never_past_reach() {
    let shape = Shape {
        a: DVec3::new(-1., 0., 0.),
        b: DVec3::new(1., 0., 0.),
        radius: 0.1,
        end_radius: 0.5,
        fat: 1.5,
    };
    let mut before = f64::MAX;
    for i in 0..=40 {
        let d = 0.05 + i as f64 * 0.005;
        let push = muscle::push(&shape, 0.1, DVec3::new(0., d, 0.)).y;
        assert!(push >= 0. && push <= before + 1e-12, "at {d}: {push}");
        before = push;
    }
    assert_eq!(
        muscle::push(&shape, 0.1, DVec3::new(0., 0.2001, 0.)),
        DVec3::ZERO
    );
    // Past the ends of the line the ends' radius counts, and they don't
    // change, so nothing moves.
    assert!(muscle::push(&shape, 0.1, DVec3::new(1.02, 0.01, 0.)).length() < 1e-12);
}

#[test]
fn mu22_nothing_is_bound_so_the_skin_mesh_can_change() {
    let (mut a, m) = arm_with_muscle();
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.02, 0.)], false);
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    set(&mut a.e, m, MUSCLE_OP, json!({"tension": 0.4}));
    // A different mesh with more points: still pushed, no rebind.
    {
        let item = a.e.scene.item_mut(skin_id).unwrap();
        let mut mesh = item.mesh.open().clone();
        mesh.vertices.push(DVec3::new(0.05, 0., -0.02));
        item.mesh = mesh.into();
    }
    let moved = shown(&a.e, skin_id);
    assert_eq!(statuses(&a.e, skin_id), vec![OpStatus::Ok]);
    assert!(moved.vertices.last().unwrap().z < -0.02 - 0.01);
    // A deleted muscle is a note, not a failure, and stops pushing.
    a.e.scene.items.retain(|i| i.id != m);
    assert!(matches!(&statuses(&a.e, skin_id)[0], OpStatus::Noted(n) if n[0].problem));
    near(shown(&a.e, skin_id).vertices[P].y, 0.02);
}

#[test]
fn mu20_the_push_works_on_the_posed_skin() {
    let (mut a, m) = arm_with_muscle();
    // A point weighted to the shoulder, sitting over the muscle.
    let skin_id = skin_mesh(&mut a, &[DVec3::new(-0.15, 0.03, 0.)], true);
    {
        let item = a.e.scene.item_mut(skin_id).unwrap();
        let mut mesh = item.mesh.open().clone();
        mesh.attributes
            .point_weights
            .insert("Shoulder".into(), [(P as u32, 1.)].into());
        item.mesh = mesh.into();
    }
    for j in [a.shoulder, a.elbow, a.wrist] {
        skin::ensure_setup_channels(&mut a.e.scene, j);
    }
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    set(&mut a.e, skin_id, PUSH_OP, json!({"reach": 0.2}));
    bend(&mut a, FRAC_PI_2);
    let p = shown(&a.e, skin_id).vertices[P];
    // The muscle's line now runs from the shoulder up to the wrist at
    // (0, 0.3, 0); the point was pushed away from that line.
    let (s, w) = (DVec3::new(-0.3, 0., 0.), DVec3::new(0., 0.3, 0.));
    let along = (w - s).normalize();
    let away = |q: DVec3| ((q - s) - along * (q - s).dot(along)).length();
    assert!(away(p) > away(DVec3::new(-0.15, 0.03, 0.)) + 1e-4);
}

// ------------------------------------------------------------ undo, files, bridge

#[test]
fn mu24_save_and_reopen_keeps_the_muscles_and_the_query_reads_them() {
    let (mut a, m) = arm_with_muscle();
    let skin_id = skin_mesh(&mut a, &[DVec3::new(0., 0.02, 0.)], false);
    pick(&mut a.e, &[m, skin_id]);
    ok(&mut a.e, "operandi.muscle.attach");
    set(
        &mut a.e,
        m,
        MUSCLE_OP,
        json!({"tension": 0.25, "jiggle": 0.5}),
    );
    bend(&mut a, FRAC_PI_2);
    let bytes = persistence::encode(&a.e.scene).unwrap();
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(persistence::encode(&back).unwrap(), bytes);
    let mut reopened = Editor::default();
    reopened.scene = back;
    assert_eq!(values(&reopened, m), values(&a.e, m));
    assert_eq!(shown(&reopened, m), shown(&a.e, m));
    assert_eq!(shown(&reopened, skin_id), shown(&a.e, skin_id));
    // The query: the muscle's values and shape now, and the skin.
    let q = query(&a.e);
    let row = &q["muscles"][0];
    assert_eq!(row["item"], m);
    near(row["length"].as_f64().unwrap(), 0.3 * 2f64.sqrt());
    near(row["values"]["restLength"].as_f64().unwrap(), 0.6);
    let fat = (0.6f64 / (0.3 * 2f64.sqrt())).sqrt() * 1.25;
    near(row["fatness"].as_f64().unwrap(), fat);
    near(row["radius"].as_f64().unwrap(), 0.035 * fat);
    assert_eq!(row["points"], 2 + 11 * 12);
    assert_eq!(q["skins"][0]["item"], skin_id);
    assert_eq!(q["skins"][0]["muscles"], json!([m]));
}

// ------------------------------------------------------------ jiggle

/// The muscle arm with the elbow keyed from straight at frame 0 to a
/// right angle at frame 4, then held: a fast bend and a hard stop.
fn snapping_arm(jiggle: f64) -> (Arm, u64) {
    let (mut a, m) = arm_with_muscle();
    let elbow = a.elbow;
    ok(
        &mut a.e,
        &format!("operandi.key.set channels:{elbow}:rot.Z"),
    );
    ok(&mut a.e, "operandi.time.set frame:4");
    let mut transform = a.e.scene.item(elbow).unwrap().transform.clone();
    transform.rotation.z = FRAC_PI_2;
    a.e.dispatch(Command::ItemTransform {
        item: elbow,
        transform,
    })
    .unwrap();
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": jiggle}));
    (a, m)
}

fn fat_at(a: &mut Arm, frame: i64) -> f64 {
    ok(&mut a.e, &format!("operandi.time.set frame:{frame}"));
    query(&a.e)["muscles"][0]["fatness"].as_f64().unwrap()
}

#[test]
fn mu30_jiggle_lags_overshoots_then_settles() {
    let (mut plain, _) = snapping_arm(0.);
    let (mut a, _) = snapping_arm(1.);
    let held = fat_at(&mut plain, 4);
    near(held, (0.6f64 / (0.3 * 2f64.sqrt())).sqrt());
    // While the arm snaps shut the fatness lags behind.
    assert!(fat_at(&mut a, 2) < fat_at(&mut plain, 2) - 1e-3);
    // After the hard stop it overshoots...
    let peak = (4..16).map(|f| fat_at(&mut a, f)).fold(0., f64::max);
    assert!(peak > held + 0.01, "peak {peak} vs {held}");
    // ...and wobbles back below before it settles.
    let dip = (4..24).map(|f| fat_at(&mut a, f)).fold(f64::MAX, f64::min);
    assert!(dip < held - 1e-3, "dip {dip} vs {held}");
    assert!((fat_at(&mut a, 60) - held).abs() < 1e-3);
    // Half the Jiggle is half the wobble.
    let (mut half, _) = snapping_arm(0.5);
    let (full, target) = (fat_at(&mut a, 7), fat_at(&mut plain, 7));
    near(fat_at(&mut half, 7), target + (full - target) * 0.5);
}

#[test]
fn mu31_a_frame_looks_the_same_however_you_get_there() {
    let (mut a, m) = snapping_arm(1.);
    // Played forward.
    let mut played = Vec::new();
    for f in 0..=12 {
        ok(&mut a.e, &format!("operandi.time.set frame:{f}"));
        played.push(shown(&a.e, m));
    }
    // Jumped to, out of order, in a fresh document from the saved file.
    let bytes = persistence::encode(&a.e.scene).unwrap();
    let mut fresh = Editor::default();
    fresh.scene = persistence::decode(&bytes).unwrap();
    for f in [12, 3, 9, 6, 7, 0] {
        ok(&mut fresh, &format!("operandi.time.set frame:{f}"));
        assert_eq!(shown(&fresh, m), played[f as usize], "frame {f}");
    }
    // Scrubbed backwards in the first document.
    for f in (0..=12).rev() {
        ok(&mut a.e, &format!("operandi.time.set frame:{f}"));
        assert_eq!(shown(&a.e, m), played[f as usize], "frame {f}");
    }
}

#[test]
fn mu32_no_animation_no_jiggle_and_no_rerun_on_time_without_it() {
    // Nothing animated: Jiggle changes nothing, wherever the arm is.
    let (mut a, m) = arm_with_muscle();
    bend(&mut a, FRAC_PI_2);
    let plain = shown(&a.e, m);
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 1.}));
    assert_eq!(shown(&a.e, m), plain);
    // Jiggle at 0: a time change doesn't run the step again.
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 0.}));
    shown(&a.e, m);
    let runs = a.e.mesh_stack.op_runs();
    ok(&mut a.e, "operandi.time.set frame:30");
    shown(&a.e, m);
    assert_eq!(a.e.mesh_stack.op_runs(), runs);
    // It only says it reads the time while Jiggle is above 0.
    let reads_time = |e: &Editor| {
        e.scene.item(m).unwrap().mesh_stack.as_ref().unwrap().ops[0]
            .kind
            .uses_time()
    };
    assert!(!reads_time(&a.e));
    set(&mut a.e, m, MUSCLE_OP, json!({"jiggle": 0.3}));
    assert!(reads_time(&a.e));
}

// ------------------------------------------------------------ Auto Rig

/// An ACS3 Biped with its skeleton built and a box bound to it.
fn bound_biped() -> (Editor, u64, u64) {
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd height:1.8");
    let root = e.scene.character_rigs().last().unwrap().root;
    ok(&mut e, "operandi.acs.build");
    e.scene.new_mesh().unwrap();
    let mesh = last(&e);
    let body =
        primitive::cube_geometry(DVec3::new(1.6, 1.8, 0.4), DVec3::new(0., 0.9, 0.)).unwrap();
    e.scene.item_mut(mesh).unwrap().mesh = body.into();
    ok(
        &mut e,
        &format!("operandi.acs.bind rig:{root} items:{mesh} type:distance"),
    );
    (e, root, mesh)
}

#[test]
fn mu40_mu41_add_arm_muscles_on_a_bound_acs3_biped() {
    let (mut e, root, mesh) = bound_biped();
    let steps = e.history.undo.len();
    let items = e.scene.items.len();
    ok(&mut e, &format!("operandi.muscle.addArmMuscles rig:{root}"));
    // One undo step.
    assert_eq!(e.history.undo.len(), steps + 1);
    // MU-41: a "Muscles" group under the rig holds the four muscles.
    let group = e
        .scene
        .items
        .iter()
        .find(|i| i.parent == Some(root) && i.name == muscle_commands::MUSCLES_GROUP)
        .expect("a Muscles group")
        .id;
    let muscles: Vec<(String, u64)> = e
        .scene
        .items
        .iter()
        .filter(|i| i.parent == Some(group))
        .map(|i| (i.name.clone(), i.id))
        .collect();
    let names: Vec<&str> = muscles.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Bicep_L", "Tricep_L", "Bicep_R", "Tricep_R"]);
    for (_, id) in &muscles {
        let item = e.scene.item(*id).unwrap();
        assert!(muscle::is_muscle(item));
        // Hidden in renders by default.
        assert!(muscle::hidden_in_render(item));
        assert!(!shown(&e, *id).vertices.is_empty());
    }
    // Attached to the bound mesh, after its skin.
    let q = query(&e);
    let skin_row = &q["skins"][0];
    assert_eq!(skin_row["item"], mesh);
    assert_eq!(skin_row["afterSkin"], true);
    assert_eq!(skin_row["muscles"].as_array().unwrap().len(), 4);
    // Mirrored left to right, bicep in front of the tricep.
    let by = |name: &str| {
        q["muscles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == name)
            .unwrap_or_else(|| panic!("no {name}"))
            .clone()
    };
    let start = |name: &str| {
        let p = &by(name)["start"];
        DVec3::new(
            p[0].as_f64().unwrap(),
            p[1].as_f64().unwrap(),
            p[2].as_f64().unwrap(),
        )
    };
    let (bl, br, tl) = (start("Bicep_L"), start("Bicep_R"), start("Tricep_L"));
    assert!(bl.distance(DVec3::new(-br.x, br.y, br.z)) < 1e-6);
    assert!(bl.x.abs() > 0.1);
    assert!(bl.z > tl.z + 0.03, "bicep {bl} in front of tricep {tl}");
    // Run again: nothing new.
    ok(&mut e, &format!("operandi.muscle.addArmMuscles rig:{root}"));
    assert_eq!(e.history.undo.len(), steps + 1);
    // Folding the elbow forward fattens the bicep and thins the tricep.
    ok(&mut e, "operandi.acs.context context:animate");
    let rig = e.scene.character_rigs().last().unwrap().clone();
    let (fore, hand) = (
        rig.joint("arm.L.forearm").unwrap(),
        rig.joint("arm.L.hand").unwrap(),
    );
    let hand_z = |e: &Editor| {
        let s = e.evaluated(evaluate::Purpose::Final);
        s.world_matrix(hand).unwrap().w_axis.z
    };
    let straight = hand_z(&e);
    // Find the turn of the forearm joint that swings the hand forward.
    let mut best = (0, 0., straight);
    for axis in 0..3 {
        for angle in [2.2, -2.2] {
            e.scene.item_mut(fore).unwrap().transform.rotation[axis] = angle;
            let z = hand_z(&e);
            if z > best.2 {
                best = (axis, angle, z);
            }
            e.scene.item_mut(fore).unwrap().transform.rotation[axis] = 0.;
        }
    }
    assert!(best.2 > straight + 0.05, "the elbow folds forward");
    e.scene.item_mut(fore).unwrap().transform.rotation[best.0] = best.1;
    let q = query(&e);
    let fat = |name: &str| {
        q["muscles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["name"] == name)
            .unwrap()["fatness"]
            .as_f64()
            .unwrap()
    };
    assert!(fat("Bicep_L") > 1.15, "bicep {}", fat("Bicep_L"));
    assert!(fat("Tricep_L") < 0.99, "tricep {}", fat("Tricep_L"));
    near(fat("Bicep_R"), 1.);
    // Undo takes the muscles, their anchors and the push step away.
    e.scene.item_mut(fore).unwrap().transform.rotation[best.0] = 0.;
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.items.len(), items);
    assert!(muscle::push_op(&e.scene, mesh).is_none());
}

#[test]
fn mu40_add_arm_muscles_needs_an_acs3_biped_with_a_skeleton() {
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd");
    assert!(err(&mut e, "operandi.muscle.addArmMuscles").contains("Build the skeleton"));
    let mut e = Editor::default();
    ok(&mut e, "operandi.acs.rigAdd preset:simpleBiped");
    ok(&mut e, "operandi.acs.build");
    assert!(err(&mut e, "operandi.muscle.addArmMuscles").contains("ACS3 Biped"));
}

#[test]
fn mu41_show_in_renders_brings_a_muscle_back() {
    let (mut a, m) = arm_with_muscle();
    assert!(muscle::hidden_in_render(a.e.scene.item(m).unwrap()));
    set(&mut a.e, m, MUSCLE_OP, json!({"render": true}));
    assert!(!muscle::hidden_in_render(a.e.scene.item(m).unwrap()));
    // An ordinary mesh never is.
    a.e.scene.new_mesh().unwrap();
    let plain = last(&a.e);
    assert!(!muscle::hidden_in_render(a.e.scene.item(plain).unwrap()));
}
