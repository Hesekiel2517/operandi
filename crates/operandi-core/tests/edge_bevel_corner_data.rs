//! Edge Bevel / Edge Chamfer on meshes with corner weights, colors, typed
//! maps and polygon sets (tester's report, 2026-11-29: Edge Bevel refused
//! a mesh with such data and did nothing). Generated geometry only.
use glam::{DVec3, DVec4};
use operandi_core::*;
use std::collections::BTreeSet;

fn cube() -> Mesh {
    primitive::segmented_cube(DVec3::ZERO, DVec3::splat(1.), [3, 3, 3]).unwrap()
}

/// A weight that changes evenly across space, so a point placed along an
/// edge or inside a flat polygon must get exactly its own value.
fn linear(p: DVec3) -> f64 {
    0.3 + 0.5 * p.x - 0.25 * p.y + 0.125 * p.z
}

fn color(p: DVec3) -> DVec4 {
    DVec4::new(p.x + 0.5, p.y + 0.5, p.z + 0.5, 1.)
}

/// An edge of the cube's top centre polygon, and a run of three edges
/// around the top face's border (they meet at corners).
fn some_edges(m: &Mesh) -> Vec<Vec<(u32, u32)>> {
    let p = |v: u32| m.vertices[v as usize];
    let mut top_centre = None;
    let mut rim = BTreeSet::new();
    for f in &m.faces {
        let n = f.vertices.len();
        for i in 0..n {
            let (a, b) = (f.vertices[i], f.vertices[(i + 1) % n]);
            let (pa, pb) = (p(a), p(b));
            if pa.y > 0.49 && pb.y > 0.49 && pa.x.abs() < 0.2 && pb.x.abs() < 0.2 {
                top_centre.get_or_insert((a.min(b), a.max(b)));
            }
            if pa.y > 0.49 && pb.y > 0.49 && pa.z > 0.49 && pb.z > 0.49 {
                rim.insert((a.min(b), a.max(b)));
            }
            if pa.y > 0.49 && pb.y > 0.49 && pa.x > 0.49 && pb.x > 0.49 {
                rim.insert((a.min(b), a.max(b)));
            }
        }
    }
    vec![vec![top_centre.unwrap()], rim.into_iter().collect()]
}

fn settings(chamfer: bool, rows: u32) -> EdgeBevelSettings {
    EdgeBevelSettings {
        width: 0.1,
        rows,
        depth: 100.,
        chamfer,
        options: Default::default(),
    }
}

fn each_case(mut check: impl FnMut(&Mesh, &EdgeBevelSettings, &[(u32, u32)], &str)) {
    let m = cube();
    for edges in some_edges(&m) {
        for chamfer in [false, true] {
            let s = settings(chamfer, 1);
            check(
                &m,
                &s,
                &edges,
                &format!("chamfer {chamfer}, {} edges", edges.len()),
            );
        }
    }
}

#[test]
fn corner_weights_follow_flat_bevels_exactly() {
    each_case(|m, s, edges, case| {
        let mut m = m.clone();
        let rows = m
            .faces
            .iter()
            .map(|f| {
                f.vertices
                    .iter()
                    .map(|&v| Some(linear(m.vertices[v as usize])))
                    .collect()
            })
            .collect();
        m.attributes.corner_weights.insert("w".into(), rows);
        let out = edge_bevel_with(&m, edges, s, None).unwrap().mesh;
        out.validate().unwrap();
        assert!(out.faces.len() > m.faces.len(), "{case}: nothing bevelled");
        let rows = &out.attributes.corner_weights["w"];
        assert_eq!(rows.len(), out.faces.len(), "{case}");
        for (f, row) in out.faces.iter().zip(rows) {
            assert_eq!(row.len(), f.vertices.len(), "{case}");
            for (&v, w) in f.vertices.iter().zip(row) {
                let want = linear(out.vertices[v as usize]);
                let got = w.unwrap_or_else(|| panic!("{case}: corner lost its weight"));
                assert!((got - want).abs() < 1e-9, "{case}: {got} vs {want}");
            }
        }
    });
}

#[test]
fn corner_colors_follow_flat_bevels_exactly() {
    each_case(|m, s, edges, case| {
        let mut m = m.clone();
        let rows = m
            .faces
            .iter()
            .map(|f| {
                f.vertices
                    .iter()
                    .map(|&v| Some(color(m.vertices[v as usize])))
                    .collect()
            })
            .collect();
        m.attributes.corner_colors.insert("c".into(), rows);
        let out = edge_bevel_with(&m, edges, s, None).unwrap().mesh;
        let rows = &out.attributes.corner_colors["c"];
        for (f, row) in out.faces.iter().zip(rows) {
            for (&v, c) in f.vertices.iter().zip(row) {
                let want = color(out.vertices[v as usize]);
                assert!(c.unwrap().distance(want) < 1e-9, "{case}");
            }
        }
    });
}

#[test]
fn typed_map_corners_follow_too() {
    each_case(|m, s, edges, case| {
        let mut m = m.clone();
        let corners = m
            .faces
            .iter()
            .map(|f| {
                f.vertices
                    .iter()
                    .map(|&v| Some(m.vertices[v as usize].to_array().to_vec()))
                    .collect()
            })
            .collect();
        m.attributes.typed_maps.insert(
            "t".into(),
            TypedMap {
                kind: "vector3".into(),
                dimension: 3,
                zero_default: false,
                points: Default::default(),
                corners,
            },
        );
        let out = edge_bevel_with(&m, edges, s, None).unwrap().mesh;
        let map = &out.attributes.typed_maps["t"];
        assert_eq!(map.corners.len(), out.faces.len(), "{case}");
        for (f, row) in out.faces.iter().zip(&map.corners) {
            for (&v, value) in f.vertices.iter().zip(row) {
                let got = DVec3::from_slice(value.as_ref().unwrap());
                assert!(got.distance(out.vertices[v as usize]) < 1e-9, "{case}");
            }
        }
    });
}

#[test]
fn rounded_rows_and_corners_get_values_between_their_neighbours() {
    let m = cube();
    let edges = some_edges(&m).pop().unwrap();
    let mut m = m;
    let rows = m
        .faces
        .iter()
        .map(|f| {
            f.vertices
                .iter()
                .map(|&v| Some(linear(m.vertices[v as usize])))
                .collect()
        })
        .collect();
    m.attributes.corner_weights.insert("w".into(), rows);
    let (lo, hi) = m
        .vertices
        .iter()
        .map(|&p| linear(p))
        .fold((f64::MAX, f64::MIN), |(a, b), w| (a.min(w), b.max(w)));
    for rows in [2, 4] {
        let out = edge_bevel_with(&m, &edges, &settings(false, rows), None)
            .unwrap()
            .mesh;
        for row in &out.attributes.corner_weights["w"] {
            for w in row {
                let w = w.expect("every corner keeps a weight");
                assert!((lo - 1e-9..=hi + 1e-9).contains(&w), "{w}");
            }
        }
    }
}

#[test]
fn sparse_corner_values_stay_sparse() {
    // Only one polygon far from the bevel has corner values of its own (a
    // seam in the map); everything else uses point values.
    let m = cube();
    let edges = some_edges(&m).remove(0);
    let far = m
        .faces
        .iter()
        .position(|f| f.vertices.iter().all(|&v| m.vertices[v as usize].y < -0.49))
        .unwrap();
    let mut m = m;
    let mut rows: Vec<Vec<Option<f64>>> = m
        .faces
        .iter()
        .map(|f| vec![None; f.vertices.len()])
        .collect();
    rows[far] = vec![Some(1.); rows[far].len()];
    m.attributes.corner_weights.insert("w".into(), rows.clone());
    let out = edge_bevel_with(&m, &edges, &settings(false, 1), None)
        .unwrap()
        .mesh;
    let out_rows = &out.attributes.corner_weights["w"];
    assert_eq!(out_rows[far], rows[far]);
    let assigned = out_rows.iter().flatten().filter(|w| w.is_some()).count();
    assert_eq!(assigned, rows[far].len());
}

#[test]
fn new_polygons_join_their_neighbours_sets() {
    each_case(|m, s, edges, case| {
        let mut m = m.clone();
        let all: BTreeSet<u32> = (0..m.faces.len() as u32).collect();
        let one: BTreeSet<u32> = [0].into();
        m.attributes.polygon_sets.insert("all".into(), all);
        m.attributes.polygon_sets.insert("one".into(), one.clone());
        let out = edge_bevel_with(&m, edges, s, None).unwrap().mesh;
        let sets = &out.attributes.polygon_sets;
        assert_eq!(sets["all"].len(), out.faces.len(), "{case}");
        assert!(sets["one"].contains(&0), "{case}");
        assert!(
            sets["one"].iter().all(|&f| (f as usize) < out.faces.len()),
            "{case}"
        );
    });
}

#[test]
fn support_edges_and_auto_weld_carry_the_data_too() {
    let m = cube();
    let edges = some_edges(&m).pop().unwrap();
    let mut m = m;
    let rows = m
        .faces
        .iter()
        .map(|f| {
            f.vertices
                .iter()
                .map(|&v| Some(linear(m.vertices[v as usize])))
                .collect()
        })
        .collect();
    m.attributes.corner_weights.insert("w".into(), rows);
    m.attributes
        .polygon_sets
        .insert("all".into(), (0..m.faces.len() as u32).collect());
    let mut s = settings(false, 1);
    s.options.support = 0.05;
    s.options.auto_weld = true;
    let out = edge_bevel_with(&m, &edges, &s, None).unwrap().mesh;
    out.validate().unwrap();
    assert_eq!(out.attributes.polygon_sets["all"].len(), out.faces.len());
    // The support rows' points inside polygons are blends (the slice
    // engine's rule), so only the range is checked.
    let (lo, hi) = m
        .vertices
        .iter()
        .map(|&p| linear(p))
        .fold((f64::MAX, f64::MIN), |(a, b), w| (a.min(w), b.max(w)));
    for row in &out.attributes.corner_weights["w"] {
        for w in row {
            assert!((lo - 1e-9..=hi + 1e-9).contains(&w.unwrap()));
        }
    }
}

#[test]
fn legacy_polygon_uvs_are_still_refused() {
    let m = cube();
    let edges = some_edges(&m).remove(0);
    let mut m = m;
    m.faces[0].uv = Some(vec![glam::DVec2::ZERO; m.faces[0].vertices.len()]);
    let err = edge_bevel_with(&m, &edges, &settings(false, 1), None).unwrap_err();
    assert!(err.contains("legacy per-polygon UVs"), "{err}");
}

#[test]
fn new_points_get_point_map_values() {
    each_case(|m, s, edges, case| {
        let mut m = m.clone();
        let n = m.vertices.len() as u32;
        let at = |v: u32| m.vertices[v as usize];
        let weights = (0..n).map(|v| (v, linear(at(v)))).collect();
        let morphs = (0..n).map(|v| (v, at(v) * 0.5)).collect();
        let colors = (0..n).map(|v| (v, color(at(v)))).collect();
        m.attributes.point_weights.insert("w".into(), weights);
        m.attributes.relative_morphs.insert("m".into(), morphs);
        m.attributes.point_colors.insert("c".into(), colors);
        let out = edge_bevel_with(&m, edges, s, None).unwrap().mesh;
        let a = &out.attributes;
        for (v, &p) in out.vertices.iter().enumerate() {
            let v = v as u32;
            let w = a.point_weights["w"]
                .get(&v)
                .unwrap_or_else(|| panic!("{case}: no weight"));
            assert!((w - linear(p)).abs() < 1e-9, "{case}");
            assert!(
                a.relative_morphs["m"][&v].distance(p * 0.5) < 1e-9,
                "{case}"
            );
            assert!(a.point_colors["c"][&v].distance(color(p)) < 1e-9, "{case}");
        }
    });
}
