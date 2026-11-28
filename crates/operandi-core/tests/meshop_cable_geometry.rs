//! Cable Geometry as a Mesh Stack op (`cable.geometry`, from qkCableKit).
use crate::mesh_stack_tools::{add, ok, with_base};
use glam::DVec3;
use operandi_core::*;
use serde_json::json;

/// A mesh holding one line element per point list.
fn lines(paths: &[&[DVec3]], kind: CurveKind) -> Mesh {
    let mut m = Mesh::default();
    for pts in paths {
        let first = m.vertices.len() as u32;
        m.vertices.extend_from_slice(pts);
        let ids: Vec<u32> = (first..m.vertices.len() as u32).collect();
        let f = m.faces.len();
        m = curve_commands::make_curve(&m, &ids, false).unwrap().0;
        m.attributes.representations[f] = PolygonRepresentation::Polyline {
            closed: false,
            curve: kind,
        };
    }
    m
}

fn straight(n: usize, length: f64) -> Vec<DVec3> {
    (0..n)
        .map(|i| DVec3::new(0., 0., length * i as f64 / (n - 1) as f64))
        .collect()
}

/// The largest distance of a point from the Z axis.
fn reach(m: &Mesh) -> f64 {
    m.vertices
        .iter()
        .map(|p| DVec3::new(p.x, p.y, 0.).length())
        .fold(0., f64::max)
}

#[test]
fn cable_geometry_turns_a_polyline_into_a_closed_tube() {
    let (mut e, id) = with_base(lines(&[&straight(5, 0.1)], CurveKind::Line));
    add(&mut e, id, "cable.geometry", json!({ "stripEnds": 0 }));
    let m = ok(&e, id);
    assert!(!m.has_polylines(), "the drawn path goes");
    assert!(m.faces.len() > 12 * 4);
    // 3 mm by default, a little over for the area-true faceting.
    assert!((0.003..0.0032).contains(&reach(&m)), "{}", reach(&m));
    // Every edge is shared by exactly two polygons: closed.
    let mut uses = std::collections::BTreeMap::new();
    for f in m.faces.iter() {
        for k in 0..f.vertices.len() {
            let (a, b) = (f.vertices[k], f.vertices[(k + 1) % f.vertices.len()]);
            *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    assert!(uses.values().all(|&n| n == 2));
}

#[test]
fn cable_geometry_keeps_curves_and_reads_the_radius_map() {
    let mut base = lines(&[&straight(5, 0.1)], CurveKind::Line);
    let map: std::collections::BTreeMap<u32, f64> = (0..5).map(|v| (v, 1.5)).collect();
    base.attributes
        .point_weights
        .insert("cable_radius".into(), map);
    let (mut e, id) = with_base(base);
    add(
        &mut e,
        id,
        "cable.geometry",
        json!({ "keepCurves": true, "stripEnds": 0 }),
    );
    let m = ok(&e, id);
    assert!(m.is_polyline(0), "Keep Curves keeps the path");
    assert!((0.0015..0.0016).contains(&reach(&m)), "{}", reach(&m));
}

#[test]
fn cable_geometry_follows_a_drawn_curve_to_its_end_points() {
    let pts = [
        DVec3::ZERO,
        DVec3::new(0.03, 0., 0.04),
        DVec3::new(0.07, 0., 0.04),
        DVec3::new(0.1, 0., 0.),
    ];
    let (mut e, id) = with_base(lines(&[&pts], CurveKind::BSpline));
    add(
        &mut e,
        id,
        "cable.geometry",
        json!({ "stripEnds": 0, "edgeWidth": 0 }),
    );
    let m = ok(&e, id);
    // Open caps' centres sit on the end control points.
    let near = |q: DVec3| m.vertices.iter().any(|p| (*p - q).length() < 1e-9);
    assert!(near(pts[0]) && near(pts[3]));
}

#[test]
fn cable_geometry_builds_a_sheath_with_wires_from_wire_radius() {
    let end = DVec3::new(0., 0., 0.1);
    let wire = |x: f64| {
        [
            end,
            end + DVec3::new(x * 0.5, 0., 0.03),
            end + DVec3::new(x, 0., 0.06),
        ]
    };
    let (a, b) = (wire(0.02), wire(-0.02));
    let base = lines(&[&straight(5, 0.1), &a, &b], CurveKind::Line);
    let (mut e, id) = with_base(base);
    add(
        &mut e,
        id,
        "cable.geometry",
        json!({ "wireRadius": 0.001, "stripEnds": 1, "subdivide": 4 }),
    );
    let m = ok(&e, id);
    let mats: std::collections::BTreeSet<&str> =
        m.faces.iter().map(|f| f.material.as_str()).collect();
    assert!(mats.contains("Default Core 1"), "{mats:?}");
    assert!(mats.contains("Default Core 2"));
    assert!(mats.contains("Copper"), "the wires' free ends are stripped");
}

#[test]
fn cable_geometry_writes_subdivision_polygons() {
    let (mut e, id) = with_base(lines(&[&straight(5, 0.1)], CurveKind::Line));
    add(
        &mut e,
        id,
        "cable.geometry",
        json!({ "output": 2, "stripEnds": 0 }),
    );
    let m = ok(&e, id);
    assert!(
        (0..m.faces.len())
            .all(|f| m.attributes.representations.get(f)
                == Some(&PolygonRepresentation::CatmullClark))
    );
}

#[test]
fn cable_geometry_profiles_and_reopens() {
    let (mut e, id) = with_base(lines(&[&straight(5, 0.1)], CurveKind::Line));
    add(
        &mut e,
        id,
        "cable.geometry",
        json!({ "profile": 1, "profileAspect": 2.0, "stripEnds": 0 }),
    );
    let m = ok(&e, id);
    assert!(
        m.faces.iter().any(|f| f.vertices.len() == 3),
        "caps of triangles"
    );
    let xs = m.vertices.iter().map(|p| p.x.abs()).fold(0., f64::max);
    let ys = m.vertices.iter().map(|p| p.y.abs()).fold(0., f64::max);
    assert!(xs > 1.8 * ys, "twice as wide as high: {xs} {ys}");
    let back = persistence::decode(&persistence::encode(&e.scene).unwrap()).unwrap();
    let stack = |s: &Scene| s.item(id).unwrap().mesh_stack.clone().unwrap();
    assert_eq!(stack(&back).ops.len(), 1);
    assert_eq!(stack(&back).ops[0].kind, stack(&e.scene).ops[0].kind);
}

#[test]
fn cable_geometry_with_no_curves_passes_the_mesh_through() {
    let (mut e, id) = with_base(Mesh::default());
    add(&mut e, id, "cable.geometry", json!({}));
    assert!(ok(&e, id).faces.is_empty());
}
