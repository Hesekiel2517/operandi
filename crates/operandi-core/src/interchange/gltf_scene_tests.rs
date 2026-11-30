//! glTF stage 1 import: node tree, instances, cameras, lights, PBR
//! materials with pictures, texture sets, colours and required extensions.
use super::gltf_scene::{COLOR_MAP, uv_map_name, uv_transform};
use super::*;
use crate::camera_light::{LightKind, Projection};
use crate::shader_tree::{NodeKind, Swizzle, TextureEffect, TextureSource};
use base64::Engine;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "operandi-gltf-scene-{name}-{}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn data_uri(mime: &str, bytes: &[u8]) -> String {
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

/// A 2 × 2 PNG.
fn png() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, 2, 2);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().unwrap();
        w.write_image_data(&[200u8; 16]).unwrap();
    }
    out
}

/// A unit quad (two triangles) with two texture sets and a colour set,
/// as one buffer: positions, uv0, uv1, colours, indices.
fn quad_buffer() -> (Vec<u8>, Value) {
    let mut b = Vec::new();
    let f = |b: &mut Vec<u8>, v: &[f32]| v.iter().for_each(|x| b.extend(x.to_le_bytes()));
    f(&mut b, &[0., 0., 0., 1., 0., 0., 1., 1., 0., 0., 1., 0.]);
    f(&mut b, &[0., 1., 1., 1., 1., 0., 0., 0.]);
    f(&mut b, &[0., 0., 0.5, 0., 0.5, 0.5, 0., 0.5]);
    f(
        &mut b,
        &[
            1., 0., 0., 1., 0., 1., 0., 1., 0., 0., 1., 1., 1., 1., 1., 1.,
        ],
    );
    for i in [0u16, 1, 2, 0, 2, 3] {
        b.extend(i.to_le_bytes());
    }
    let views = json!([
        {"buffer": 0, "byteOffset": 0, "byteLength": 48},
        {"buffer": 0, "byteOffset": 48, "byteLength": 32},
        {"buffer": 0, "byteOffset": 80, "byteLength": 32},
        {"buffer": 0, "byteOffset": 112, "byteLength": 64},
        {"buffer": 0, "byteOffset": 176, "byteLength": 12}
    ]);
    (b, views)
}

fn quad_gltf(materials: Value, extra: impl FnOnce(&mut Value)) -> Value {
    let (buffer, views) = quad_buffer();
    let mut g = json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": buffer.len(), "uri": data_uri("application/octet-stream", &buffer)}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
             "min": [0, 0, 0], "max": [1, 1, 0]},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5126, "count": 4, "type": "VEC4"},
            {"bufferView": 4, "componentType": 5123, "count": 6, "type": "SCALAR"}
        ],
        "meshes": [{"name": "Quad", "primitives": [{
            "attributes": {"POSITION": 0, "TEXCOORD_0": 1, "TEXCOORD_1": 2, "COLOR_0": 3},
            "indices": 4, "material": 0
        }]}],
        "materials": materials,
        "nodes": [{"name": "Quad", "mesh": 0}],
        "scenes": [{"nodes": [0]}],
        "scene": 0
    });
    extra(&mut g);
    g
}

fn import_json(name: &str, g: &Value) -> (Imported, PathBuf) {
    let dir = scratch(name);
    let path = dir.join(format!("{name}.gltf"));
    fs::write(&path, serde_json::to_vec(g).unwrap()).unwrap();
    (import(&path).unwrap(), dir)
}

/// The Material layer and the image layers of the group for `tag`.
fn group_of<'a>(
    scene: &'a Scene,
    tag: &str,
) -> (
    &'a crate::shader_tree::MaterialChannels,
    Vec<&'a crate::shader_tree::TextureLayer>,
) {
    let tree = &scene.shader_tree;
    let group = tree
        .nodes
        .iter()
        .find(|n| matches!(&n.kind, NodeKind::Group(_)) && n.name == tag)
        .unwrap_or_else(|| {
            panic!(
                "no group {tag}: {:?}",
                tree.nodes.iter().map(|n| &n.name).collect::<Vec<_>>()
            )
        });
    let material = tree
        .nodes
        .iter()
        .filter(|n| n.parent == Some(group.id))
        .find_map(|n| match &n.kind {
            NodeKind::Material(m) => Some(&**m),
            _ => None,
        })
        .expect("a Material layer");
    let layers = tree
        .nodes
        .iter()
        .filter(|n| n.parent == Some(group.id))
        .filter_map(|n| match &n.kind {
            NodeKind::Texture(t) => Some(t),
            _ => None,
        })
        .collect();
    (material, layers)
}

#[test]
fn a_foreign_material_becomes_a_shader_tree_group() {
    let g = quad_gltf(
        json!([{"name": "Paint", "pbrMetallicRoughness": {
            "baseColorFactor": [0.2, 0.4, 0.6, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.25
        }}]),
        |_| {},
    );
    let (back, _) = import_json("foreign", &g);
    let mesh = &back.scene.items[0].mesh;
    assert!(mesh.faces.iter().all(|f| f.material == "Paint"));
    let (m, layers) = group_of(&back.scene, "Paint");
    assert!(
        (m.diffuse_color[1] - 0.4).abs() < 1e-6,
        "{:?}",
        m.diffuse_color
    );
    assert!(m.metallic.abs() < 1e-9);
    assert!((m.roughness - 0.25).abs() < 1e-6, "{}", m.roughness);
    // The quad has COLOR_0: only the vertex colour layer, no pictures.
    assert_eq!(layers.len(), 1, "{layers:?}");
    assert!(matches!(layers[0].source, TextureSource::VertexMap { .. }));
    assert!(back.scene.material("Paint").is_none(), "no flat copy");
}

#[test]
fn texture_sets_and_colours_come_in_per_corner() {
    let (back, _) = import_json("sets", &quad_gltf(json!([{"name": "M"}]), |_| {}));
    let mesh = &back.scene.items[0].mesh;
    assert_eq!(mesh.vertices.len(), 4);
    assert_eq!(mesh.faces.len(), 2);
    let second = &mesh.uv_maps[&uv_map_name(1)];
    assert_eq!(second.len(), 2);
    // Set 1 point 2 is (0.5, 0.5): V turned over, 0.5 stays.
    assert!(second.iter().flatten().all(Option::is_some));
    let first = &mesh.uv_maps[UV_MAP];
    // Point 0 has uv (0, 1) in glTF, (0, 0) in Operandi.
    assert_eq!(first[0][0], Some(DVec2::new(0., 0.)));
    let colours = &mesh.attributes.corner_colors[COLOR_MAP];
    assert_eq!(colours[0][0], Some(glam::DVec4::new(1., 0., 0., 1.)));
    // glTF multiplies the base colour by COLOR_0: a Vertex Map Texture
    // on the Diffuse Color, Multiply, at the top of the group.
    let tree = &back.scene.shader_tree;
    let layer = tree
        .nodes
        .iter()
        .find(|n| matches!(&n.kind, NodeKind::Texture(t) if matches!(t.source, TextureSource::VertexMap { .. })))
        .expect("a vertex colour layer");
    assert_eq!(layer.layer.blend, crate::shader_tree::BlendMode::Multiply);
    let NodeKind::Texture(t) = &layer.kind else {
        unreachable!()
    };
    assert_eq!(t.effect, TextureEffect::DiffuseColor);
    let TextureSource::VertexMap { map: Some(map), .. } = &t.source else {
        panic!("{:?}", t.source)
    };
    assert_eq!(map.name, COLOR_MAP);
}

#[test]
fn the_node_tree_comes_in_with_instances_cameras_and_lights() {
    let g = quad_gltf(json!([{"name": "M"}]), |g| {
        g["nodes"] = json!([
            {"name": "Rig", "translation": [1, 2, 3], "children": [1, 2, 3, 4]},
            {"name": "A", "mesh": 0, "rotation": [0, std::f64::consts::FRAC_1_SQRT_2, 0, std::f64::consts::FRAC_1_SQRT_2]},
            {"name": "B", "mesh": 0, "scale": [2, 2, 2]},
            {"name": "Cam", "camera": 0},
            {"name": "Lamp", "extensions": {"KHR_lights_punctual": {"light": 0}}}
        ]);
        g["cameras"] = json!([{"type": "perspective", "perspective": {"yfov": 0.5, "znear": 0.1, "zfar": 50}}]);
        g["extensionsUsed"] = json!(["KHR_lights_punctual"]);
        g["extensions"] = json!({"KHR_lights_punctual": {"lights": [
            {"type": "spot", "intensity": 683, "color": [1, 0.5, 0.25],
             "spot": {"innerConeAngle": 0.2, "outerConeAngle": 0.5}}
        ]}});
    });
    let (back, _) = import_json("tree", &g);
    let s = &back.scene;
    let by = |name: &str| s.items.iter().find(|i| i.name == name).unwrap();
    let rig = by("Rig");
    assert!(rig.parent.is_none());
    assert!((rig.transform.translation - DVec3::new(1., 2., 3.)).length() < 1e-9);
    let (a, b) = (by("A"), by("B"));
    assert_eq!(a.parent, Some(rig.id));
    assert!((a.transform.rotation.y - std::f64::consts::FRAC_PI_2).abs() < 1e-5);
    assert_eq!(b.instance_of, Some(a.id));
    assert!((b.transform.scale - DVec3::splat(2.)).length() < 1e-9);
    // Points stay in the mesh's own space.
    assert!(a.mesh.vertices.contains(&DVec3::new(1., 1., 0.)));
    let cam = by("Cam");
    assert_eq!(cam.parent, Some(rig.id));
    let c = cam.camera.as_ref().unwrap();
    assert_eq!(c.projection, Projection::Perspective);
    let fov = 2. * (c.film_height / 2. / c.focal_length).atan();
    assert!((fov - 0.5).abs() < 1e-9);
    assert!(c.clipping && (c.clip_far - 50.).abs() < 1e-9);
    let lamp = by("Lamp").light.as_ref().unwrap();
    assert_eq!(lamp.kind, LightKind::Spot);
    // 683 cd is 1 W/sr: Cycles gets 4π W.
    assert!((lamp.intensity - 1.).abs() < 1e-9);
    assert!((lamp.cone_angle - 1.0).abs() < 1e-9);
    assert!((lamp.soft_edge - 0.3).abs() < 1e-9);
    assert_eq!(lamp.color, [1., 0.5, 0.25]);
}

#[test]
fn pictures_are_unpacked_and_drive_image_layers() {
    let picture = png();
    let g = quad_gltf(
        json!([{"name": "Wood", "pbrMetallicRoughness": {
            "baseColorTexture": {"index": 0},
            "metallicRoughnessTexture": {"index": 1, "texCoord": 1},
            "roughnessFactor": 0.5
        }, "normalTexture": {"index": 0}}]),
        |g| {
            g["images"] = json!([
                {"name": "wood_albedo", "uri": data_uri("image/png", &picture)},
                {"uri": data_uri("image/png", &picture), "mimeType": "image/png"}
            ]);
            g["textures"] = json!([{"source": 0}, {"source": 1}]);
        },
    );
    let (back, dir) = import_json("pictures", &g);
    let folder = dir.join("pictures_textures");
    assert!(folder.join("wood_albedo.png").is_file());
    assert!(folder.join("image_1.png").is_file());
    let (_, layers) = group_of(&back.scene, "Wood");
    let effects: Vec<TextureEffect> = layers.iter().map(|l| l.effect).collect();
    for e in [
        TextureEffect::DiffuseColor,
        TextureEffect::Metallic,
        TextureEffect::Roughness,
        TextureEffect::Normal,
    ] {
        assert!(effects.contains(&e), "{e:?} in {effects:?}");
    }
    let settings = |e: TextureEffect| {
        layers
            .iter()
            .find(|l| l.effect == e)
            .and_then(|l| match &l.source {
                TextureSource::ImageMap { settings, .. } => Some((**settings).clone()),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(settings(TextureEffect::Metallic).swizzle, Swizzle::Blue);
    let rough = settings(TextureEffect::Roughness);
    assert_eq!(rough.swizzle, Swizzle::Green);
    assert!((rough.brightness - 0.5).abs() < 1e-9, "factor × texel");
    // The metallic-roughness picture reads the second texture set.
    let metal = layers
        .iter()
        .find(|l| l.effect == TextureEffect::Metallic)
        .unwrap();
    let locator = back
        .scene
        .items
        .iter()
        .find(|i| Some(i.id) == metal.locator)
        .and_then(|i| match &i.texture {
            Some(crate::texture_locator::TextureItem::Locator(l)) => Some(l.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(locator.uv_map.as_deref(), Some(uv_map_name(1).as_str()));
    assert!(back.notes.iter().any(|n| n.contains("unpacked")));
}

#[test]
fn texture_transform_becomes_repeat_rotation_and_offset() {
    // Scale only: repeat, and a whole-tile shift from turning V over.
    let (repeat, rotate, offset) = uv_transform(&json!({"scale": [4, 2]}));
    assert_eq!(repeat, [4., 2.]);
    assert_eq!(rotate, 0.);
    assert_eq!(offset, [0., -1.]);
    // A glTF rotation turns the other way in Operandi's V-up UVs.
    let (_, rotate, _) = uv_transform(&json!({"rotation": std::f64::consts::FRAC_PI_2}));
    assert!((rotate + 90.).abs() < 1e-9);
    // Check against the matrix: F·T·R·S·F maps (0, 0) to the offset and
    // (1, 0) to offset + R(−θ)·S·(1, 0).
    let t = json!({"offset": [0.25, 0.1], "rotation": 0.3, "scale": [2, 3]});
    let (repeat, rotate, offset) = uv_transform(&t);
    let gl = |u: f64, v: f64| {
        let (s, c) = 0.3f64.sin_cos();
        let (u, v) = (u * 2., v * 3.);
        (c * u - s * v + 0.25, s * u + c * v + 0.1)
    };
    for (u, v) in [(0., 0.), (1., 0.), (0.3, 0.7)] {
        let (gu, gv) = gl(u, 1. - v);
        let want = (gu, 1. - gv);
        let [ru, rv] = crate::texture_locator::uv_transform([u, v], repeat, rotate);
        let got = (ru + offset[0], rv + offset[1]);
        assert!(
            (got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9,
            "{got:?} vs {want:?}"
        );
    }
}

#[test]
fn required_extensions_are_checked_by_name() {
    let g = quad_gltf(json!([{"name": "M"}]), |g| {
        g["extensionsUsed"] = json!(["KHR_texture_transform"]);
        g["extensionsRequired"] = json!(["KHR_texture_transform"]);
    });
    let (back, _) = import_json("required-ok", &g);
    assert_eq!(back.scene.items.len(), 1);
    let g = quad_gltf(json!([{"name": "M"}]), |g| {
        g["extensionsUsed"] = json!(["EXT_not_a_real_extension"]);
        g["extensionsRequired"] = json!(["EXT_not_a_real_extension"]);
    });
    let dir = scratch("required-no");
    let path = dir.join("x.gltf");
    fs::write(&path, serde_json::to_vec(&g).unwrap()).unwrap();
    let e = import(&path).unwrap_err();
    assert!(e.contains("EXT_not_a_real_extension"), "{e}");
}

#[test]
fn unlit_alpha_and_extensions_reach_the_material() {
    let g = quad_gltf(
        json!([
            {"name": "Glow", "extensions": {"KHR_materials_unlit": {}},
             "pbrMetallicRoughness": {"baseColorFactor": [1, 0.5, 0, 1]}},
            {"name": "Coat", "alphaMode": "BLEND",
             "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 0.25]},
             "extensions": {"KHR_materials_clearcoat": {"clearcoatFactor": 0.8}}}
        ]),
        |g| {
            g["meshes"][0]["primitives"][0]["material"] = json!(0);
            let second = g["meshes"][0]["primitives"][0].clone();
            let mut second = second;
            second["material"] = json!(1);
            g["meshes"][0]["primitives"]
                .as_array_mut()
                .unwrap()
                .push(second);
        },
    );
    let (back, _) = import_json("unlit", &g);
    let (glow, _) = group_of(&back.scene, "Glow");
    assert!(glow.luminous_intensity > 0., "unlit glows");
    assert!(glow.diffuse_color.iter().all(|c| *c == 0.));
    let (coat, _) = group_of(&back.scene, "Coat");
    assert!((coat.clearcoat_amount - 0.8).abs() < 1e-9);
    assert!((coat.dissolve - 0.75).abs() < 1e-9, "{}", coat.dissolve);
}

/// Imports every .glb/.gltf in `OPERANDI_GLTF_SAMPLES` (for example the
/// Khronos glTF-Sample-Assets) and prints what came in:
/// `OPERANDI_GLTF_SAMPLES=<folder> cargo test --locked --workspace -- gltf_scene_tests::sample_files --ignored --nocapture`
#[test]
#[ignore = "needs OPERANDI_GLTF_SAMPLES"]
fn sample_files() {
    let Ok(dir) = std::env::var("OPERANDI_GLTF_SAMPLES") else {
        return;
    };
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("glb" | "gltf")))
        .collect();
    files.sort();
    for path in files {
        match import(&path) {
            Ok(back) => {
                let s = &back.scene;
                let layers = s
                    .shader_tree
                    .nodes
                    .iter()
                    .filter(|n| matches!(n.kind, NodeKind::Texture(_)))
                    .count();
                println!(
                    "{}: {} items ({} meshes, {} instances), {} polygons, {} image layers",
                    path.display(),
                    s.items.len(),
                    s.items.iter().filter(|i| i.is_mesh()).count(),
                    s.items.iter().filter(|i| i.instance_of.is_some()).count(),
                    s.items.iter().map(|i| i.mesh.faces.len()).sum::<usize>(),
                    layers
                );
                for n in &back.notes {
                    println!("    {n}");
                }
                // Out again and back in (OPERANDI_GLTF_OUT keeps the files).
                let out = std::env::var("OPERANDI_GLTF_OUT")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| scratch("samples-out"));
                let again = out.join(path.file_name().unwrap());
                match export(&again, s, ExportFormat::Glb) {
                    Ok(report) => {
                        for n in &report.notes {
                            println!("    export: {n}");
                        }
                        match import(&again) {
                            Ok(b) => println!(
                                "    again: {} items, {} polygons, {} image layers",
                                b.scene.items.len(),
                                b.scene
                                    .items
                                    .iter()
                                    .map(|i| i.mesh.faces.len())
                                    .sum::<usize>(),
                                b.scene
                                    .shader_tree
                                    .nodes
                                    .iter()
                                    .filter(|n| matches!(n.kind, NodeKind::Texture(_)))
                                    .count()
                            ),
                            Err(e) => println!("    again: refused: {e}"),
                        }
                    }
                    Err(e) => println!("    export failed: {e}"),
                }
            }
            Err(e) => println!("{}: refused: {e}", path.display()),
        }
    }
}

#[test]
fn gpu_instances_become_mesh_instances_under_their_node() {
    let mut extra = Vec::new();
    for v in [0f32, 0., 0., 5., 0., 0., 0., 5., 0.] {
        extra.extend(v.to_le_bytes());
    }
    let g = quad_gltf(json!([{"name": "M"}]), |g| {
        g["buffers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"byteLength": 36, "uri": data_uri("application/octet-stream", &extra)}));
        g["bufferViews"]
            .as_array_mut()
            .unwrap()
            .push(json!({"buffer": 1, "byteLength": 36}));
        g["accessors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"bufferView": 5, "componentType": 5126, "count": 3, "type": "VEC3"}));
        g["extensionsUsed"] = json!(["EXT_mesh_gpu_instancing"]);
        g["nodes"][0]["extensions"] =
            json!({"EXT_mesh_gpu_instancing": {"attributes": {"TRANSLATION": 5}}});
    });
    let (back, _) = import_json("instancing", &g);
    let s = &back.scene;
    let holder = s.items.iter().find(|i| i.name == "Quad").unwrap();
    assert!(holder.is_group_locator());
    let copies: Vec<_> = s
        .items
        .iter()
        .filter(|i| i.parent == Some(holder.id))
        .collect();
    assert_eq!(copies.len(), 3);
    assert_eq!(copies.iter().filter(|i| i.instance_of.is_some()).count(), 2);
    assert!((copies[2].transform.translation - DVec3::new(0., 5., 0.)).length() < 1e-9);
}

/// KHR_mesh_quantization: integer UVs whose pictures share one texture
/// transform (the dequantization) get it put into the UV map, so the map
/// holds real coordinates and the pictures carry no transform. Float UVs
/// keep theirs on the locator (`texture_offsets_round_trip_and_draw`).
#[test]
fn quantized_uvs_get_their_transform_baked() {
    let t = json!({"offset": [0.25, 0.25], "scale": [0.5, 0.5]});
    let g = quad_gltf(
        json!([{"name": "Q", "pbrMetallicRoughness": {
            "baseColorTexture": {"index": 0, "extensions": {"KHR_texture_transform": t}}
        }}]),
        |g| {
            // Unsigned bytes, not normalized: glTF UVs (0, 1), (1, 1),
            // (1, 0), (0, 0) as the float set has them.
            let q: Vec<u8> = [[0u8, 1], [1, 1], [1, 0], [0, 0]]
                .iter()
                .flat_map(|[u, v]| [*u, *v, 0, 0])
                .collect();
            g["buffers"].as_array_mut().unwrap().push(
                json!({"byteLength": q.len(), "uri": data_uri("application/octet-stream", &q)}),
            );
            g["bufferViews"]
                .as_array_mut()
                .unwrap()
                .push(json!({"buffer": 1, "byteOffset": 0, "byteLength": 16, "byteStride": 4}));
            g["accessors"]
                .as_array_mut()
                .unwrap()
                .push(json!({"bufferView": 5, "componentType": 5121, "count": 4, "type": "VEC2"}));
            g["meshes"][0]["primitives"][0]["attributes"]["TEXCOORD_0"] = json!(5);
            g["extensionsUsed"] = json!(["KHR_mesh_quantization", "KHR_texture_transform"]);
            g["extensionsRequired"] = json!(["KHR_mesh_quantization"]);
            g["images"] = json!([{"uri": data_uri("image/png", &png())}]);
            g["textures"] = json!([{"source": 0}]);
        },
    );
    let (back, _) = import_json("quantized-uv", &g);
    let mesh = &back.scene.items[0].mesh;
    // Point 0: glTF (0, 1) → 0.5·(0, 1) + 0.25 = (0.25, 0.75); V turned
    // over in Operandi: (0.25, 0.25).
    let first = &mesh.uv_maps[UV_MAP];
    let p = first[0][0].unwrap();
    assert!((p - DVec2::new(0.25, 0.25)).length() < 1e-6, "{p}");
    let locator = back
        .scene
        .items
        .iter()
        .find_map(|i| i.texture_locator())
        .expect("a texture locator");
    assert_eq!(locator.tile_offset, [0.; 2]);
    assert_eq!(locator.repeat, [1.; 2]);
}

/// KHR_draco_mesh_compression: a Draco-compressed primitive (edgebreaker,
/// quantized positions and UVs, colours as normalized bytes) comes in as
/// the plain one would: its points, UVs and colours, with a note.
#[test]
fn draco_compressed_primitives_are_unpacked() {
    use draco_core::draco_types::DataType;
    use draco_core::encoder_buffer::EncoderBuffer;
    use draco_core::encoder_options::EncoderOptions;
    use draco_core::geometry_attribute::{GeometryAttributeType, PointAttribute};
    use draco_core::geometry_indices::PointIndex;
    use draco_core::mesh_encoder::MeshEncoder;
    let positions = [[0f32, 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]];
    let uvs = [[0f32, 1.], [1., 1.], [1., 0.], [0., 0.]];
    let colours = [
        [255u8, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255; 4],
    ];
    let mut mesh = draco_core::mesh::Mesh::new();
    let attribute = |kind, n: u8, ty, normalized, bytes: Vec<u8>| {
        let mut a = PointAttribute::new();
        a.init(kind, n, ty, normalized, 4);
        a.buffer_mut().write(0, &bytes);
        a
    };
    let floats = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let pos = mesh.add_attribute(attribute(
        GeometryAttributeType::Position,
        3,
        DataType::Float32,
        false,
        floats(positions.as_flattened()),
    ));
    let uv = mesh.add_attribute(attribute(
        GeometryAttributeType::TexCoord,
        2,
        DataType::Float32,
        false,
        floats(uvs.as_flattened()),
    ));
    let col = mesh.add_attribute(attribute(
        GeometryAttributeType::Color,
        4,
        DataType::Uint8,
        true,
        colours.as_flattened().to_vec(),
    ));
    let ids = [pos, uv, col].map(|a| mesh.attribute(a).unique_id());
    for f in [[0u32, 1, 2], [0, 2, 3]] {
        mesh.add_face(f.map(PointIndex));
    }
    let mut encoder = MeshEncoder::new();
    encoder.set_mesh(mesh);
    let mut options = EncoderOptions::new();
    options.set_attribute_int(pos, "quantization_bits", 14);
    options.set_attribute_int(uv, "quantization_bits", 12);
    let mut out = EncoderBuffer::new();
    encoder.encode(&options, &mut out).unwrap();
    let draco = out.data().to_vec();
    let g = json!({
        "asset": {"version": "2.0"},
        "extensionsUsed": ["KHR_draco_mesh_compression"],
        "extensionsRequired": ["KHR_draco_mesh_compression"],
        "buffers": [{"byteLength": draco.len(), "uri": data_uri("application/octet-stream", &draco)}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": draco.len()}],
        "accessors": [
            {"componentType": 5126, "count": 4, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0]},
            {"componentType": 5126, "count": 4, "type": "VEC2"},
            {"componentType": 5121, "normalized": true, "count": 4, "type": "VEC4"},
            {"componentType": 5125, "count": 6, "type": "SCALAR"}
        ],
        "meshes": [{"name": "Squeezed", "primitives": [{
            "attributes": {"POSITION": 0, "TEXCOORD_0": 1, "COLOR_0": 2},
            "indices": 3,
            "extensions": {"KHR_draco_mesh_compression": {
                "bufferView": 0,
                "attributes": {"POSITION": ids[0], "TEXCOORD_0": ids[1], "COLOR_0": ids[2]}
            }}
        }]}],
        "nodes": [{"name": "Squeezed", "mesh": 0}],
        "scenes": [{"nodes": [0]}],
        "scene": 0
    });
    let (back, _) = import_json("draco", &g);
    assert!(
        back.notes.iter().any(|n| n.contains("Draco")),
        "{:?}",
        back.notes
    );
    let mesh = &back.scene.items[0].mesh;
    assert_eq!(mesh.faces.len(), 2);
    assert_eq!(mesh.vertices.len(), 4);
    for p in positions {
        let p = glam::DVec3::new(p[0].into(), p[1].into(), p[2].into());
        assert!(
            mesh.vertices.iter().any(|v| (*v - p).length() < 1e-3),
            "{p} not in {:?}",
            mesh.vertices
        );
    }
    // Each corner's UV and colour belong to its point, as in the plain
    // file (UV V turned over).
    let first = &mesh.uv_maps[UV_MAP];
    let colours_in = &mesh.attributes.corner_colors[COLOR_MAP];
    for (f, face) in mesh.faces.iter().enumerate() {
        for (c, &v) in face.vertices.iter().enumerate() {
            let at = mesh.vertices[v as usize];
            let k = positions
                .iter()
                .position(|p| (glam::DVec3::new(p[0].into(), p[1].into(), 0.) - at).length() < 1e-3)
                .unwrap();
            let want = DVec2::new(uvs[k][0].into(), 1. - f64::from(uvs[k][1]));
            let got = first[f][c].unwrap();
            assert!((got - want).length() < 1e-3, "{got} vs {want}");
            let colour = colours_in[f][c].unwrap();
            let want = glam::DVec4::from(colours[k].map(|b| f64::from(b) / 255.));
            assert!((colour - want).length() < 1e-6, "{colour} vs {want}");
        }
    }
}

/// EXT_texture_webp: a texture with only a WebP picture comes in, unpacked
/// as PNG (so the viewport, renderer and exporter can read it), with its
/// colours kept.
#[test]
fn webp_pictures_come_in_as_png() {
    let mut webp = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(2, 2, image::Rgba([10, 200, 30, 255]))
        .write_to(&mut webp, image::ImageFormat::WebP)
        .unwrap();
    let g = quad_gltf(
        json!([{"name": "W", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}]),
        |g| {
            g["extensionsUsed"] = json!(["EXT_texture_webp"]);
            g["extensionsRequired"] = json!(["EXT_texture_webp"]);
            g["images"] = json!([{"name": "leaf", "mimeType": "image/webp",
                "uri": data_uri("image/webp", webp.get_ref())}]);
            g["textures"] = json!([{"extensions": {"EXT_texture_webp": {"source": 0}}}]);
        },
    );
    let (back, dir) = import_json("webp", &g);
    let (_, layers) = group_of(&back.scene, "W");
    assert!(
        layers
            .iter()
            .any(|t| matches!(t.source, TextureSource::ImageMap { image: Some(_), .. })),
        "{:?}",
        back.notes
    );
    let unpacked: Vec<PathBuf> = fs::read_dir(dir.join("webp_textures"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(unpacked.len(), 1, "{unpacked:?}");
    assert_eq!(unpacked[0].extension().unwrap(), "png");
    let read = image::open(&unpacked[0]).unwrap().to_rgba8();
    assert_eq!(read.get_pixel(1, 1).0, [10, 200, 30, 255]);
}

/// KHR_texture_basisu: a texture with only a KTX2 picture (Basis
/// Universal's own test picture) comes in, transcoded to PNG.
#[test]
fn ktx2_pictures_come_in_as_png() {
    let ktx2 = include_bytes!("../../../operandi-basisu/testdata/kodim23.ktx2");
    let g = quad_gltf(
        json!([{"name": "K", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}]),
        |g| {
            g["extensionsUsed"] = json!(["KHR_texture_basisu"]);
            g["extensionsRequired"] = json!(["KHR_texture_basisu"]);
            g["images"] = json!([{"name": "parrots", "mimeType": "image/ktx2",
                "uri": data_uri("image/ktx2", ktx2)}]);
            g["textures"] = json!([{"extensions": {"KHR_texture_basisu": {"source": 0}}}]);
        },
    );
    let (back, dir) = import_json("ktx2", &g);
    let unpacked: Vec<PathBuf> = fs::read_dir(dir.join("ktx2_textures"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(unpacked.len(), 1, "{unpacked:?} {:?}", back.notes);
    assert_eq!(unpacked[0].extension().unwrap(), "png");
    let read = image::open(&unpacked[0]).unwrap().to_rgba8();
    let want = operandi_basisu::decode_ktx2(ktx2).unwrap();
    assert_eq!((read.width(), read.height()), (want.width, want.height));
    let operandi_basisu::Pixels::Rgba8(px) = want.pixels else {
        panic!("LDR expected")
    };
    assert_eq!(read.as_raw(), &px);
}

/// Files for the Khronos glTF Validator (CI, tools/gltf-validator): a
/// textured quad with instances, a camera and a spot light, a skinned,
/// morphed and animated strip, and a quad with material variants, each
/// exported as .glb and .gltf into
/// OPERANDI_GLTF_VALIDATE.
#[test]
#[ignore = "needs OPERANDI_GLTF_VALIDATE"]
fn exports_for_the_validator() {
    let out = PathBuf::from(std::env::var("OPERANDI_GLTF_VALIDATE").unwrap());
    fs::create_dir_all(&out).unwrap();
    let picture = png();
    let scene = quad_gltf(
        json!([{"name": "Wood", "pbrMetallicRoughness": {
            "baseColorTexture": {"index": 0},
            "metallicRoughnessTexture": {"index": 1, "texCoord": 1},
            "roughnessFactor": 0.5
        }, "normalTexture": {"index": 0},
           "extensions": {"KHR_materials_clearcoat": {"clearcoatFactor": 0.5}}}]),
        |g| {
            g["images"] = json!([
                {"name": "wood_albedo", "uri": data_uri("image/png", &picture)},
                {"uri": data_uri("image/png", &picture), "mimeType": "image/png"}
            ]);
            g["textures"] = json!([{"source": 0}, {"source": 1}]);
            g["nodes"] = json!([
                {"name": "Rig", "translation": [1, 2, 3], "children": [1, 2, 3, 4]},
                {"name": "A", "mesh": 0},
                {"name": "B", "mesh": 0, "scale": [2, 2, 2]},
                {"name": "Cam", "camera": 0},
                {"name": "Lamp", "extensions": {"KHR_lights_punctual": {"light": 0}}}
            ]);
            g["cameras"] = json!([{"type": "perspective", "perspective": {"yfov": 0.5, "znear": 0.1, "zfar": 50}}]);
            g["extensionsUsed"] = json!(["KHR_lights_punctual", "KHR_materials_clearcoat"]);
            g["extensions"] = json!({"KHR_lights_punctual": {"lights": [
                {"type": "spot", "intensity": 683, "spot": {"outerConeAngle": 0.5}}
            ]}});
        },
    );
    let strip = super::gltf_motion_tests::strip();
    for (name, g) in [
        ("scene", scene),
        ("strip", strip),
        ("variants", variants_gltf()),
    ] {
        let (back, _) = import_json(name, &g);
        let e = crate::Editor {
            scene: back.scene,
            ..Default::default()
        };
        let shown = e.evaluated(crate::evaluate::Purpose::Final);
        for format in [ExportFormat::Glb, ExportFormat::Gltf] {
            let ext = if format == ExportFormat::Glb {
                "glb"
            } else {
                "gltf"
            };
            export(&out.join(format!("{name}.{ext}")), &shown, format).unwrap();
        }
    }
}

/// The quad with variants "Red" and "Blue" over its default material.
fn variants_gltf() -> Value {
    quad_gltf(
        json!([
            {"name": "Paint", "pbrMetallicRoughness": {"baseColorFactor": [0.5, 0.5, 0.5, 1]}},
            {"name": "Red", "pbrMetallicRoughness": {"baseColorFactor": [1, 0, 0, 1]}},
            {"name": "Blue", "pbrMetallicRoughness": {"baseColorFactor": [0, 0, 1, 1]}}
        ]),
        |g| {
            g["meshes"][0]["primitives"][0]["extensions"] = json!({"KHR_materials_variants": {
                "mappings": [{"material": 1, "variants": [0]}, {"material": 2, "variants": [1]}]
            }});
            g["extensionsUsed"] = json!(["KHR_materials_variants"]);
            g["extensions"] = json!({"KHR_materials_variants": {
                "variants": [{"name": "Red"}, {"name": "Blue"}]
            }});
        },
    )
}

#[test]
fn material_variants_switch_and_round_trip() {
    let (back, dir) = import_json("variants", &variants_gltf());
    assert!(
        back.notes.iter().all(|n| !n.contains("variants")),
        "{:?}",
        back.notes
    );
    let tags = |s: &Scene| -> BTreeSet<String> {
        s.items
            .iter()
            .filter(|i| i.is_mesh())
            .flat_map(|i| {
                i.mesh
                    .open()
                    .faces
                    .iter()
                    .map(|f| f.material.clone())
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    assert_eq!(super::variant_names(&back.scene), ["Red", "Blue"]);
    assert_eq!(tags(&back.scene), BTreeSet::from(["Paint".to_owned()]));
    // Every variant's material is in the shader tree.
    for name in ["Paint", "Red", "Blue"] {
        group_of(&back.scene, name);
    }
    let mut e = crate::Editor {
        scene: back.scene,
        ..Default::default()
    };
    crate::command_line::run_line(&mut e, "operandi.gltf.variant Red")
        .unwrap()
        .unwrap();
    assert_eq!(tags(&e.scene), BTreeSet::from(["Red".to_owned()]));
    assert!(
        crate::command_line::run_line(&mut e, "operandi.gltf.variant Green")
            .unwrap()
            .is_err()
    );
    // Out with Red current: Red is the default, both variants mapped.
    let out = dir.join("again.gltf");
    export(
        &out,
        &e.evaluated(crate::evaluate::Purpose::Final),
        ExportFormat::Gltf,
    )
    .unwrap();
    let again = import(&out).unwrap().scene;
    assert_eq!(super::variant_names(&again), ["Red", "Blue"]);
    assert_eq!(tags(&again), BTreeSet::from(["Red".to_owned()]));
    let mut e = crate::Editor {
        scene: again,
        ..Default::default()
    };
    crate::command_line::run_line(&mut e, "operandi.gltf.variant Blue")
        .unwrap()
        .unwrap();
    assert_eq!(tags(&e.scene), BTreeSet::from(["Blue".to_owned()]));
    crate::command_line::run_line(&mut e, "operandi.gltf.variant")
        .unwrap()
        .unwrap();
    assert_eq!(tags(&e.scene), BTreeSet::from(["Red".to_owned()]));
}
