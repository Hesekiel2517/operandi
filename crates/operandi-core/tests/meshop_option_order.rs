//! Mesh Stack choice lists in the reference's order (MPA-04): Edge Slide
//! Interpolation, UV Relax Mode, UV Unwrap and Relax's Relax Mode and UV
//! Fit's Fit. Files store a choice by position, so each list's order, its
//! default and what a saved position means after save/reopen are checked.
use crate::mesh_stack_tools::{add, cube, direct, ok, only, with_base};
use glam::DVec3;
use operandi_core::meshop_types::{FieldKind, op_def};
use operandi_core::uv_relax::{RelaxMode, RelaxOptions};
use operandi_core::{Command, Editor, Mesh};
use serde_json::{Value, json};

/// The labels of op `type_id`'s choice `key`, in saved-position order.
fn choices(type_id: &str, key: &str) -> Vec<String> {
    let def = op_def(type_id).unwrap();
    let field = def.fields().iter().find(|f| &*f.key == key).unwrap();
    match &field.kind {
        FieldKind::Choice(names) => names.iter().map(|n| n.to_string()).collect(),
        k => panic!("{key} is {k:?}"),
    }
}
fn default_of(type_id: &str, key: &str) -> Value {
    op_def(type_id).unwrap().defaults()[key].clone()
}

/// Saves and reopens `e`'s scene: the reopened scene matches, the first
/// op of item `id` saved `key` as `position`, and the reopened stack gives
/// the same mesh.
fn round_trip(e: &Editor, id: u64, key: &str, position: u64) {
    let bytes = operandi_core::persistence::encode(&e.scene).unwrap();
    let doc: Value = serde_json::from_slice(&bytes).unwrap();
    let values = &doc["scene"]["items"][0]["mesh_ops"]["ops"][0]["values"];
    assert_eq!(values[key], json!(position), "{values}");
    let back = operandi_core::persistence::decode(&bytes).unwrap();
    assert_eq!(back, e.scene);
    let theirs = operandi_core::mesh_stack::Runtime::default()
        .current(&back, back.item(id).unwrap())
        .unwrap();
    assert_eq!(*theirs.mesh, ok(e, id));
}

#[test]
fn edge_slide_interpolation_is_distance_then_percent() {
    let t = "edge.slide.item";
    assert_eq!(choices(t, "interpolation"), ["Distance", "Percent"]);
    assert_eq!(default_of(t, "interpolation"), json!(1), "Percent");

    // A box two cells long in X; slide its middle loop (x = 0) by distance.
    let base = operandi_core::segmented_cube(DVec3::ZERO, DVec3::ONE, [2, 1, 1]).unwrap();
    let middle: Vec<String> = base
        .edges()
        .iter()
        .enumerate()
        .filter(|(_, (a, b))| {
            base.vertices[*a as usize].x.abs() < 1e-9 && base.vertices[*b as usize].x.abs() < 1e-9
        })
        .map(|(i, _)| i.to_string())
        .collect();
    let (mut e, id) = with_base(base.clone());
    let op = add(
        &mut e,
        id,
        t,
        json!({ "interpolation": 0, "dist": 0.1, "percent": 0.25 }),
    );
    only(&mut e, op, &middle.join(","));
    let xs: Vec<f64> = ok(&e, id).vertices.iter().map(|p| p.x).collect();
    assert!(xs.iter().any(|x| (x.abs() - 0.1).abs() < 1e-9), "{xs:?}");
    round_trip(&e, id, "interpolation", 0);
}

/// A cube with a planar Texture map, from the op itself.
fn mapped_cube() -> Mesh {
    let (mut e, id) = with_base(cube());
    add(&mut e, id, "uv.create.item", json!({}));
    ok(&e, id)
}

#[test]
fn uv_relax_mode_puts_adaptive_before_angle_based() {
    let t = "uv.relax.item";
    assert_eq!(
        choices(t, "mode"),
        ["Spring", "Conformal", "Adaptive", "Angle Based"]
    );
    assert_eq!(default_of(t, "mode"), json!(1), "Conformal");

    let base = mapped_cube();
    let all: Vec<u32> = (0..base.faces.len() as u32).collect();
    for (position, mode) in [(2, RelaxMode::Adaptive), (3, RelaxMode::AngleBased)] {
        let (mut e, id) = with_base(base.clone());
        add(&mut e, id, t, json!({ "mode": position, "iter": 5 }));
        let expected = direct(
            base.clone(),
            &all,
            Command::UvRelax(RelaxOptions {
                uv_map: Some("Texture".into()),
                mode,
                iterations: 5,
                ..Default::default()
            }),
        );
        assert_eq!(
            ok(&e, id).uv_maps["Texture"],
            expected.uv_maps["Texture"],
            "position {position} is {mode:?}"
        );
        round_trip(&e, id, "mode", position);
    }
}

#[test]
fn uv_unwrap_and_relax_mode_matches_uv_relax_and_starts_at_adaptive() {
    let t = "uv.pelt.item";
    assert_eq!(choices(t, "relaxmode"), choices("uv.relax.item", "mode"));
    assert_eq!(default_of(t, "relaxmode"), json!(2), "Adaptive");

    let (mut e, id) = with_base(cube());
    add(
        &mut e,
        id,
        t,
        json!({ "iter": 10, "relaxiter": 5, "relaxmode": 3 }),
    );
    ok(&e, id);
    round_trip(&e, id, "relaxmode", 3);
}

/// A 2 × 2 grid of quads with one UV island, small in the tile.
fn uv_grid() -> Mesh {
    let mut m = Mesh::default();
    for j in 0..=2 {
        for i in 0..=2 {
            m.vertices.push(DVec3::new(i as f64, 0., j as f64));
        }
    }
    let at = |i: u32, j: u32| j * 3 + i;
    let mut uv = Vec::new();
    for j in 0..2 {
        for i in 0..2 {
            let f = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            m.faces.push(operandi_core::Face {
                vertices: f.to_vec(),
                uv: None,
                material: "M".into(),
                smooth: false,
                part: None,
                material_label: None,
            });
            uv.push(
                f.iter()
                    .map(|&p| {
                        let v = m.vertices[p as usize];
                        Some(glam::DVec2::new(v.x * 0.1, v.z * 0.1))
                    })
                    .collect(),
            );
        }
    }
    m.uv_maps.insert("Texture".into(), uv);
    m.validate().unwrap();
    m
}

#[test]
fn uv_fit_is_entire_polygon_island() {
    let t = "uvfit.meshop.item";
    assert_eq!(choices(t, "sepa"), ["Entire", "Polygon", "Island"]);
    assert_eq!(default_of(t, "sepa"), json!(0), "Entire");

    // Position 1 fits each polygon on its own: every polygon fills the
    // tile. Island (2) and Entire keep the one island whole.
    let (mut e, id) = with_base(uv_grid());
    add(&mut e, id, t, json!({ "sepa": 1, "keep": false }));
    for row in &ok(&e, id).uv_maps["Texture"] {
        let (lo, hi) = row.iter().fold(
            (glam::DVec2::splat(f64::MAX), glam::DVec2::splat(f64::MIN)),
            |(lo, hi), c| (lo.min(c.unwrap()), hi.max(c.unwrap())),
        );
        assert!(lo.abs().max_element() < 1e-9 && (hi - 1.).abs().max_element() < 1e-9);
    }
    round_trip(&e, id, "sepa", 1);

    let (mut e, id) = with_base(uv_grid());
    add(&mut e, id, t, json!({ "sepa": 2, "keep": false }));
    let rows = &ok(&e, id).uv_maps["Texture"];
    let hi = rows
        .iter()
        .flatten()
        .fold(glam::DVec2::splat(f64::MIN), |a, c| a.max(c.unwrap()));
    assert!((hi - 1.).abs().max_element() < 1e-9, "{hi}");
    assert!(
        rows[0]
            .iter()
            .all(|c| c.unwrap().max_element() < 0.5 + 1e-9),
        "one island, not each polygon: {rows:?}"
    );
    round_trip(&e, id, "sepa", 2);
}
