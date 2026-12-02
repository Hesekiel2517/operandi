//! Edge Bevel of one side edge of a box whose top was bevelled twice into
//! a sloped cap (Jason's report, 2026-12-02). The cap's diagonal edge into
//! the box's corner leaves the strip's end profile, so the corner point
//! stays in the cap's polygons. The strip used to stop flat at the cap's
//! bottom edge, and a flat triangle facing down filled the corner between
//! them (a dark notch). Each row's end now runs up to the corner point and
//! closes there, so the strip meets the cap with no gap.
use glam::DVec3;
use operandi_core::*;

fn polygon(vertices: Vec<u32>) -> Face {
    Face {
        vertices,
        uv: None,
        material: String::new(),
        smooth: false,
        part: None,
        material_label: None,
    }
}

/// A 1 m box whose top was bevelled twice: up 0.2 and in 0.1, then up 0.1
/// and in 0.1 more. Points 0..3 bottom, 4..7 the box's top corners, 8..11
/// and 12..15 the two cap rings.
fn capped_box() -> Mesh {
    let mut m = Mesh::default();
    let ring = |m: &mut Mesh, h: f64, z: f64| {
        for (x, y) in [(-h, -h), (h, -h), (h, h), (-h, h)] {
            m.vertices.push(DVec3::new(x, y, z));
        }
    };
    ring(&mut m, 0.5, -0.5);
    ring(&mut m, 0.5, 0.5);
    ring(&mut m, 0.4, 0.7);
    ring(&mut m, 0.3, 0.8);
    let mut faces = vec![polygon(vec![3, 2, 1, 0]), polygon(vec![12, 13, 14, 15])];
    for r in 0..3 {
        for i in 0..4 {
            let j = (i + 1) % 4;
            faces.push(polygon(vec![
                4 * r + i,
                4 * r + j,
                4 * r + 4 + j,
                4 * r + 4 + i,
            ]));
        }
    }
    m.faces = faces.into();
    m
}

fn bevel(rows: u32) -> EdgeBevelResult {
    let settings = EdgeBevelSettings {
        width: 0.1,
        rows,
        depth: 100.,
        chamfer: false,
        options: Default::default(),
    };
    edge_bevel_with(&capped_box(), &[(0, 4)], &settings, None).unwrap()
}

/// The box's top corner at the selected edge's upper end.
const CORNER: DVec3 = DVec3::new(-0.5, -0.5, 0.5);

fn index_of(m: &Mesh, q: DVec3) -> u32 {
    m.vertices
        .iter()
        .position(|p| p.distance(q) < 1e-9)
        .expect("point present") as u32
}

/// Every edge is shared by exactly two polygons, once each way: the solid
/// is closed, with no gap and no folded-over sliver.
fn assert_closed(m: &Mesh) {
    let mut uses = std::collections::BTreeMap::new();
    for f in m.faces.iter() {
        let n = f.vertices.len();
        for i in 0..n {
            *uses
                .entry((f.vertices[i], f.vertices[(i + 1) % n]))
                .or_insert(0) += 1;
        }
    }
    for (&(a, b), &n) in &uses {
        assert_eq!(n, 1, "edge {a}-{b} used {n} times one way");
        assert!(uses.contains_key(&(b, a)), "edge {a}-{b} is open");
    }
}

fn polygons_at(m: &Mesh, v: u32) -> Vec<Vec<u32>> {
    m.faces
        .iter()
        .filter(|f| f.vertices.contains(&v))
        .map(|f| f.vertices.clone())
        .collect()
}

#[test]
fn one_segment_strip_closes_into_a_point_at_the_cap() {
    let before = capped_box();
    let r = bevel(1);
    r.mesh.validate().unwrap();
    assert_closed(&r.mesh);
    // One strip and nothing else: no filler triangle at the corner.
    assert_eq!(r.mesh.faces.len(), before.faces.len() + 1);
    assert!(r.mesh.faces.iter().all(|f| f.vertices.len() >= 4));
    let v = index_of(&r.mesh, CORNER);
    let at = polygons_at(&r.mesh, v);
    // The two sloped cap polygons and the strip, which is five-sided: its
    // long sides up the box, then two short sides in to the corner.
    assert_eq!(at.len(), 3, "{at:?}");
    let strip = r.mesh.faces.last().unwrap();
    assert_eq!(strip.vertices.len(), 5);
    assert!(strip.vertices.contains(&v));
    let lowest = strip
        .vertices
        .iter()
        .map(|&i| r.mesh.vertices[i as usize].z)
        .fold(f64::MAX, f64::min);
    assert!((lowest + 0.5).abs() < 1e-9, "strip runs down to the bottom");
}

#[test]
fn two_segment_strips_both_close_at_the_corner() {
    let before = capped_box();
    let r = bevel(2);
    r.mesh.validate().unwrap();
    assert_closed(&r.mesh);
    assert_eq!(r.mesh.faces.len(), before.faces.len() + 2);
    let v = index_of(&r.mesh, CORNER);
    let strips: Vec<_> = polygons_at(&r.mesh, v)
        .into_iter()
        .filter(|f| f.len() == 5 && !f.iter().any(|&i| r.mesh.vertices[i as usize].z > 0.6))
        .collect();
    assert_eq!(strips.len(), 2, "both rows end at the corner");
    // They share the edge from the middle row line up to the corner.
    let shared: Vec<_> = strips[0].iter().filter(|i| strips[1].contains(i)).collect();
    assert_eq!(shared.len(), 3, "{strips:?}");
}

#[test]
fn chamfer_and_width_mode_stay_closed_at_the_cap() {
    for (chamfer, mode) in [(true, EdgeBevelMode::Inset), (false, EdgeBevelMode::Width)] {
        for rows in [1, 3] {
            let settings = EdgeBevelSettings {
                width: 0.1,
                rows,
                depth: 100.,
                chamfer,
                options: EdgeBevelOptions {
                    mode,
                    ..Default::default()
                },
            };
            let r = edge_bevel_with(&capped_box(), &[(0, 4)], &settings, None).unwrap();
            r.mesh.validate().unwrap();
            assert_closed(&r.mesh);
        }
    }
}

/// Square and Sharp run a row through the original edge; at the cap
/// that row ends on the kept corner. Their fill there used to be
/// degenerate, so the bevel was refused and Edge Shape snapped back to
/// Round in the panel (Jason, 2026-12-02).
#[test]
fn square_and_sharp_end_their_ridge_at_the_corner() {
    for shape in [EdgeBevelShape::Square, EdgeBevelShape::Sharp] {
        let settings = EdgeBevelSettings {
            width: 0.1,
            rows: 1,
            depth: 100.,
            chamfer: false,
            options: EdgeBevelOptions {
                shape,
                ..Default::default()
            },
        };
        let r = edge_bevel_with(&capped_box(), &[(0, 4)], &settings, None)
            .unwrap_or_else(|e| panic!("{shape:?}: {e}"));
        r.mesh.validate().unwrap();
        assert_closed(&r.mesh);
        assert_eq!(
            r.mesh.faces.len(),
            capped_box().faces.len() + 2,
            "{shape:?}"
        );
        // Both flat strips meet the corner: the ridge ends there.
        let v = index_of(&r.mesh, CORNER);
        assert_eq!(polygons_at(&r.mesh, v).len(), 4, "{shape:?}");
    }
}
