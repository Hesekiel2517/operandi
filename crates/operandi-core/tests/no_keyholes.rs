//! No keyhole polygons (rule, Jason 2026-11-29; docs/ARCHITECTURE.md): no
//! command makes a polygon that repeats a point, and a file polygon that
//! fakes a hole with a doubled bridge edge comes in as ordinary polygons.
use glam::DVec3;
use operandi_core::*;
use serde_json::Map;
use std::collections::BTreeSet;

/// The 4 × 4 points of a 3 × 3 grid of unit squares in XY.
fn grid_points() -> Vec<DVec3> {
    (0..16)
        .map(|i| DVec3::new((i % 4) as f64, (i / 4) as f64, 0.))
        .collect()
}

/// The 3 × 3 grid minus its middle square as one keyhole polygon, bridge
/// 10-14 (point (x, y) is y * 4 + x).
const KEYHOLE: [u32; 18] = [0, 1, 2, 3, 7, 11, 15, 14, 10, 6, 5, 9, 10, 14, 13, 12, 8, 4];

fn face(vertices: Vec<u32>) -> Face {
    Face {
        vertices,
        uv: None,
        material: "Default".into(),
        smooth: false,
        part: None,
        material_label: None,
    }
}

fn area2(m: &Mesh, f: usize) -> f64 {
    let v = &m.faces[f].vertices;
    (0..v.len())
        .map(|i| {
            let (a, b) = (
                m.vertices[v[i] as usize],
                m.vertices[v[(i + 1) % v.len()] as usize],
            );
            a.x * b.y - b.x * a.y
        })
        .sum()
}

/// Every polygon is ordinary, faces +Z, and together they cover `area`
/// (twice the area).
fn ordinary(m: &Mesh, area: f64) {
    m.validate().unwrap();
    let mut total = 0.;
    for f in 0..m.faces.len() {
        let v = &m.faces[f].vertices;
        assert_eq!(
            v.iter().collect::<BTreeSet<_>>().len(),
            v.len(),
            "polygon {f} repeats a point: {v:?}"
        );
        assert!(area2(m, f) > 0., "polygon {f} faces away");
        assert!(!m.attributes.degenerate_faces.contains(&(f as u32)));
        m.surface_triangles(f).unwrap();
        total += area2(m, f);
    }
    assert!(
        (total - area).abs() < 1e-9,
        "covered {total}, expected {area}"
    );
}

#[test]
fn a_keyhole_splits_into_two_ordinary_polygons() {
    let mesh = Mesh {
        vertices: grid_points(),
        faces: vec![face(KEYHOLE.to_vec())].into(),
        ..Default::default()
    };
    let (out, report) = split_keyholes(&mesh).unwrap();
    assert_eq!(report.split, 1);
    assert_eq!(report.triangulated + report.dropped, 0);
    assert_eq!(out.faces.len(), 2);
    ordinary(&out, 16.);
}

#[test]
fn ordinary_polygons_are_left_alone() {
    let mesh = Mesh {
        vertices: grid_points(),
        faces: vec![face(vec![0, 1, 5, 4]), face(vec![1, 2, 6, 5])].into(),
        ..Default::default()
    };
    let (out, report) = split_keyholes(&mesh).unwrap();
    assert!(!report.any());
    assert_eq!(out, mesh);
}

#[test]
fn a_keyhole_keeps_its_corner_uvs_and_neighbours() {
    // The keyhole plus an ordinary square beside it; UVs are the XY
    // positions, so every new corner must carry its own point's UV.
    let mut points = grid_points();
    points.extend([DVec3::new(4., 0., 0.), DVec3::new(4., 1., 0.)]);
    let mut mesh = Mesh {
        vertices: points,
        faces: vec![face(KEYHOLE.to_vec()), face(vec![3, 16, 17, 7])].into(),
        ..Default::default()
    };
    let uv = |m: &Mesh| -> Vec<Vec<Option<glam::DVec2>>> {
        m.faces
            .iter()
            .map(|f| {
                f.vertices
                    .iter()
                    .map(|&v| Some(m.vertices[v as usize].truncate()))
                    .collect()
            })
            .collect()
    };
    let rows = uv(&mesh);
    mesh.uv_maps.insert("Texture".into(), rows);
    let (out, _) = split_keyholes(&mesh).unwrap();
    assert_eq!(out.faces.len(), 3);
    assert_eq!(out.faces[2].vertices, vec![3, 16, 17, 7]);
    assert_eq!(out.uv_maps["Texture"], uv(&out));
}

#[test]
fn an_obj_keyhole_imports_as_ordinary_polygons() {
    let dir = std::env::temp_dir().join(format!("keyhole-obj-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("ring.obj");
    let mut text = String::new();
    for p in grid_points() {
        text += &format!("v {} {} {}\n", p.x, p.y, p.z);
    }
    text += "f";
    for v in KEYHOLE {
        text += &format!(" {}", v + 1);
    }
    text += "\n";
    std::fs::write(&path, text).unwrap();
    let imported = interchange::import(&path).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    let mesh = &imported
        .scene
        .items
        .iter()
        .find(|i| !i.mesh.faces.is_empty())
        .unwrap()
        .mesh;
    assert_eq!(mesh.faces.len(), 2);
    ordinary(mesh, 16.);
    assert!(
        imported.notes.iter().any(|n| n.contains("keyholes")),
        "{:?}",
        imported.notes
    );
}

/// The 3 × 3 grid minus its middle square, as eight quads.
fn ring() -> Mesh {
    let p = |x: u32, y: u32| y * 4 + x;
    let mut faces = Vec::new();
    for y in 0..3 {
        for x in 0..3 {
            if (x, y) != (1, 1) {
                faces.push(face(vec![
                    p(x, y),
                    p(x + 1, y),
                    p(x + 1, y + 1),
                    p(x, y + 1),
                ]));
            }
        }
    }
    Mesh {
        vertices: grid_points(),
        faces: faces.into(),
        ..Default::default()
    }
}

/// The rule's check: every command, in every component mode, on a ring
/// with everything selected, leaves no polygon that repeats a point.
#[test]
fn no_command_makes_a_keyhole() {
    let mut base = Editor::default();
    base.scene.new_mesh().unwrap();
    base.scene.active_mut().unwrap().mesh = ring().into();
    base.synchronize_identities().unwrap();
    let mut keyholes = Vec::new();
    for entry in command_registry::COMMANDS {
        if !entry.flags.headless || entry.name.starts_with("scene.") {
            continue;
        }
        for mode in [Mode::Vertex, Mode::Edge, Mode::Polygon] {
            let mut e = base.clone();
            e.scene.selection.mode = mode;
            e.dispatch(Command::Selection(SelectionOperation::All))
                .unwrap();
            let name = entry.name;
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = command_exec::run(&mut e, name, &Map::new());
            }));
            if ran.is_err() {
                continue;
            }
            for item in &e.scene.items {
                let m = &item.mesh;
                if (0..m.faces.len()).any(|f| !m.is_polyline(f) && repeats_a_point(&m.faces[f])) {
                    keyholes.push(format!("{name} in {mode:?}"));
                }
            }
        }
    }
    assert!(keyholes.is_empty(), "made a keyhole: {keyholes:?}");
}

#[test]
fn an_lxo_keyhole_imports_as_ordinary_polygons() {
    // Write the keyhole with stand-in points 16 and 17 at points 10 and
    // 14, then point its corners back at 10 and 14 in the file.
    let mut points = grid_points();
    points.extend([points[10], points[14]]);
    let mut corners = KEYHOLE.to_vec();
    corners[12] = 16;
    corners[13] = 17;
    let mut scene = Scene::default();
    scene.new_mesh().unwrap();
    scene.active_mut().unwrap().mesh = Mesh {
        vertices: points,
        faces: vec![face(corners)].into(),
        ..Default::default()
    }
    .into();
    let mut bytes = lxo::export::write(&scene, &mut Vec::new()).unwrap();
    let at = bytes.windows(4).position(|w| w == b"POLS").unwrap();
    let len = u32::from_be_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
    // Type, corner count, then two-byte point indices.
    let mut i = at + 8 + 4 + 2;
    while i + 2 <= at + 8 + len {
        let v = u16::from_be_bytes([bytes[i], bytes[i + 1]]);
        let to: u16 = match v {
            16 => 10,
            17 => 14,
            v => v,
        };
        bytes[i..i + 2].copy_from_slice(&to.to_be_bytes());
        i += 2;
    }
    let mut go = |_: &str| true;
    let c = lxo::parse(&bytes, &mut lxo::Control::new(&mut go)).unwrap();
    let mesh = &c
        .scene
        .items
        .iter()
        .find(|i| !i.mesh.faces.is_empty())
        .unwrap()
        .mesh;
    assert_eq!(mesh.faces.len(), 2);
    assert!(mesh.faces.iter().all(|f| !repeats_a_point(f)));
    let summary = c.report.summary();
    assert!(summary.contains("keyholes"), "{summary}");
}
