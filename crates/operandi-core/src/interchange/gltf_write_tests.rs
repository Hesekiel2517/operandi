//! glTF stage 1 export: hierarchy, instances, cameras, lights, texture
//! sets, colours and shader tree materials with pictures.
use super::gltf_material::{self, Channel, Flat, Notes, Read, Source, Textures, flat};
use super::gltf_scene::{COLOR_MAP, uv_map_name};
use super::*;
use crate::camera_light::LightKind;
use crate::shader_eval::{Expr, ImageLookup, Input, Principled};
use crate::shader_tree::{Filtering, NodeKind, TextureEffect};
use base64::Engine;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "operandi-gltf-write-{name}-{}-{n}",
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

fn png(rgba: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, 2, 2);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().unwrap();
        w.write_image_data(&rgba.repeat(4)).unwrap();
    }
    out
}

/// A quad with two UV sets and colours (as gltf_scene_tests builds it).
fn quad(materials: Value, extra: impl FnOnce(&mut Value)) -> Value {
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
    let mut g = json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": b.len(), "uri": data_uri("application/octet-stream", &b)}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 48},
            {"buffer": 0, "byteOffset": 48, "byteLength": 32},
            {"buffer": 0, "byteOffset": 80, "byteLength": 32},
            {"buffer": 0, "byteOffset": 112, "byteLength": 64},
            {"buffer": 0, "byteOffset": 176, "byteLength": 12}
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0]},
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

fn import_json(dir: &std::path::Path, g: &Value) -> Imported {
    let path = dir.join("in.gltf");
    fs::write(&path, serde_json::to_vec(g).unwrap()).unwrap();
    import(&path).unwrap()
}

fn export_json(dir: &std::path::Path, scene: &Scene) -> (Value, PathBuf) {
    let path = dir.join("out.gltf");
    export(&path, scene, ExportFormat::Gltf).unwrap();
    (
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap(),
        path,
    )
}

#[test]
fn the_hierarchy_round_trips_with_instances_cameras_and_lights() {
    let dir = scratch("tree");
    let g = quad(json!([{"name": "M"}]), |g| {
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
            {"type": "spot", "intensity": 683, "spot": {"innerConeAngle": 0.2, "outerConeAngle": 0.5}}
        ]}});
    });
    let first = import_json(&dir, &g);
    let (json, path) = export_json(&dir, &first.scene);
    assert_eq!(
        json["meshes"].as_array().unwrap().len(),
        1,
        "the instance shares the mesh"
    );
    assert_eq!(
        json["scenes"][0]["nodes"].as_array().unwrap().len(),
        1,
        "one root"
    );
    let back = import(&path).unwrap();
    let s = &back.scene;
    let by = |name: &str| s.items.iter().find(|i| i.name == name).unwrap();
    let rig = by("Rig");
    assert!(rig.is_group_locator());
    assert!((rig.transform.translation - DVec3::new(1., 2., 3.)).length() < 1e-6);
    let (a, b) = (by("A"), by("B"));
    assert_eq!(a.parent, Some(rig.id));
    assert!((a.transform.rotation.y - std::f64::consts::FRAC_PI_2).abs() < 1e-5);
    assert_eq!(b.instance_of, Some(a.id));
    assert!((b.transform.scale - DVec3::splat(2.)).length() < 1e-6);
    let c = by("Cam").camera.as_ref().unwrap();
    let fov = 2. * (c.film_height / 2. / c.focal_length).atan();
    assert!((fov - 0.5).abs() < 1e-6, "{fov}");
    let l = by("Lamp").light.as_ref().unwrap();
    assert_eq!(l.kind, LightKind::Spot);
    assert!((l.intensity - 1.).abs() < 1e-6);
    assert!((l.cone_angle - 1.).abs() < 1e-6);
    assert!((l.soft_edge - 0.3).abs() < 1e-6);
}

#[test]
fn texture_sets_and_colours_round_trip() {
    let dir = scratch("sets");
    let first = import_json(&dir, &quad(json!([{"name": "M"}]), |_| {}));
    let (json, path) = export_json(&dir, &first.scene);
    let attributes = &json["meshes"][0]["primitives"][0]["attributes"];
    assert!(attributes.get("TEXCOORD_1").is_some(), "{attributes}");
    assert!(attributes.get("COLOR_0").is_some());
    let back = import(&path).unwrap();
    let mesh = &back.scene.items[0].mesh;
    let (was, now) = (&first.scene.items[0].mesh, mesh);
    assert_eq!(now.uv_maps[&uv_map_name(1)], was.uv_maps[&uv_map_name(1)]);
    assert_eq!(now.uv_maps[UV_MAP], was.uv_maps[UV_MAP]);
    assert_eq!(
        now.attributes.corner_colors[COLOR_MAP],
        was.attributes.corner_colors[COLOR_MAP]
    );
}

#[test]
fn shader_tree_pictures_are_stored_in_the_file() {
    let dir = scratch("pictures");
    let g = quad(
        json!([{"name": "Wood", "pbrMetallicRoughness": {
            "baseColorTexture": {"index": 0},
            "metallicRoughnessTexture": {"index": 1, "texCoord": 1},
            "roughnessFactor": 0.5
        }, "normalTexture": {"index": 0}}]),
        |g| {
            g["images"] = json!([
                {"name": "albedo", "uri": data_uri("image/png", &png([200, 100, 50, 255]))},
                {"name": "orm", "uri": data_uri("image/png", &png([255, 128, 64, 255]))}
            ]);
            g["textures"] = json!([{"source": 0}, {"source": 1}]);
        },
    );
    let first = import_json(&dir, &g);
    let (json, path) = export_json(&dir, &first.scene);
    let m = &json["materials"][0];
    let pbr = &m["pbrMetallicRoughness"];
    assert!(pbr.get("baseColorTexture").is_some(), "{m}");
    let mr = &pbr["metallicRoughnessTexture"];
    assert_eq!(mr["texCoord"], json!(1), "{m}");
    assert!(
        (pbr["roughnessFactor"].as_f64().unwrap() - 0.5).abs() < 1e-9,
        "{json}"
    );
    assert!(m.get("normalTexture").is_some());
    // The ORM picture fits glTF's channels: stored as it is, not baked.
    let images = json["images"].as_array().unwrap();
    assert!(
        images
            .iter()
            .all(|i| !i["name"].as_str().unwrap().starts_with("baked")),
        "{images:?}"
    );
    assert!(
        images
            .iter()
            .all(|i| i["uri"].as_str().unwrap().starts_with("data:image/png"))
    );
    // And it reads back as the same layers.
    let back = import(&path).unwrap();
    let effects: Vec<TextureEffect> = back
        .scene
        .shader_tree
        .nodes
        .iter()
        .filter_map(|n| match &n.kind {
            NodeKind::Texture(t) => Some(t.effect),
            _ => None,
        })
        .collect();
    for e in [
        TextureEffect::DiffuseColor,
        TextureEffect::Metallic,
        TextureEffect::Roughness,
        TextureEffect::Normal,
    ] {
        assert!(effects.contains(&e), "{e:?} in {effects:?}");
    }
    // A GLB keeps the pictures in its binary chunk.
    let glb = dir.join("out.glb");
    export(&glb, &first.scene, ExportFormat::Glb).unwrap();
    let back = import(&glb).unwrap();
    assert!(
        back.notes.iter().any(|n| n.contains("unpacked")),
        "{:?}",
        back.notes
    );
}

/// Records what the material asks for.
#[derive(Default)]
struct Recorder {
    asked: Vec<Source>,
}
impl Textures for Recorder {
    fn texture(&mut self, source: Source, _: &Read) -> Option<usize> {
        self.asked.push(source);
        Some(self.asked.len() - 1)
    }
    fn texcoord(&self, _: Option<&str>) -> usize {
        0
    }
}

/// The default surface with `inputs` in place of its own.
fn surface(inputs: Vec<(Input, Expr)>) -> Principled {
    let ctx = crate::shader_eval::Context {
        item: 1,
        ancestors: &[],
        material: "",
        part: None,
        sets: &[],
        locators: &[],
    };
    let mut p = crate::shader_tree::ShaderTree::default()
        .evaluate(&ctx)
        .principled();
    p.inputs = inputs;
    p
}

fn picture(image: u64) -> Expr {
    Expr::ImageColor(Box::new(ImageLookup::uv(image, Filtering::Bilinear)))
}

#[test]
fn channels_that_dont_fit_are_baked() {
    // Roughness from the red channel and a constant metallic 1: glTF
    // needs roughness in green and metallic in blue of one picture.
    let p = surface(vec![
        (Input::Roughness, Expr::channel(picture(7), 0)),
        (Input::Metallic, Expr::scalar(1.)),
    ]);
    let mut r = Recorder::default();
    let mut used = Default::default();
    let mut notes = Notes::default();
    let m = gltf_material::material(&p, "M", &mut r, &mut used, &mut notes);
    let Source::Bake(ch) = &r.asked[0] else {
        panic!("{:?}", r.asked)
    };
    assert!(matches!(&ch[1], Channel::Read(read) if read.image == 7 && read.channel() == 0));
    assert_eq!(ch[2], Channel::Const(1.));
    let pbr = &m["pbrMetallicRoughness"];
    assert_eq!(pbr["metallicFactor"], json!(1.0));
    assert_eq!(pbr["roughnessFactor"], json!(1.0));
    // Roughness from green and metallic 0: the picture as it is.
    let p = surface(vec![
        (Input::Roughness, Expr::channel(picture(7), 1)),
        (Input::Metallic, Expr::scalar(0.)),
    ]);
    let mut r = Recorder::default();
    gltf_material::material(&p, "M", &mut r, &mut used, &mut notes);
    assert_eq!(r.asked[0], Source::Image(7));
}

#[test]
fn scale_and_bias_are_read_from_blends() {
    let tinted = Expr::times(Expr::Const([0.5, 1.0, 0.25]), picture(3));
    let Some(Flat::Picture(read)) = flat(&tinted) else {
        panic!()
    };
    assert_eq!((read.scale, read.bias), ([0.5, 1.0, 0.25], [0.; 3]));
    assert!(flat(&Expr::one_minus(picture(3))).is_some());
}

/// A texture transform with an offset comes in as the locator's Tile
/// Offset, draws there (the folded value adds it to the UVs) and goes
/// out as the same KHR_texture_transform.
#[test]
fn texture_offsets_round_trip_and_draw() {
    let dir = scratch("offset");
    let t = json!({"offset": [0.25, 0.125], "rotation": 0.5, "scale": [2.0, 3.0]});
    let g = quad(
        json!([{"name": "Tiles", "pbrMetallicRoughness": {
            "baseColorTexture": {"index": 0, "extensions": {"KHR_texture_transform": t}}
        }}]),
        |g| {
            g["images"] = json!([{"uri": data_uri("image/png", &png([200, 100, 50, 255]))}]);
            g["textures"] = json!([{"source": 0}]);
        },
    );
    let first = import_json(&dir, &g);
    assert!(
        !first.notes.iter().any(|n| n.contains("not shown")),
        "{:?}",
        first.notes
    );
    let locator = first
        .scene
        .items
        .iter()
        .find_map(|i| i.texture_locator())
        .expect("a texture locator");
    assert!(locator.tile_offset != [0.; 2]);
    // The export folds the tree, so the offset it writes is the one
    // the folded value (and so the viewport and the render) reads.
    let (json, _) = export_json(&dir, &first.scene);
    let out = &json["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["extensions"]["KHR_texture_transform"];
    let rotation = out["rotation"].as_f64().unwrap();
    assert!((rotation - 0.5).abs() < 1e-9, "{out}");
    for k in ["offset", "scale"] {
        for c in 0..2 {
            let (a, b) = (out[k][c].as_f64().unwrap(), t[k][c].as_f64().unwrap());
            assert!((a - b).abs() < 1e-9, "{k}: {out} vs {t}");
        }
    }
}
