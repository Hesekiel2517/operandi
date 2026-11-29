//! Performance snapshot scenes (Jason, 2026-11-12): procedurally generated
//! test scenes for the viewport and editing targets, written as .opscene
//! files, with their save and reopen times.
//!
//! Opt-in, release mode only:
//! `OPERANDI_PERF_DIR=<folder> cargo test --release -p operandi-core --test all perf_snapshot:: -- --ignored --nocapture`
//! `OPERANDI_PERF_ONLY=sub10m,objects10k` limits which scenes are made.
use glam::DVec3;
use operandi_core::{
    Face, Mesh, RadialParameters, Scene, globe_geometry, persistence, subdivision,
};
use std::path::PathBuf;
use std::time::Instant;

/// One mesh item: a sphere of `sides` × `segments` polygons, made
/// Catmull-Clark (default display level 2) when `subdivided`.
fn sphere_scene(sides: u32, segments: u32, subdivided: bool) -> Scene {
    // Built here: the Sphere primitive stops at 250,000 polygons.
    let mut mesh = big_sphere(sides, segments);
    if subdivided {
        mesh = subdivision::toggle(&mesh, &[], subdivision::Toggle::CatmullClark).unwrap();
    }
    let mut scene = Scene::default();
    scene.new_mesh().unwrap();
    scene.items.last_mut().unwrap().name = "Sphere".into();
    scene.items.last_mut().unwrap().mesh = mesh.into();
    scene
}

/// A unit UV sphere about Y: quads, with triangle fans at the poles.
fn big_sphere(sides: u32, segments: u32) -> Mesh {
    use std::f64::consts::{PI, TAU};
    let mut vertices = vec![DVec3::Y, -DVec3::Y];
    for s in 1..segments {
        let polar = PI * f64::from(s) / f64::from(segments);
        for i in 0..sides {
            let a = TAU * f64::from(i) / f64::from(sides);
            vertices.push(DVec3::new(
                polar.sin() * a.cos(),
                polar.cos(),
                -polar.sin() * a.sin(),
            ));
        }
    }
    let ring = |s: u32, i: u32| 2 + (s - 1) * sides + i % sides;
    let face = |vertices: Vec<u32>| Face {
        vertices,
        uv: None,
        material: String::new(),
        smooth: false,
        part: None,
        material_label: None,
    };
    let mut faces = Vec::with_capacity((sides * segments) as usize);
    for i in 0..sides {
        faces.push(face(vec![0, ring(1, i), ring(1, i + 1)]));
    }
    for s in 1..segments - 1 {
        for i in 0..sides {
            faces.push(face(vec![
                ring(s, i),
                ring(s + 1, i),
                ring(s + 1, i + 1),
                ring(s, i + 1),
            ]));
        }
    }
    for i in 0..sides {
        faces.push(face(vec![
            1,
            ring(segments - 1, i + 1),
            ring(segments - 1, i),
        ]));
    }
    Mesh {
        vertices,
        faces: faces.into(),
        ..Default::default()
    }
}

/// `count` separate mesh items, each a small 16 × 8 sphere (128 polygons),
/// laid out on a square grid by their item positions.
fn objects_scene(count: usize) -> Scene {
    let mesh = globe_geometry(
        DVec3::ZERO,
        RadialParameters {
            radius: DVec3::splat(0.4),
            sides: 16,
            segments: 8,
        },
    )
    .unwrap();
    let side = (count as f64).sqrt().ceil() as usize;
    let mut scene = Scene::default();
    for n in 0..count {
        scene.new_mesh().unwrap();
        let item = scene.items.last_mut().unwrap();
        item.name = format!("Ball {n}");
        item.mesh = mesh.clone().into();
        item.transform.translation = DVec3::new(
            (n % side) as f64 - side as f64 / 2.,
            0.,
            (n / side) as f64 - side as f64 / 2.,
        );
    }
    scene
}

/// One Plasticity-style solid as the kit sends it: a capped cylinder of
/// three CAD faces (side, top, bottom), triangles with their points
/// repeated per CAD face, a normal per point and the faces as loop ranges.
/// Returns (positions, indices, normals, groups).
fn cad_solid(sides: u32, rings: u32) -> (Vec<f32>, Vec<i32>, Vec<f32>, Vec<i32>) {
    use std::f64::consts::TAU;
    let (mut pos, mut idx, mut nor, mut groups) = (vec![], vec![], vec![], vec![]);
    let mut point = |p: [f64; 3], n: [f64; 3], pos: &mut Vec<f32>, nor: &mut Vec<f32>| {
        pos.extend(p.iter().map(|&c| c as f32));
        nor.extend(n.iter().map(|&c| c as f32));
        (pos.len() / 3 - 1) as i32
    };
    // Side: a grid of quads split in two.
    let start = idx.len();
    let mut grid = vec![];
    for r in 0..=rings {
        let y = f64::from(r) / f64::from(rings) * 2. - 1.;
        for i in 0..sides {
            let a = TAU * f64::from(i) / f64::from(sides);
            let (c, s) = (a.cos(), a.sin());
            grid.push(point([c, y, s], [c, 0., s], &mut pos, &mut nor));
        }
    }
    let at = |r: u32, i: u32| grid[(r * sides + i % sides) as usize];
    for r in 0..rings {
        for i in 0..sides {
            idx.extend([at(r, i), at(r + 1, i), at(r + 1, i + 1)]);
            idx.extend([at(r, i), at(r + 1, i + 1), at(r, i + 1)]);
        }
    }
    groups.extend([start as i32, (idx.len() - start) as i32]);
    // Caps: fans about their centre.
    for y in [1f64, -1.] {
        let start = idx.len();
        let n = [0., y, 0.];
        let centre = point([0., y, 0.], n, &mut pos, &mut nor);
        let rim: Vec<i32> = (0..sides)
            .map(|i| {
                let a = TAU * f64::from(i) / f64::from(sides);
                point([a.cos(), y, a.sin()], n, &mut pos, &mut nor)
            })
            .collect();
        for i in 0..sides as usize {
            let (a, b) = (rim[i], rim[(i + 1) % sides as usize]);
            if y > 0. {
                idx.extend([centre, b, a]);
            } else {
                idx.extend([centre, a, b]);
            }
        }
        groups.extend([start as i32, (idx.len() - start) as i32]);
    }
    (pos, idx, nor, groups)
}

/// `count` Plasticity-style solids put in as the kit puts them (welded,
/// CAD normals as the vertex normal map, hard edges, the PLFG tag), or,
/// with `plain`, the same welded meshes with none of those.
fn cad_scene(count: usize, sides: u32, rings: u32, plain: bool) -> Scene {
    use operandi_core::item_put::ItemPut;
    use operandi_core::script_mesh::{WeldInput, weld};
    let (positions, indices, normals, groups) = cad_solid(sides, rings);
    let welded = weld(&WeldInput {
        positions: &positions,
        indices: &indices,
        normals: &normals,
        groups: &groups,
        hard_angle: Some(30.),
        scale: 1.,
        ..Default::default()
    })
    .unwrap();
    let side = (count as f64).sqrt().ceil() as usize;
    let puts = (0..count)
        .map(|n| ItemPut {
            name: Some(format!("Solid {n}")),
            mesh: Some(welded.mesh.clone()),
            normals: (!plain).then(|| welded.corner_normals.clone()).flatten(),
            hard_edges: (!plain).then(|| welded.hard_edges.clone()),
            material: Some("Plasticity_Mat_0".into()),
            tags: if plain {
                vec![]
            } else {
                vec![
                    ("PLID".into(), n.to_string()),
                    (
                        "PLFG".into(),
                        operandi_core::polygon_groups::encode(&welded.polygon_groups),
                    ),
                ]
            },
            position: Some([
                (n % side) as f64 * 2.5 - side as f64 * 1.25,
                0.,
                (n / side) as f64 * 2.5 - side as f64 * 1.25,
            ]),
            ..Default::default()
        })
        .collect();
    let mut e = operandi_core::Editor::default();
    e.put_items("Plasticity Refresh", puts).unwrap();
    e.scene
}

/// Triangles drawn: each polygon as a fan, and a Catmull-Clark cage
/// polygon of n sides as n · 4^(L-1) quads at level L.
fn drawn_triangles(scene: &Scene) -> usize {
    scene
        .items
        .iter()
        .map(|i| {
            let smooth = subdivision::has_smooth(&i.mesh);
            i.mesh
                .faces
                .iter()
                .map(|f| {
                    let n = f.vertices.len();
                    if smooth {
                        n * 4 * 2
                    } else {
                        n.saturating_sub(2)
                    }
                })
                .sum::<usize>()
        })
        .sum()
}

#[test]
#[ignore = "opt-in: writes the performance snapshot scenes (OPERANDI_PERF_DIR)"]
fn perf_snapshot_scenes() {
    let Some(dir) = std::env::var_os("OPERANDI_PERF_DIR").map(PathBuf::from) else {
        println!("OPERANDI_PERF_DIR not set");
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("OPERANDI_PERF_ONLY").ok();
    let wanted = |name: &str| {
        only.as_deref()
            .is_none_or(|o| o.split(',').any(|w| w == name))
    };
    type Make = Box<dyn Fn() -> Scene>;
    let scenes: Vec<(&str, Make)> = vec![
        // 10M triangles after subdivision: 312k-polygon cage, level 2.
        ("sub10m", Box::new(|| sphere_scene(790, 396, true))),
        // 50M triangles after subdivision: 1.56M-polygon cage, level 2.
        ("sub50m", Box::new(|| sphere_scene(1768, 884, true))),
        // 10M triangles with no subdivision: 5M plain polygons.
        ("flat10m", Box::new(|| sphere_scene(3162, 1581, false))),
        // 1M editable polygons in one mesh, no subdivision.
        ("edit1m", Box::new(|| sphere_scene(1414, 708, false))),
        // 10k separate objects.
        ("objects10k", Box::new(|| objects_scene(10_000))),
        // A small cage at a high level (Jason's reference: a sphere showing
        // ~145M triangles orbits at ~25 fps in another modeller, 2026-11-13):
        // 8.7k-polygon cage, Catmull-Clark level 6, ~71M triangles. Half the
        // reference's triangles, to keep the run's memory modest.
        (
            "subcage70m",
            Box::new(|| {
                let mut scene = sphere_scene(132, 66, true);
                let item = scene.items.last_mut().unwrap();
                let mut settings = item.subdivision.clone().unwrap_or_default();
                settings.catmull_clark_level = subdivision::MAX_LEVEL;
                item.subdivision = Some(settings);
                scene
            }),
        ),
        // Plasticity Link: 300 solids of ~4k triangles (1.2M in all) as the
        // kit puts them, and the same meshes without the CAD extras.
        ("cad300", Box::new(|| cad_scene(300, 64, 32, false))),
        ("cad300plain", Box::new(|| cad_scene(300, 64, 32, true))),
    ];
    for (name, make) in scenes {
        if !wanted(name) {
            continue;
        }
        let t = Instant::now();
        let scene = make();
        let made = t.elapsed().as_secs_f64();
        let polygons: usize = scene.items.iter().map(|i| i.mesh.faces.len()).sum();
        let path = dir.join(format!("{name}.opscene"));
        let t = Instant::now();
        persistence::save(&path, &scene).unwrap();
        let saved = t.elapsed().as_secs_f64();
        let bytes = std::fs::metadata(&path).unwrap().len();
        drop(scene);
        let t = Instant::now();
        let back = persistence::load(&path).unwrap();
        let loaded = t.elapsed().as_secs_f64();
        println!(
            "PERF scene/{name} items={} polygons={polygons} drawn_triangles={} file_mb={:.1} make_s={made:.2} save_s={saved:.2} load_s={loaded:.2}",
            back.items.len(),
            drawn_triangles(&back),
            bytes as f64 / 1_048_576.,
        );
    }
}
