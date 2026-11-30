//! glTF stage 3 import: morph targets, skins and node animation.
use super::*;
use crate::Editor;
use crate::animation::{self, ChannelKey};
use crate::locator::LocatorKind;
use crate::mesh_stack::OpKind;
use base64::Engine;
use glam::DVec3;
use serde_json::{Value, json};
use std::fs;

/// A strip two quads high (points in rows of two at y = 0, 1, 2) on two
/// joints: the bottom row on the root joint, the middle half and half, the
/// top on the child joint at y = 1. One morph target ("Lift") raises the
/// top row 0.5 in z, at weight 0.25. Two animations: "Bend" turns the child
/// a quarter turn about z over a second, "Slide" moves the root 1 in x.
pub(super) fn strip() -> Value {
    let mut b: Vec<u8> = Vec::new();
    let f = |b: &mut Vec<u8>, v: &[f32]| v.iter().for_each(|x| b.extend(x.to_le_bytes()));
    let mut views = Vec::new();
    let mut view = |b: &mut Vec<u8>, start: usize| {
        views.push(json!({"buffer": 0, "byteOffset": start, "byteLength": b.len() - start}));
        views.len() - 1
    };
    let s = b.len();
    f(
        &mut b,
        &[
            0., 0., 0., 1., 0., 0., 0., 1., 0., 1., 1., 0., 0., 2., 0., 1., 2., 0.,
        ],
    );
    let positions = view(&mut b, s);
    let s = b.len();
    for row in [[0u8, 0, 0, 0], [0, 1, 0, 0], [1, 0, 0, 0]] {
        b.extend(row);
        b.extend(row);
    }
    let joints = view(&mut b, s);
    let s = b.len();
    for row in [[1f32, 0., 0., 0.], [0.5, 0.5, 0., 0.], [1., 0., 0., 0.]] {
        f(&mut b, &row);
        f(&mut b, &row);
    }
    let weights = view(&mut b, s);
    let s = b.len();
    f(
        &mut b,
        &[
            0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.5, 0., 0., 0.5,
        ],
    );
    let lift = view(&mut b, s);
    let s = b.len();
    for i in [0u16, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4] {
        b.extend(i.to_le_bytes());
    }
    let indices = view(&mut b, s);
    let s = b.len();
    let mut identity = [0f32; 16];
    for i in 0..4 {
        identity[i * 5] = 1.;
    }
    f(&mut b, &identity);
    let mut down = identity;
    down[13] = -1.;
    f(&mut b, &down);
    let ibm = view(&mut b, s);
    let s = b.len();
    f(&mut b, &[0., 0.5, 1.]);
    let times = view(&mut b, s);
    let s = b.len();
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let e = (std::f32::consts::PI / 8.).sin();
    let c = (std::f32::consts::PI / 8.).cos();
    f(&mut b, &[0., 0., 0., 1., 0., 0., e, c, 0., 0., h, h]);
    let turns = view(&mut b, s);
    let s = b.len();
    f(&mut b, &[0., 0., 0., 0.5, 0., 0., 1., 0., 0.]);
    let slides = view(&mut b, s);
    let uri = format!(
        "data:application/octet-stream;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&b)
    );
    json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": b.len(), "uri": uri}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": positions, "componentType": 5126, "count": 6, "type": "VEC3",
             "min": [0, 0, 0], "max": [1, 2, 0]},
            {"bufferView": joints, "componentType": 5121, "count": 6, "type": "VEC4"},
            {"bufferView": weights, "componentType": 5126, "count": 6, "type": "VEC4"},
            {"bufferView": lift, "componentType": 5126, "count": 6, "type": "VEC3",
             "min": [0, 0, 0], "max": [0, 0, 0.5]},
            {"bufferView": indices, "componentType": 5123, "count": 12, "type": "SCALAR"},
            {"bufferView": ibm, "componentType": 5126, "count": 2, "type": "MAT4"},
            {"bufferView": times, "componentType": 5126, "count": 3, "type": "SCALAR",
             "min": [0], "max": [1]},
            {"bufferView": turns, "componentType": 5126, "count": 3, "type": "VEC4"},
            {"bufferView": slides, "componentType": 5126, "count": 3, "type": "VEC3"}
        ],
        "meshes": [{
            "name": "Strip",
            "primitives": [{
                "attributes": {"POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2},
                "targets": [{"POSITION": 3}],
                "indices": 4
            }],
            "weights": [0.25],
            "extras": {"targetNames": ["Lift"]}
        }],
        "skins": [{"joints": [0, 1], "inverseBindMatrices": 5}],
        "nodes": [
            {"name": "Root", "children": [1]},
            {"name": "Tip", "translation": [0, 1, 0]},
            {"name": "Strip", "mesh": 0, "skin": 0}
        ],
        "animations": [
            {"name": "Bend",
             "samplers": [{"input": 6, "output": 7}],
             "channels": [{"sampler": 0, "target": {"node": 1, "path": "rotation"}}]},
            {"name": "Slide",
             "samplers": [{"input": 6, "output": 8}],
             "channels": [{"sampler": 0, "target": {"node": 0, "path": "translation"}}]}
        ],
        "scenes": [{"nodes": [0, 2]}],
        "scene": 0
    })
}

fn by_name(scene: &Scene, name: &str) -> u64 {
    scene
        .items
        .iter()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
        .id
}

/// The strip's points at `frame`.
fn points_at(scene: &Scene, frame: i64) -> Vec<DVec3> {
    let mut e = Editor {
        scene: scene.clone(),
        ..Default::default()
    };
    let t = e.scene.time.rate.tick_of(frame);
    e.scene.time.current = t;
    animation::pose(&mut e.scene, t);
    let strip = by_name(&e.scene, "Strip");
    let s = e.evaluated(crate::evaluate::Purpose::Final);
    // The mesh sits at the file's origin, under the same axis turn as the
    // joints, so its points are in file space.
    s.item(strip).unwrap().mesh.open().vertices.clone()
}

fn near(a: DVec3, b: DVec3) {
    assert!(a.distance(b) < 1e-4, "{a} vs {b}");
}

#[test]
fn morphs_skins_and_animations_come_in() {
    let dir = std::env::temp_dir().join(format!("operandi-gltf-motion-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("strip.gltf");
    fs::write(&path, serde_json::to_vec(&strip()).unwrap()).unwrap();
    let back = import(&path).unwrap();
    let s = &back.scene;
    let strip = by_name(s, "Strip");
    let (root, tip) = (by_name(s, "Root"), by_name(s, "Tip"));
    let item = s.item(strip).unwrap();
    let mesh = item.mesh.open();
    // The morph target, named from targetNames, dialled in at 0.25 below
    // the skin.
    let lift = &mesh.attributes.relative_morphs["Lift"];
    assert_eq!(lift.len(), 2);
    let ops = &item.mesh_stack.as_ref().unwrap().ops;
    let kinds: Vec<&str> = ops.iter().map(|o| o.kind.type_id()).collect();
    assert_eq!(kinds, ["deform.morphInfluence.item", crate::skin::SKIN_OP]);
    let OpKind::Op { values, .. } = &ops[0].kind else {
        panic!()
    };
    assert_eq!(values["mapName"], "Lift");
    assert_eq!(values["strength"], 0.25);
    // Joints with a weight map each.
    for j in [root, tip] {
        assert_eq!(s.item(j).unwrap().locator, Some(LocatorKind::Joint));
    }
    assert_eq!(mesh.attributes.point_weights["Tip"].len(), 4);
    assert_eq!(mesh.attributes.point_weights["Root"].len(), 4);
    // Keys spaced half a second: 24 fps; two clips a second apart, marked.
    assert_eq!(s.time.rate.as_f64(), 24.);
    let labels: Vec<(&str, i64)> = s
        .animation
        .markers
        .iter()
        .map(|m| (m.label.as_str(), s.time.rate.frame_at(m.time)))
        .collect();
    assert_eq!(labels, [("Bend", 0), ("Slide", 48)]);
    let turn = ChannelKey::new(tip, "rot.Z");
    assert!(!s.animation.channels[&turn].curve.keys.is_empty());
    assert!(
        back.notes.iter().all(|n| !n.contains("not imported")),
        "{:?}",
        back.notes
    );

    // glTF's own skinning: the top row turned a quarter about the tip,
    // the middle row half way, the morph lifting the top row by 0.125.
    let bent = points_at(s, 24);
    let expected = [
        DVec3::new(0., 0., 0.),
        DVec3::new(1., 0., 0.),
        DVec3::new(0., 1., 0.),
        DVec3::new(0.5, 1.5, 0.),
        DVec3::new(-1., 1., 0.125),
        DVec3::new(-1., 2., 0.125),
    ];
    for (p, e) in bent.iter().zip(expected) {
        near(*p, e);
    }
    // Half way through Slide the tip is back at rest and the root moved.
    let slid = points_at(s, 60);
    let rest = [
        DVec3::new(0., 0., 0.),
        DVec3::new(1., 0., 0.),
        DVec3::new(0., 1., 0.),
        DVec3::new(1., 1., 0.),
        DVec3::new(0., 2., 0.125),
        DVec3::new(1., 2., 0.125),
    ];
    for (p, e) in slid.iter().zip(rest) {
        near(*p, e + DVec3::new(0.5, 0., 0.));
    }
    let _ = fs::remove_dir_all(&dir);
}

/// glTF's own skinning of every skinned mesh node at file time `t` of
/// animation 0 (LINEAR and STEP samplers; the default morph weights), in
/// scene space.
fn reference(path: &std::path::Path, t: f64) -> Vec<DVec3> {
    use glam::{DMat4, DQuat};
    use gltf::animation::{Interpolation, util::ReadOutputs};
    // The samples are GLB files with their one buffer inside.
    let g = gltf::Gltf::from_slice(&fs::read(path).unwrap()).unwrap();
    let blob = g.blob.clone().unwrap();
    let doc = g.document;
    let data = |b: gltf::Buffer| (b.index() == 0).then_some(&blob[..]);
    let mut trs: Vec<(DVec3, DQuat, DVec3)> = doc
        .nodes()
        .map(|n| {
            let (t, r, s) = n.transform().decomposed();
            (
                DVec3::from_array(t.map(f64::from)),
                DQuat::from_array(r.map(f64::from)),
                DVec3::from_array(s.map(f64::from)),
            )
        })
        .collect();
    if let Some(anim) = doc.animations().next() {
        for ch in anim.channels() {
            let r = ch.reader(data);
            let input: Vec<f64> = r.read_inputs().unwrap().map(f64::from).collect();
            let k = input.partition_point(|&x| x <= t).saturating_sub(1);
            let k1 = (k + 1).min(input.len() - 1);
            let s = if k1 > k && t > input[k] {
                ((t - input[k]) / (input[k1] - input[k])).min(1.)
            } else {
                0.
            };
            let s = match ch.sampler().interpolation() {
                Interpolation::Step => 0.,
                Interpolation::Linear => s,
                Interpolation::CubicSpline => panic!("reference reads no CUBICSPLINE"),
            };
            let node = &mut trs[ch.target().node().index()];
            let v3 = |v: [f32; 3]| DVec3::from_array(v.map(f64::from));
            match r.read_outputs().unwrap() {
                ReadOutputs::Translations(v) => {
                    let v: Vec<DVec3> = v.map(v3).collect();
                    node.0 = v[k].lerp(v[k1], s);
                }
                ReadOutputs::Scales(v) => {
                    let v: Vec<DVec3> = v.map(v3).collect();
                    node.2 = v[k].lerp(v[k1], s);
                }
                ReadOutputs::Rotations(v) => {
                    let v: Vec<DQuat> = v
                        .into_f32()
                        .map(|q| DQuat::from_array(q.map(f64::from)).normalize())
                        .collect();
                    node.1 = v[k].slerp(v[k1], s);
                }
                ReadOutputs::MorphTargetWeights(_) => {}
            }
        }
    }
    let mut parent = vec![None; trs.len()];
    for n in doc.nodes() {
        for c in n.children() {
            parent[c.index()] = Some(n.index());
        }
    }
    let world = |mut i: usize| {
        let mut m = DMat4::IDENTITY;
        loop {
            let (t, r, s) = trs[i];
            m = DMat4::from_scale_rotation_translation(s, r, t) * m;
            match parent[i] {
                Some(p) => i = p,
                None => return m,
            }
        }
    };
    let turn = DMat4::from_mat3(io_options().file_to_scene());
    let mut out = Vec::new();
    for node in doc.nodes() {
        let (Some(skin), Some(mesh)) = (node.skin(), node.mesh()) else {
            continue;
        };
        let sr = skin.reader(data);
        let ibm: Vec<DMat4> = sr
            .read_inverse_bind_matrices()
            .unwrap()
            .map(|m| DMat4::from_cols_array_2d(&m.map(|c| c.map(f64::from))))
            .collect();
        let joints: Vec<DMat4> = skin
            .joints()
            .zip(&ibm)
            .map(|(j, b)| world(j.index()) * *b)
            .collect();
        let weights: Vec<f64> = node
            .weights()
            .or(mesh.weights())
            .unwrap_or_default()
            .iter()
            .map(|&w| f64::from(w))
            .collect();
        for p in mesh.primitives() {
            let r = p.reader(data);
            let mut pos: Vec<DVec3> = r
                .read_positions()
                .unwrap()
                .map(|v| DVec3::from_array(v.map(f64::from)))
                .collect();
            for (k, (d, _, _)) in r.read_morph_targets().enumerate() {
                if let Some(d) = d {
                    for (p, d) in pos.iter_mut().zip(d) {
                        *p += DVec3::from_array(d.map(f64::from))
                            * weights.get(k).copied().unwrap_or(0.);
                    }
                }
            }
            let js: Vec<[u16; 4]> = r.read_joints(0).unwrap().into_u16().collect();
            let ws: Vec<[f32; 4]> = r.read_weights(0).unwrap().into_f32().collect();
            for ((p, j), w) in pos.iter().zip(js).zip(ws) {
                let sum: f64 = w.iter().map(|&x| f64::from(x)).sum();
                let mut q = DVec3::ZERO;
                for (j, w) in j.iter().zip(w) {
                    q += joints[usize::from(*j)].transform_point3(*p) * f64::from(w) / sum;
                }
                out.push(turn.transform_point3(q));
            }
        }
    }
    out
}

/// The Khronos sample models with skins (OPERANDI_GLTF_SAMPLES): half way
/// through the first animation the skinned points sit where glTF's own
/// skinning puts them.
#[test]
#[ignore = "needs OPERANDI_GLTF_SAMPLES"]
fn sample_skins_match_gltf_skinning() {
    let dir = std::env::var("OPERANDI_GLTF_SAMPLES").unwrap();
    for name in [
        "RiggedSimple",
        "RiggedFigure",
        "CesiumMan",
        "Fox",
        "BrainStem",
    ] {
        let path = std::path::Path::new(&dir).join(format!("{name}.glb"));
        if !path.exists() {
            continue;
        }
        let back = import(&path).unwrap();
        // Out again (OPERANDI_GLTF_OUT keeps the file) and back in.
        let again = std::env::var("OPERANDI_GLTF_OUT")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir())
            .join(format!("{name}-again.glb"));
        let e = Editor {
            scene: back.scene.clone(),
            ..Default::default()
        };
        export(
            &again,
            &e.evaluated(crate::evaluate::Purpose::Final),
            ExportFormat::Glb,
        )
        .unwrap();
        for (label, scene) in [
            ("import", back.scene),
            ("again", import(&again).unwrap().scene),
        ] {
            let mut e = Editor {
                scene,
                ..Default::default()
            };
            let rate = e.scene.time.rate;
            let first = e
                .scene
                .animation
                .markers
                .first()
                .map(|m| (m.time, m.length));
            let (start, length) = first.expect("an animation");
            let frame = rate.frame_at(start) + rate.frame_at(length) / 2;
            let t = (frame - rate.frame_at(start)) as f64 / rate.as_f64();
            let tick = rate.tick_of(frame);
            e.scene.time.current = tick;
            animation::pose(&mut e.scene, tick);
            let s = e.evaluated(crate::evaluate::Purpose::Final);
            let ours: Vec<DVec3> = s
                .items
                .iter()
                .filter(|i| i.is_mesh() && i.mesh_stack.is_some())
                .flat_map(|i| {
                    let w = s.world_matrix(i.id).unwrap();
                    i.mesh
                        .open()
                        .vertices
                        .iter()
                        .map(move |&v| w.transform_point3(v))
                        .collect::<Vec<_>>()
                })
                .collect();
            let file = reference(&path, t + start.seconds());
            let size = file.iter().fold(0f64, |a, p| a.max(p.abs().max_element()));
            let step = (file.len() / 400).max(1);
            let worst = file
                .iter()
                .step_by(step)
                .map(|p| {
                    ours.iter()
                        .map(|q| q.distance(*p))
                        .fold(f64::INFINITY, f64::min)
                })
                .fold(0f64, f64::max);
            println!(
                "{name} {label}: frame {frame}, {} points, worst {worst:.2e} of {size:.2}",
                ours.len()
            );
            assert!(worst < 1e-3 * size.max(1.), "{name} {label}: {worst}");
        }
    }
}

/// Out and back in: the morph target, the skin and both animations
/// survive, and the strip bends the same.
#[test]
fn morphs_skins_and_animations_round_trip() {
    let dir = std::env::temp_dir().join(format!("operandi-gltf-motion-rt-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("strip.gltf");
    fs::write(&path, serde_json::to_vec(&strip()).unwrap()).unwrap();
    let first = import(&path).unwrap().scene;
    let e = Editor {
        scene: first.clone(),
        ..Default::default()
    };
    let out = dir.join("again.glb");
    export(
        &out,
        &e.evaluated(crate::evaluate::Purpose::Final),
        ExportFormat::Glb,
    )
    .unwrap();
    let back = import(&out).unwrap();
    let s = &back.scene;
    let labels: Vec<&str> = s
        .animation
        .markers
        .iter()
        .map(|m| m.label.as_str())
        .collect();
    assert_eq!(labels, ["Bend", "Slide"]);
    let strip = s.item(by_name(s, "Strip")).unwrap();
    assert!(
        strip
            .mesh
            .open()
            .attributes
            .relative_morphs
            .contains_key("Lift")
    );
    for frame in [0, 12, 24, 48, 60, 72] {
        let (a, b) = (points_at(&first, frame), points_at(s, frame));
        // The file orders points by corner: match each to the nearest.
        assert_eq!(a.len(), b.len());
        for p in &a {
            let d = b
                .iter()
                .map(|q| p.distance(*q))
                .fold(f64::INFINITY, f64::min);
            assert!(d < 1e-4, "frame {frame}: {p} is {d} from the nearest");
        }
    }
    let _ = fs::remove_dir_all(&dir);
}
