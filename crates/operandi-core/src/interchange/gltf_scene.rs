//! glTF 2.0 import as a scene (glTF stage 1).
//!
//! The file's node tree comes in as items with their own local
//! transforms: a node with a mesh becomes a mesh item (its points in the
//! mesh's own space), a camera node a camera, a KHR_lights_punctual node a
//! light, any other node a Group Locator. A mesh that several nodes show
//! comes in once; the other nodes become its Mesh Instances. Only the top
//! items are turned to the scene's up axis.
//!
//! Each mesh keeps every texture coordinate set (`Texture`, `Texture 2`,
//! ...) and its first vertex colour set (`Color`) per polygon corner.
//! Points with identical positions are welded, as before.
//!
//! Materials: a material Operandi wrote (its settings in `extras`) comes
//! back exactly, as before. Any other material becomes a material group in
//! the shader tree with a Material and Image Map layers: the glTF material
//! is read as MaterialX's `gltf_pbr` inputs and goes through the same
//! OpenPBR table as a MaterialX file (`materialx::import::gltf_surface`).
//! Pictures inside the file (GLB or data URIs) are unpacked into a
//! `<name>_textures` folder beside it.
//!
//! The mapping follows the public glTF 2.0 specification and its Khronos
//! extensions; the order of decisions follows glTFKit's importer (MIT,
//! © 2026 Leonard Billeke, ported to Rust; docs/DEPENDENCIES.md).
//!
//! Compressed files (Draco, meshopt, quantized attributes) are made plain
//! first (gltf_buffers.rs); WebP and KTX2 pictures are unpacked as PNG
//! (EXR for HDR KTX2).
//!
//! Not yet (later glTF stages): skins, morph targets, animation,
//! KHR_materials_variants, points and lines.
use super::{RawFace, RawMesh, UV_MAP, build_mesh, gltf_buffers, gltf_io};

#[path = "gltf_motion.rs"]
mod motion;
use crate::camera_light::{FilmFit, LightKind, LightSettings, Projection};
use crate::materialx::import::{Img, Src, gltf_surface, surface_preset};
use crate::shader_tree::BlendMode;
use crate::{Result, RotationOrder, Scene, Transform};
use glam::{DMat3, DMat4, DQuat, DVec2, DVec3, DVec4};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Extensions a file may require that this reader understands. Files
/// requiring anything else are refused with the extension's name.
const UNDERSTOOD: &[&str] = &[
    "EXT_mesh_gpu_instancing",
    "EXT_meshopt_compression",
    "KHR_draco_mesh_compression",
    "KHR_lights_punctual",
    "KHR_mesh_quantization",
    "KHR_meshopt_compression",
    "KHR_materials_anisotropy",
    "KHR_materials_clearcoat",
    "KHR_materials_dispersion",
    "KHR_materials_emissive_strength",
    "KHR_materials_ior",
    "KHR_materials_iridescence",
    "KHR_materials_pbrSpecularGlossiness",
    "KHR_materials_sheen",
    "KHR_materials_specular",
    "KHR_materials_transmission",
    "KHR_materials_unlit",
    "KHR_materials_variants",
    "KHR_materials_volume",
    "KHR_texture_transform",
    "EXT_texture_webp",
    "KHR_texture_basisu",
];

/// The Mesh Stack step that dials in a morph target.
const MORPH_INFLUENCE: &str = "deform.morphInfluence.item";

/// The vertex colour map an import makes from COLOR_0.
pub const COLOR_MAP: &str = "Color";

/// Watts per lumen at 555 nm: glTF lights are photometric (candela, lux),
/// Cycles' are radiometric (the same factor Blender's glTF importer uses).
const LUMENS_PER_WATT: f64 = 683.0;

/// The name of texture coordinate set `n` (0 = the primitive UV map).
pub fn uv_map_name(n: usize) -> String {
    if n == 0 {
        UV_MAP.to_owned()
    } else {
        format!("{UV_MAP} {}", n + 1)
    }
}

/// Read a glTF or GLB file into a new scene.
pub(super) fn import(
    bytes: &[u8],
    path: &Path,
    turn: DMat3,
    notes: &mut Vec<String>,
) -> Result<Scene> {
    let folder = path.parent();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Mesh".into());
    let (json, blob) = split(bytes)?;
    let mut root: Value =
        serde_json::from_slice(&json).map_err(|e| format!("Invalid glTF: {e}"))?;
    // The gltf crate refuses required extensions it doesn't know itself;
    // this reader checks them (most are read from the JSON below).
    let required: Vec<String> = root
        .get("extensionsRequired")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let missing: Vec<&str> = required
        .iter()
        .map(String::as_str)
        .filter(|e| !UNDERSTOOD.contains(e))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "The glTF file needs {}, which Operandi can't read yet",
            missing.join(", ")
        ));
    }
    if let Some(o) = root.as_object_mut() {
        o.remove("extensionsRequired");
    }
    // A texture with only an extension's picture (WebP, KTX2) names it as
    // its source, so the file parses; `image` tells the two apart.
    if let Some(textures) = root.get_mut("textures").and_then(Value::as_array_mut) {
        for t in textures {
            if t.get("source").is_none()
                && let Some(s) = ["EXT_texture_webp", "KHR_texture_basisu"]
                    .iter()
                    .find_map(|e| t.pointer(&format!("/extensions/{e}/source")).cloned())
            {
                t["source"] = s;
            }
        }
    }
    // Read before the buffers are made plain (that turns them to floats).
    let quantized = quantized_uv_sets(&root);
    let prepared = gltf_buffers::prepare(&mut root, blob, folder)?;
    if prepared.decoded_views > 0 {
        notes.push(format!(
            "{} meshopt-compressed buffer view(s) decoded",
            prepared.decoded_views
        ));
    }
    if prepared.draco_primitives > 0 {
        notes.push(format!(
            "{} Draco-compressed primitive(s) decoded",
            prepared.draco_primitives
        ));
    }
    let buffers = prepared.buffers;
    let parsed: gltf::json::Root =
        serde_json::from_value(root.clone()).map_err(|e| format!("Invalid glTF: {e}"))?;
    let document = gltf::Document::from_json(parsed).map_err(|e| format!("Invalid glTF: {e}"))?;
    let mut reader = Reader {
        root: &root,
        document: &document,
        buffers: &buffers,
        folder: folder.map(Path::to_path_buf).unwrap_or_default(),
        textures: path.with_file_name(format!("{stem}_textures")),
        stem,
        scene: Scene::default(),
        pictures: HashMap::new(),
        unpacked: 0,
        tags: HashMap::new(),
        built: HashMap::new(),
        notes: BTreeSet::new(),
        skipped_primitives: 0,
        first_mesh: None,
        groups: HashMap::new(),
        coloured: BTreeSet::new(),
        uv_bake: HashMap::new(),
        baking: BTreeMap::new(),
        quantized,
        node_items: HashMap::new(),
        skin_points: HashMap::new(),
        morph_names: HashMap::new(),
        variants: HashMap::new(),
    };
    reader.read(turn)?;
    let Reader {
        scene,
        notes: more,
        skipped_primitives,
        unpacked,
        textures,
        ..
    } = reader;
    if skipped_primitives > 0 {
        notes.push(format!(
            "Skipped {skipped_primitives} glTF point/line primitive(s)"
        ));
    }
    if unpacked > 0 {
        notes.push(format!(
            "{unpacked} picture(s) unpacked from the file into {}",
            textures.display()
        ));
    }
    notes.extend(more);
    if !scene
        .items
        .iter()
        .any(|i| i.is_mesh() && !i.mesh.faces.is_empty())
    {
        return Err("The file has no polygons to import; current document preserved".into());
    }
    scene.validate()?;
    Ok(scene)
}

/// A GLB's JSON and binary chunks, or a .gltf's text.
fn split(bytes: &[u8]) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
    if bytes.starts_with(b"glTF") {
        let glb = gltf::Glb::from_slice(bytes).map_err(|e| format!("Invalid GLB: {e}"))?;
        Ok((glb.json.into_owned(), glb.bin.map(|b| b.into_owned())))
    } else {
        Ok((bytes.to_vec(), None))
    }
}

struct Reader<'a> {
    root: &'a Value,
    document: &'a gltf::Document,
    buffers: &'a [Vec<u8>],
    folder: PathBuf,
    /// Where pictures inside the file are unpacked.
    textures: PathBuf,
    stem: String,
    scene: Scene,
    /// Image index → its picture file (`None`: it couldn't be had).
    pictures: HashMap<usize, Option<PathBuf>>,
    unpacked: usize,
    /// Material index → its polygon tag.
    tags: HashMap<usize, String>,
    /// Mesh index → the item that holds it (the others are instances).
    built: HashMap<usize, u64>,
    notes: BTreeSet<String>,
    skipped_primitives: usize,
    first_mesh: Option<u64>,
    /// Polygon tag → the material group the import made for it.
    groups: HashMap<String, u64>,
    /// Tags whose group multiplies the base colour by COLOR_0.
    coloured: BTreeSet<String>,
    /// Material index → texture sets whose one shared texture transform
    /// is put into the UVs of its polygons (see `uniform_transforms`).
    uv_bake: HashMap<usize, BTreeMap<usize, UvAffine>>,
    /// The sets of the material being read whose transform is baked.
    baking: BTreeMap<usize, UvAffine>,
    /// (material, texture set) pairs some primitive stores as integers.
    quantized: BTreeSet<(usize, usize)>,
    /// Node index → the item it became.
    node_items: HashMap<usize, u64>,
    /// Mesh index → each built point's skin influences (joint slot in the
    /// node's skin, weight), for meshes with JOINTS_0 / WEIGHTS_0.
    skin_points: HashMap<usize, Vec<Vec<(u16, f64)>>>,
    /// Mesh index → its morph targets' map names, in target order.
    morph_names: HashMap<usize, Vec<String>>,
    /// Mesh index → its material variants (gltf_variants.rs).
    variants: HashMap<usize, super::Variants>,
}

impl Reader<'_> {
    fn read(&mut self, turn: DMat3) -> Result<()> {
        let roots: Vec<gltf::Node> = match self
            .document
            .default_scene()
            .or_else(|| self.document.scenes().next())
        {
            Some(scene) => scene.nodes().collect(),
            None => Vec::new(),
        };
        let turn = DMat4::from_mat3(turn);
        if roots.is_empty() {
            // No scene: every mesh at the origin.
            for mesh in self.document.meshes() {
                let id = self.mesh_item(&mesh, None)?;
                self.place(id, None, turn);
            }
        } else {
            let mut seen = BTreeSet::new();
            let mut visit: Vec<(gltf::Node, Option<u64>)> =
                roots.into_iter().rev().map(|n| (n, None)).collect();
            while let Some((node, parent)) = visit.pop() {
                if !seen.insert(node.index()) || seen.len() > 1_000_000 {
                    return Err("glTF node tree is too large or cyclic".into());
                }
                let id = self.node_item(&node)?;
                self.node_items.insert(node.index(), id);
                let local = node_matrix(&node);
                let m = if parent.is_none() {
                    turn * local
                } else {
                    local
                };
                self.place(id, parent, m);
                visit.extend(
                    node.children()
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .map(|c| (c, Some(id))),
                );
            }
        }
        // Skins need every node placed; animation keys need the skins'
        // setup values.
        self.skins()?;
        self.animations(turn)?;
        self.scene.select_item(self.first_mesh);
        Ok(())
    }

    /// The item a node becomes (a mesh's camera or light goes under it).
    fn node_item(&mut self, node: &gltf::Node) -> Result<u64> {
        let name = node.name().map(str::to_owned);
        let instancing = self
            .root
            .pointer(&format!(
                "/nodes/{}/extensions/EXT_mesh_gpu_instancing/attributes",
                node.index()
            ))
            .cloned();
        let id = if let (Some(mesh), Some(attributes)) = (node.mesh(), instancing) {
            // EXT_mesh_gpu_instancing: the node holds its copies, each a
            // Mesh Instance placed by its own transform.
            let id = self.scene.add_group_locator_named(name.clone())?;
            let label = name.clone().or(mesh.name().map(str::to_owned));
            let places = self.instance_matrices(&attributes)?;
            for (k, m) in places.into_iter().enumerate() {
                let copy = self.mesh_item(
                    &mesh,
                    Some(format!(
                        "{} {}",
                        label.as_deref().unwrap_or("Instance"),
                        k + 1
                    )),
                )?;
                self.place(copy, Some(id), m);
            }
            if let Some(lens) = self.lens(node)? {
                self.place(lens, Some(id), DMat4::IDENTITY);
            }
            id
        } else if let Some(mesh) = node.mesh() {
            let id = self.mesh_item(&mesh, name.clone())?;
            // A node's own morph weights win over its mesh's.
            if let Some(w) = node.weights()
                && self.built.get(&mesh.index()) == Some(&id)
            {
                self.set_morph_weights(id, &w.iter().map(|&w| f64::from(w)).collect::<Vec<_>>());
            }
            // A camera or light on a mesh node goes under the mesh item.
            if let Some(lens) = self.lens(node)? {
                self.place(lens, Some(id), DMat4::IDENTITY);
            }
            id
        } else if let Some(lens) = self.lens(node)? {
            lens
        } else {
            self.scene.add_group_locator_named(name.clone())?
        };
        if let Some(name) = name.filter(|n| !n.trim().is_empty())
            && let Some(item) = self.scene.items.iter_mut().rev().find(|i| i.id == id)
        {
            item.name = name;
        }
        Ok(id)
    }

    /// The copies' local matrices from EXT_mesh_gpu_instancing's
    /// TRANSLATION, ROTATION and SCALE accessors.
    fn instance_matrices(&mut self, attributes: &Value) -> Result<Vec<DMat4>> {
        let read = |this: &Self, key: &str, width: usize| -> Result<Option<Vec<Vec<f64>>>> {
            match attributes.get(key).and_then(Value::as_u64) {
                Some(a) => this.accessor_floats(a as usize, width).map(Some),
                None => Ok(None),
            }
        };
        let t = read(self, "TRANSLATION", 3)?;
        let r = read(self, "ROTATION", 4)?;
        let s = read(self, "SCALE", 3)?;
        let count = [&t, &r, &s]
            .iter()
            .filter_map(|v| v.as_ref().map(Vec::len))
            .max()
            .unwrap_or(0);
        const MAX: usize = 10_000;
        if count > MAX {
            self.notes.insert(format!(
                "Only the first {MAX} of {count} GPU instances came in"
            ));
        }
        Ok((0..count.min(MAX))
            .map(|k| {
                let get = |v: &Option<Vec<Vec<f64>>>| v.as_ref().and_then(|v| v.get(k)).cloned();
                let tr = get(&t).map_or(DVec3::ZERO, |v| DVec3::new(v[0], v[1], v[2]));
                let ro = get(&r).map_or(DQuat::IDENTITY, |v| {
                    normalized(DQuat::from_xyzw(v[0], v[1], v[2], v[3]))
                });
                let sc = get(&s).map_or(DVec3::ONE, |v| DVec3::new(v[0], v[1], v[2]));
                DMat4::from_scale_rotation_translation(sc, ro, tr)
            })
            .collect())
    }

    /// An accessor's elements as rows of `width` numbers.
    fn accessor_floats(&self, index: usize, width: usize) -> Result<Vec<Vec<f64>>> {
        let (values, w) = gltf_buffers::accessor_values(self.root, self.buffers, index)?;
        if w != width {
            return Err(format!("glTF accessor {index} has the wrong shape"));
        }
        Ok(values.chunks_exact(w).map(<[f64]>::to_vec).collect())
    }

    fn place(&mut self, id: u64, parent: Option<u64>, m: DMat4) {
        if let Some(item) = self.scene.items.iter_mut().rev().find(|i| i.id == id) {
            item.parent = parent;
            item.transform = transform(m, &mut self.notes);
        }
    }

    /// A node's camera or KHR_lights_punctual light as an item.
    fn lens(&mut self, node: &gltf::Node) -> Result<Option<u64>> {
        let json = self
            .root
            .pointer(&format!("/nodes/{}", node.index()))
            .cloned()
            .unwrap_or(Value::Null);
        if let Some(c) = json.get("camera").and_then(Value::as_u64) {
            let camera = self
                .root
                .pointer(&format!("/cameras/{c}"))
                .ok_or_else(|| format!("glTF node {} names a missing camera", node.index()))?;
            let settings = camera_settings(camera);
            let id = self.scene.add_camera(settings, Transform::default())?;
            self.name(id, camera.get("name").and_then(Value::as_str));
            return Ok(Some(id));
        }
        if let Some(l) = json
            .pointer("/extensions/KHR_lights_punctual/light")
            .and_then(Value::as_u64)
        {
            let light = self
                .root
                .pointer(&format!("/extensions/KHR_lights_punctual/lights/{l}"))
                .ok_or_else(|| format!("glTF node {} names a missing light", node.index()))?;
            let Some(settings) = light_settings(light, &mut self.notes) else {
                return Ok(None);
            };
            let id = self.scene.add_light(settings, Transform::default())?;
            self.name(id, light.get("name").and_then(Value::as_str));
            return Ok(Some(id));
        }
        Ok(None)
    }

    fn name(&mut self, id: u64, name: Option<&str>) {
        if let Some(name) = name.filter(|n| !n.trim().is_empty())
            && let Some(item) = self.scene.items.iter_mut().rev().find(|i| i.id == id)
        {
            item.name = name.to_owned();
        }
    }

    /// A mesh item for `mesh`: its own mesh the first time, an instance of
    /// the first item after that.
    fn mesh_item(&mut self, mesh: &gltf::Mesh, name: Option<String>) -> Result<u64> {
        let label = name
            .clone()
            .or(mesh.name().map(str::to_owned))
            .unwrap_or_else(|| format!("{} {}", self.stem, mesh.index() + 1));
        self.scene.new_mesh_named(Some(label))?;
        let id = self.scene.items.last().expect("new_mesh added an item").id;
        match self.built.get(&mesh.index()) {
            Some(&first) => {
                let shared = self.scene.item(first).map(|i| i.mesh.clone());
                let item = self.scene.items.last_mut().expect("just added");
                if let Some(slot) = shared {
                    item.mesh = slot;
                }
                item.instance_of = Some(first);
            }
            None => {
                // Building the mesh makes its materials, whose texture
                // locators are items too: find this one by its id.
                let built = self.mesh(mesh)?;
                let item = self
                    .scene
                    .items
                    .iter_mut()
                    .rev()
                    .find(|i| i.id == id)
                    .expect("just added");
                if let Some(m) = built {
                    item.mesh = m.into();
                }
                self.built.insert(mesh.index(), id);
                if item.mesh.faces.is_empty() {
                    self.notes.insert(format!("{}: no polygons", item.name));
                } else {
                    self.first_mesh.get_or_insert(id);
                }
                if let Some(v) = self.variants.get(&mesh.index())
                    && let Some(item) = self.scene.item_mut(id)
                {
                    v.store(item);
                }
                if let Some(names) = self.morph_names.get(&mesh.index()).cloned() {
                    let weights: Vec<f64> = mesh
                        .weights()
                        .unwrap_or_default()
                        .iter()
                        .map(|&w| f64::from(w))
                        .collect();
                    self.morph_steps(id, &names, &weights);
                }
            }
        }
        Ok(id)
    }

    /// The mesh in its own space: welded points, triangles with every
    /// texture coordinate set and the first colour set per corner.
    fn mesh(&mut self, mesh: &gltf::Mesh) -> Result<Option<crate::Mesh>> {
        let name = mesh
            .name()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{} {}", self.stem, mesh.index() + 1));
        let mut raw = RawMesh {
            name: name.clone(),
            ..Default::default()
        };
        // Points weld by position, and by morph offsets and skin weights
        // too, so a seam that moves apart in a morph or a skin stays two
        // points.
        let mut weld: HashMap<Vec<u64>, u32> = HashMap::new();
        let target_names = self.target_names(mesh);
        // Per raw point: each target's offset; its skin influences.
        let mut morphs: Vec<Vec<DVec3>> = vec![Vec::new(); target_names.len()];
        let mut skin: Vec<Vec<(u16, f64)>> = Vec::new();
        let mut skinned = false;
        // Per face: texture sets 1.. and the colour, kept beside `raw`
        // (build_mesh keeps every face whose three corners differ).
        let mut more_uvs: BTreeMap<usize, Vec<Option<[DVec2; 3]>>> = BTreeMap::new();
        let mut colours: Vec<Option<[DVec4; 3]>> = Vec::new();
        // Per face: its part, for primitives with material variants.
        let mut parts: Vec<Option<String>> = Vec::new();
        let mut variants = super::Variants::default();
        for primitive in mesh.primitives() {
            use gltf::mesh::Mode;
            if !matches!(
                primitive.mode(),
                Mode::Triangles | Mode::TriangleStrip | Mode::TriangleFan
            ) {
                self.skipped_primitives += 1;
                continue;
            }
            let buffers = self.buffers;
            let reader = primitive.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<DVec3> = positions
                .map(|p| DVec3::from_array(p.map(f64::from)))
                .collect();
            // Morph targets: position offsets per vertex (normals and
            // tangents follow from the moved points).
            let offsets: Vec<Vec<DVec3>> = reader
                .read_morph_targets()
                .take(target_names.len())
                .map(|(p, _, _)| {
                    let mut v: Vec<DVec3> = p
                        .map(|p| p.map(|o| DVec3::from_array(o.map(f64::from))).collect())
                        .unwrap_or_default();
                    v.resize(positions.len(), DVec3::ZERO);
                    v
                })
                .collect();
            // Skin influences from JOINTS_n / WEIGHTS_n.
            let mut influences: Vec<Vec<(u16, f64)>> = vec![Vec::new(); positions.len()];
            for set in 0..4 {
                let (Some(j), Some(w)) = (reader.read_joints(set), reader.read_weights(set)) else {
                    break;
                };
                skinned = true;
                for ((slot, j), w) in influences.iter_mut().zip(j.into_u16()).zip(w.into_f32()) {
                    for (j, w) in j.into_iter().zip(w) {
                        if w > 0.0 {
                            slot.push((j, f64::from(w)));
                        }
                    }
                }
            }
            let points: Vec<u32> = positions
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    let mut key: Vec<u64> = w.to_array().map(f64::to_bits).to_vec();
                    for o in &offsets {
                        key.extend(o[i].to_array().map(f64::to_bits));
                    }
                    for (j, wt) in &influences[i] {
                        key.push(u64::from(*j));
                        key.push(wt.to_bits());
                    }
                    let next = raw.points.len() as u32;
                    *weld.entry(key).or_insert_with(|| {
                        raw.points.push(*w);
                        for (t, list) in morphs.iter_mut().enumerate() {
                            list.push(offsets.get(t).map_or(DVec3::ZERO, |o| o[i]));
                        }
                        skin.push(influences[i].clone());
                        next
                    })
                })
                .collect();
            let normals: Option<Vec<[f32; 3]>> = reader.read_normals().map(Iterator::collect);
            let mut sets: Vec<Vec<[f32; 2]>> = Vec::new();
            while let Some(t) = reader.read_tex_coords(sets.len() as u32) {
                sets.push(t.into_f32().collect());
                if sets.len() >= 8 {
                    break;
                }
            }
            let colour: Option<Vec<[f32; 4]>> =
                reader.read_colors(0).map(|c| c.into_rgba_f32().collect());
            let indices: Vec<u32> = match reader.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..points.len() as u32).collect(),
            };
            let tris: Vec<[u32; 3]> = match primitive.mode() {
                Mode::Triangles => indices.as_chunks::<3>().0.to_vec(),
                Mode::TriangleStrip => (0..indices.len().saturating_sub(2))
                    .map(|i| {
                        if i % 2 == 0 {
                            [indices[i], indices[i + 1], indices[i + 2]]
                        } else {
                            [indices[i + 1], indices[i], indices[i + 2]]
                        }
                    })
                    .collect(),
                _ => (1..indices.len().saturating_sub(1))
                    .map(|i| [indices[0], indices[i], indices[i + 1]])
                    .collect(),
            };
            let material = self.tag(&primitive.material())?;
            let part = self.variant_part(mesh, &primitive, &material, &mut variants)?;
            if colour.is_some() {
                self.colour_layer(&material)?;
            }
            let bake = primitive
                .material()
                .index()
                .and_then(|m| self.uv_bake.get(&m))
                .cloned()
                .unwrap_or_default();
            let flip = |u: [f32; 2]| DVec2::new(f64::from(u[0]), 1.0 - f64::from(u[1]));
            for t in tris {
                if t.iter().any(|&i| i as usize >= points.len()) {
                    return Err(format!("glTF mesh '{name}' has an index out of range"));
                }
                let corners = t.map(|i| points[i as usize]);
                // A triangle with a repeated (welded) point has no area to
                // keep; skipping it here keeps faces and maps in step.
                if corners[0] == corners[1] || corners[1] == corners[2] || corners[0] == corners[2]
                {
                    continue;
                }
                let smooth = normals.as_ref().is_some_and(|n| {
                    let get = |i: u32| n.get(i as usize).copied().unwrap_or_default();
                    get(t[0]) != get(t[1]) || get(t[0]) != get(t[2])
                });
                let corner_uv = |n: usize, set: &Vec<[f32; 2]>| -> Option<[DVec2; 3]> {
                    let m = bake.get(&n);
                    let get = |i: u32| -> Option<DVec2> {
                        let uv = *set.get(i as usize)?;
                        let p = match m {
                            Some(m) => m.apply(uv),
                            None => uv,
                        };
                        Some(flip(p))
                    };
                    Some([get(t[0])?, get(t[1])?, get(t[2])?])
                };
                let face = raw.faces.len();
                parts.push(part.clone());
                raw.faces.push(RawFace {
                    vertices: corners.to_vec(),
                    uv: sets
                        .first()
                        .and_then(|s| corner_uv(0, s))
                        .map(|u| u.to_vec()),
                    material: material.clone(),
                    smooth,
                });
                for (n, set) in sets.iter().enumerate().skip(1) {
                    let rows = more_uvs.entry(n).or_default();
                    rows.resize(face, None);
                    rows.push(corner_uv(n, set));
                }
                if let Some(c) = &colour {
                    colours.resize(face, None);
                    let get = |i: u32| {
                        c.get(i as usize)
                            .map(|v| DVec4::from_array(v.map(f64::from)))
                    };
                    colours.push(match (get(t[0]), get(t[1]), get(t[2])) {
                        (Some(a), Some(b), Some(c)) => Some([a, b, c]),
                        _ => None,
                    });
                }
            }
        }
        let faces = raw.faces.len();
        // build_mesh keeps only points some polygon uses, in order: the
        // same renumbering for the morph offsets and skin weights.
        let mut used = vec![false; raw.points.len()];
        for f in &raw.faces {
            for &v in &f.vertices {
                used[v as usize] = true;
            }
        }
        let kept: Vec<usize> = (0..used.len()).filter(|&i| used[i]).collect();
        let mut notes = Vec::new();
        let built = build_mesh(raw, &mut notes)?;
        self.notes.extend(notes);
        let Some(mut built) = built else {
            return Ok(None);
        };
        if built.faces.len() != faces {
            // build_mesh dropped a face after all: leave the extra maps out
            // rather than put them on the wrong polygons.
            self.notes
                .insert(format!("{name}: extra UV and colour sets left out"));
            return Ok(Some(built));
        }
        for (n, mut rows) in more_uvs {
            rows.resize(faces, None);
            if rows.iter().any(Option::is_some) {
                built.uv_maps.insert(
                    uv_map_name(n),
                    rows.into_iter()
                        .map(|r| match r {
                            Some(c) => c.map(Some).to_vec(),
                            None => vec![None; 3],
                        })
                        .collect(),
                );
            }
        }
        if !variants.parts.is_empty() {
            for (face, part) in built.faces.iter_mut().zip(parts) {
                face.part = part;
            }
            self.variants.insert(mesh.index(), variants);
        }
        if colours.iter().any(Option::is_some) {
            colours.resize(faces, None);
            built.attributes.corner_colors.insert(
                COLOR_MAP.into(),
                colours
                    .into_iter()
                    .map(|r| match r {
                        Some(c) => c.map(Some).to_vec(),
                        None => vec![None; 3],
                    })
                    .collect(),
            );
        }
        if built.vertices.len() == kept.len() {
            for (t, name) in target_names.iter().enumerate() {
                let map: BTreeMap<u32, DVec3> = kept
                    .iter()
                    .enumerate()
                    .filter_map(|(new, &old)| {
                        let o = morphs[t][old];
                        (o != DVec3::ZERO).then_some((new as u32, o))
                    })
                    .collect();
                built.attributes.relative_morphs.insert(name.clone(), map);
            }
            if skinned {
                self.skin_points.insert(
                    mesh.index(),
                    kept.iter().map(|&old| skin[old].clone()).collect(),
                );
            }
            if !target_names.is_empty() {
                self.morph_names.insert(mesh.index(), target_names);
            }
        } else if skinned || !target_names.is_empty() {
            self.notes
                .insert(format!("{name}: morph targets and skin weights left out"));
        }
        built.validate().map_err(|e| format!("{name}: {e}"))?;
        Ok(Some(built))
    }

    /// A primitive's polygon part when it has material variants
    /// (KHR_materials_variants), its variants' material tags added to
    /// `variants` (`material`: its default tag).
    fn variant_part(
        &mut self,
        mesh: &gltf::Mesh,
        primitive: &gltf::Primitive,
        material: &str,
        variants: &mut super::Variants,
    ) -> Result<Option<String>> {
        let Some(mappings) = self
            .root
            .pointer(&format!(
                "/meshes/{}/primitives/{}/extensions/KHR_materials_variants/mappings",
                mesh.index(),
                primitive.index()
            ))
            .and_then(Value::as_array)
            .cloned()
        else {
            return Ok(None);
        };
        let names: Vec<String> = self
            .root
            .pointer("/extensions/KHR_materials_variants/variants")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .enumerate()
                    .map(|(i, v)| {
                        v.get("name")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|n| !n.is_empty())
                            .map_or_else(|| format!("Variant {}", i + 1), str::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let part = format!("glTF Primitive {}", primitive.index() + 1);
        let mut entry = BTreeMap::from([(String::new(), material.to_owned())]);
        for m in mappings {
            let Some(material) = m
                .get("material")
                .and_then(Value::as_u64)
                .and_then(|i| self.document.materials().nth(i as usize))
            else {
                continue;
            };
            let tag = self.tag(&material)?;
            for v in m
                .get("variants")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(name) = v.as_u64().and_then(|i| names.get(i as usize)) {
                    entry.insert(name.clone(), tag.clone());
                }
            }
        }
        variants.variants = names;
        variants.parts.insert(part.clone(), entry);
        Ok(Some(part))
    }

    /// Sets the strengths of mesh item `id`'s Morph Influence steps, in
    /// target order.
    fn set_morph_weights(&mut self, id: u64, weights: &[f64]) {
        use crate::mesh_stack::OpKind;
        let Some(stack) = self.scene.item_mut(id).and_then(|i| i.mesh_stack.as_mut()) else {
            return;
        };
        let steps = stack.ops.iter_mut().filter_map(|o| match &mut o.kind {
            OpKind::Op { type_id, values } if type_id == MORPH_INFLUENCE => Some(values),
            _ => None,
        });
        for (values, w) in steps.zip(weights) {
            values["strength"] = serde_json::json!(w);
        }
    }

    /// A mesh's morph target names: its `extras.targetNames` where given,
    /// else "Morph 1", "Morph 2"..., made unique.
    fn target_names(&self, mesh: &gltf::Mesh) -> Vec<String> {
        let count = mesh
            .primitives()
            .map(|p| p.morph_targets().count())
            .max()
            .unwrap_or(0);
        let given = self
            .root
            .pointer(&format!("/meshes/{}/extras/targetNames", mesh.index()))
            .and_then(Value::as_array);
        let mut out: Vec<String> = Vec::with_capacity(count);
        for t in 0..count {
            let base = given
                .and_then(|g| g.get(t))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map_or_else(|| format!("Morph {}", t + 1), str::to_owned);
            let mut name = base.clone();
            let mut n = 2;
            while out.contains(&name) {
                name = format!("{base} {n}");
                n += 1;
            }
            out.push(name);
        }
        out
    }

    /// One Morph Influence step per morph target at the bottom of mesh
    /// item `id`'s stack, at the glTF default weights (node weights over
    /// mesh weights), so each target can be dialled in.
    fn morph_steps(&mut self, id: u64, names: &[String], weights: &[f64]) {
        use crate::mesh_stack::{MeshOp, MeshStack, OpKind};
        let Some(item) = self.scene.item_mut(id) else {
            return;
        };
        let stack = item.mesh_stack.get_or_insert_with(MeshStack::default);
        for (t, name) in names.iter().enumerate() {
            let id = stack.next_id;
            stack.next_id += 1;
            stack.ops.push(MeshOp {
                id,
                enabled: true,
                kind: OpKind::Op {
                    type_id: MORPH_INFLUENCE.into(),
                    values: serde_json::json!({
                        "mapName": name,
                        "strength": weights.get(t).copied().unwrap_or(0.0),
                    }),
                },
                selection: None,
                selops: Vec::new(),
                falloffs: Vec::new(),
            });
        }
    }

    /// glTF multiplies the base colour by COLOR_0: a Vertex Map Texture of
    /// the colour map, Multiply, at the top of the tag's material group
    /// (a mesh without the map gives it alpha 0: no effect).
    fn colour_layer(&mut self, tag: &str) -> Result<()> {
        use crate::shader_tree::{NewLayer, NodeKind, TextureEffect, TextureSource};
        use crate::vertex_map_texture::{VertexMapKind, VertexMapRef};
        let Some(&group) = self.groups.get(tag) else {
            return Ok(());
        };
        if !self.coloured.insert(tag.to_owned()) {
            return Ok(());
        }
        let tree = &mut self.scene.shader_tree;
        let id = tree.add(NewLayer::VertexMap, Some(group))?;
        if let Some(node) = tree.nodes.iter_mut().find(|n| n.id == id) {
            node.name = "Vertex Colors".into();
            node.layer.blend = BlendMode::Multiply;
            if let NodeKind::Texture(t) = &mut node.kind {
                t.effect = TextureEffect::DiffuseColor;
                if let TextureSource::VertexMap { map, .. } = &mut t.source {
                    *map = Some(VertexMapRef {
                        name: COLOR_MAP.into(),
                        kind: VertexMapKind::Color,
                    });
                }
            }
        }
        Ok(())
    }

    /// The polygon tag for a primitive's material, made the first time.
    fn tag(&mut self, material: &gltf::Material) -> Result<String> {
        let Some(index) = material.index() else {
            return Ok(String::new());
        };
        if let Some(tag) = self.tags.get(&index) {
            return Ok(tag.clone());
        }
        let mut tag = material
            .name()
            .map(str::to_owned)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| format!("Material {}", index + 1));
        if self.tags.values().any(|t| *t == tag) {
            tag = format!("{tag} ({})", index + 1);
        }
        self.tags.insert(index, tag.clone());
        let key = gltf_io::material_key(&tag).to_owned();
        let json = self
            .root
            .pointer(&format!("/materials/{index}"))
            .cloned()
            .unwrap_or(Value::Null);
        // A material Operandi wrote comes back as it was.
        if json.pointer("/extras/operandi").is_some()
            || json.pointer("/extras/operandiPlaceholder").is_some()
        {
            if let Some(settings) = gltf_io::read_material(material) {
                self.scene.materials.insert(key, settings);
            }
            return Ok(tag);
        }
        // Quantized UVs (KHR_mesh_quantization): a set stored as integers
        // whose pictures all share one transform (the dequantization a
        // mesh optimizer writes) gets it put into its UVs, so the UV map
        // holds real coordinates. Float sets keep their transform on the
        // texture locator, so it round-trips.
        self.baking = uniform_transforms(&json);
        self.baking
            .retain(|set, _| self.quantized.contains(&(index, *set)));
        self.uv_bake.insert(index, self.baking.clone());
        let inputs = self.inputs(&json, &tag);
        self.baking.clear();
        let made = gltf_surface(inputs).and_then(|surface| {
            let size = |p: &Path| picture_size(p);
            surface_preset(&tag, &surface, &size)
        });
        match made {
            Ok((preset, notes)) => {
                let group =
                    crate::preset::add_material_group(&mut self.scene, &preset.scene, &tag)?;
                self.groups.insert(tag.clone(), group);
                let mut notes = notes;
                notes.sort();
                notes.dedup();
                self.notes
                    .extend(notes.into_iter().map(|n| format!("{tag}: {n}")));
            }
            Err(e) => {
                self.notes
                    .insert(format!("{tag}: {e}; kept its base colour only"));
                if let Some(settings) = gltf_io::read_material(material) {
                    self.scene.materials.insert(key, settings);
                }
            }
        }
        Ok(tag)
    }

    /// A glTF material as `gltf_pbr` inputs.
    fn inputs(&mut self, m: &Value, tag: &str) -> BTreeMap<String, Src> {
        let mut i = BTreeMap::new();
        let pbr = m
            .get("pbrMetallicRoughness")
            .cloned()
            .unwrap_or(Value::Null);
        let ext = |name: &str| m.pointer(&format!("/extensions/{name}")).cloned();
        let sg = ext("KHR_materials_pbrSpecularGlossiness");
        let (base, base_tex, metallic, roughness, mr_tex) = if let Some(sg) = &sg {
            self.notes.insert(format!(
                "{tag}: specular-glossiness read as metallic-roughness"
            ));
            (
                floats(sg.get("diffuseFactor"), &[1., 1., 1., 1.]),
                sg.get("diffuseTexture").cloned(),
                0.,
                1. - number(sg.get("glossinessFactor"), 1.),
                None,
            )
        } else {
            (
                floats(pbr.get("baseColorFactor"), &[1., 1., 1., 1.]),
                pbr.get("baseColorTexture").cloned(),
                number(pbr.get("metallicFactor"), 1.),
                number(pbr.get("roughnessFactor"), 1.),
                pbr.get("metallicRoughnessTexture").cloned(),
            )
        };
        let unlit = ext("KHR_materials_unlit").is_some();
        let colour = self.colour(&base[..3], base_tex.as_ref(), tag, "Base Color");
        if unlit {
            // Unlit: the base colour is the light the surface gives off.
            i.insert("emissive".into(), colour);
            i.insert("base_color".into(), Src::Const(vec![0.; 3]));
            i.insert("specular".into(), Src::Const(vec![0.]));
        } else {
            i.insert("base_color".into(), colour);
        }
        let mode = match m.get("alphaMode").and_then(Value::as_str) {
            Some("MASK") => 1.,
            Some("BLEND") => 2.,
            _ => 0.,
        };
        i.insert("alpha_mode".into(), Src::Const(vec![mode]));
        if mode != 0. {
            let a = base.get(3).copied().unwrap_or(1.);
            let alpha = match base_tex
                .as_ref()
                .and_then(|t| self.image(t, tag, "Alpha", false))
            {
                Some(mut img) => {
                    img.channel = Some(3);
                    img.scale = a;
                    layers(img)
                }
                None if mode == 1. => {
                    let cutoff = number(m.get("alphaCutoff"), 0.5);
                    Src::Const(vec![if a >= cutoff { 1. } else { 0. }])
                }
                None => Src::Const(vec![a]),
            };
            i.insert("alpha".into(), alpha);
        }
        let mr_img = mr_tex
            .as_ref()
            .and_then(|t| self.image(t, tag, "Metallic Roughness", false));
        i.insert("metallic".into(), scaled(mr_img.clone(), 2, metallic));
        i.insert("roughness".into(), scaled(mr_img, 1, roughness));
        if let Some(t) = m.get("normalTexture")
            && let Some(mut img) = self.image(t, tag, "Normal", false)
        {
            img.normal = Some(number(t.get("scale"), 1.));
            i.insert("normal".into(), layers(img));
        }
        if let Some(t) = m.get("occlusionTexture")
            && let Some(mut img) = self.image(t, tag, "Occlusion", false)
        {
            img.channel = Some(0);
            let strength = number(t.get("strength"), 1.);
            if (strength - 1.).abs() > 1e-6 {
                self.notes
                    .insert(format!("{tag}: occlusion strength {strength} read as 1"));
            }
            i.insert("occlusion".into(), layers(img));
        }
        let emissive = floats(m.get("emissiveFactor"), &[0., 0., 0.]);
        if !unlit {
            let tex = m.get("emissiveTexture").cloned();
            if emissive.iter().any(|v| *v != 0.) {
                i.insert(
                    "emissive".into(),
                    self.colour(&emissive, tex.as_ref(), tag, "Emissive"),
                );
            }
        }
        if let Some(e) = ext("KHR_materials_emissive_strength") {
            i.insert(
                "emissive_strength".into(),
                Src::Const(vec![number(e.get("emissiveStrength"), 1.)]),
            );
        }
        if let Some(e) = ext("KHR_materials_ior") {
            i.insert("ior".into(), Src::Const(vec![number(e.get("ior"), 1.5)]));
        }
        if let Some(e) = ext("KHR_materials_transmission") {
            let img = e
                .get("transmissionTexture")
                .and_then(|t| self.image(t, tag, "Transmission", false));
            i.insert(
                "transmission".into(),
                scaled(img, 0, number(e.get("transmissionFactor"), 0.)),
            );
        }
        if let Some(e) = ext("KHR_materials_volume") {
            i.insert(
                "thickness".into(),
                Src::Const(vec![number(e.get("thicknessFactor"), 0.)]),
            );
            if let Some(d) = e.get("attenuationDistance").and_then(Value::as_f64) {
                i.insert("attenuation_distance".into(), Src::Const(vec![d]));
                i.insert(
                    "attenuation_color".into(),
                    Src::Const(floats(e.get("attenuationColor"), &[1., 1., 1.])),
                );
            }
            if e.get("thicknessTexture").is_some() {
                self.notes
                    .insert(format!("{tag}: thickness texture left out"));
            }
        }
        if let Some(e) = ext("KHR_materials_specular") {
            let img = e
                .get("specularTexture")
                .and_then(|t| self.image(t, tag, "Specular", false));
            i.insert(
                "specular".into(),
                scaled(img, 3, number(e.get("specularFactor"), 1.)),
            );
            let tex = e.get("specularColorTexture").cloned();
            i.insert(
                "specular_color".into(),
                self.colour(
                    &floats(e.get("specularColorFactor"), &[1., 1., 1.]),
                    tex.as_ref(),
                    tag,
                    "Specular Color",
                ),
            );
        }
        if let Some(e) = ext("KHR_materials_clearcoat") {
            let img = e
                .get("clearcoatTexture")
                .and_then(|t| self.image(t, tag, "Clearcoat", false));
            i.insert(
                "clearcoat".into(),
                scaled(img, 0, number(e.get("clearcoatFactor"), 0.)),
            );
            // Operandi's layers can't texture clearcoat roughness yet.
            if e.get("clearcoatRoughnessTexture").is_some() {
                self.notes
                    .insert(format!("{tag}: clearcoat roughness texture left out"));
            }
            i.insert(
                "clearcoat_roughness".into(),
                Src::Const(vec![number(e.get("clearcoatRoughnessFactor"), 0.)]),
            );
            if e.get("clearcoatNormalTexture").is_some() {
                self.notes
                    .insert(format!("{tag}: clearcoat normal texture left out"));
            }
        }
        if let Some(e) = ext("KHR_materials_sheen") {
            let c = floats(e.get("sheenColorFactor"), &[0., 0., 0.]);
            if c.iter().any(|v| *v > 0.) {
                i.insert("sheen_color".into(), Src::Const(c));
            }
            for t in ["sheenColorTexture", "sheenRoughnessTexture"] {
                if e.get(t).is_some() {
                    self.notes.insert(format!("{tag}: sheen textures left out"));
                }
            }
            i.insert(
                "sheen_roughness".into(),
                Src::Const(vec![number(e.get("sheenRoughnessFactor"), 0.)]),
            );
        }
        if let Some(e) = ext("KHR_materials_iridescence") {
            i.insert(
                "iridescence".into(),
                Src::Const(vec![number(e.get("iridescenceFactor"), 0.)]),
            );
            i.insert(
                "iridescence_ior".into(),
                Src::Const(vec![number(e.get("iridescenceIor"), 1.3)]),
            );
            i.insert(
                "iridescence_thickness".into(),
                Src::Const(vec![number(e.get("iridescenceThicknessMaximum"), 400.)]),
            );
        }
        if let Some(e) = ext("KHR_materials_anisotropy") {
            i.insert(
                "anisotropy_strength".into(),
                Src::Const(vec![number(e.get("anisotropyStrength"), 0.)]),
            );
            i.insert(
                "anisotropy_rotation".into(),
                Src::Const(vec![number(e.get("anisotropyRotation"), 0.)]),
            );
        }
        if ext("KHR_materials_dispersion").is_some() {
            self.notes.insert(format!("{tag}: dispersion left out"));
        }
        i
    }

    /// A colour factor, times a texture when there is one.
    fn colour(&mut self, factor: &[f64], tex: Option<&Value>, tag: &str, what: &str) -> Src {
        let factor = factor[..3.min(factor.len())].to_vec();
        match tex.and_then(|t| self.image(t, tag, what, true)) {
            None => Src::Const(factor),
            Some(img) if factor.iter().all(|v| (*v - 1.).abs() < 1e-9) => layers(img),
            // The picture multiplied over the factor.
            Some(img) => Src::Layers {
                under: Some(factor),
                layers: vec![(img, BlendMode::Multiply, 1.)],
            },
        }
    }

    /// A texture reference (a textureInfo) as a picture.
    fn image(&mut self, info: &Value, tag: &str, what: &str, colour: bool) -> Option<Img> {
        let texture = info.get("index").and_then(Value::as_u64)? as usize;
        let tex = self.root.pointer(&format!("/textures/{texture}"))?.clone();
        // The plain picture when the file has one, else its WebP or KTX2
        // one (EXT_texture_webp, KHR_texture_basisu: made the source on
        // load); `unpack` turns those into PNG.
        let source = tex.get("source").and_then(Value::as_u64)? as usize;
        let file = self.picture(source)?;
        let transform = info.pointer("/extensions/KHR_texture_transform");
        let set = transform
            .and_then(|t| t.get("texCoord"))
            .or_else(|| info.get("texCoord"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let mut img = Img {
            file,
            colorspace: Some(if colour { "srgb_texture" } else { "lin_rec709" }.into()),
            channel: None,
            scale: 1.,
            invert: false,
            flip: [false; 3],
            negate: [false; 3],
            normal: None,
            repeat: [1., 1.],
            rotate: 0.,
            node: format!("{tag} {what}"),
            uv_map: (set > 0).then(|| uv_map_name(set)),
            offset: [0., 0.],
        };
        if let Some(t) = transform.filter(|_| !self.baking.contains_key(&set)) {
            let (repeat, rotate, offset) = uv_transform(t);
            img.repeat = repeat;
            img.rotate = rotate;
            img.offset = offset;
        }
        if let Some(s) = tex.get("sampler").and_then(Value::as_u64)
            && let Some(sampler) = self.root.pointer(&format!("/samplers/{s}"))
            && ["wrapS", "wrapT"].iter().any(|k| {
                sampler
                    .get(*k)
                    .and_then(Value::as_u64)
                    .is_some_and(|w| w != 10497)
            })
        {
            self.notes
                .insert(format!("{tag}: {what} texture wrap read as Repeat"));
        }
        Some(img)
    }

    /// Image `index` as a picture file: a file beside the glTF, or the
    /// file's own bytes unpacked into the textures folder.
    fn picture(&mut self, index: usize) -> Option<PathBuf> {
        if let Some(done) = self.pictures.get(&index) {
            return done.clone();
        }
        let result = self.unpack(index);
        let path = match result {
            Ok(p) => Some(p),
            Err(e) => {
                self.notes.insert(e);
                None
            }
        };
        self.pictures.insert(index, path.clone());
        path
    }

    fn unpack(&mut self, index: usize) -> Result<PathBuf> {
        let image = self
            .root
            .pointer(&format!("/images/{index}"))
            .ok_or_else(|| format!("glTF image {index} is missing"))?;
        let mime = image.get("mimeType").and_then(Value::as_str);
        let label = image
            .get("name")
            .and_then(Value::as_str)
            .map(safe_name)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("image_{index}"));
        let bytes = if let Some(uri) = image.get("uri").and_then(Value::as_str) {
            if !uri.starts_with("data:") {
                if uri.contains("://") {
                    return Err(format!("glTF image '{uri}' is on the web; left out"));
                }
                let path = self.folder.join(gltf_io::percent_decode(uri));
                if !needs_converting(&path, mime) {
                    return Ok(path);
                }
                // A WebP or KTX2 file beside the glTF is converted next to
                // the unpacked pictures, so the renderer can read it too.
                let bytes = std::fs::read(&path)
                    .map_err(|e| format!("Can't read {}: {e}", path.display()))?;
                let (ext, data) = convert_picture(&bytes, &label)?;
                return self.write_picture(&label, ext, &data);
            }
            gltf_io::load_uri(uri, None)?
        } else if let Some(view) = image.get("bufferView").and_then(Value::as_u64) {
            let view = self
                .document
                .views()
                .nth(view as usize)
                .ok_or_else(|| format!("glTF image {index} names a missing buffer view"))?;
            let data = self
                .buffers
                .get(view.buffer().index())
                .ok_or("glTF buffer missing")?;
            data.get(view.offset()..view.offset() + view.length())
                .ok_or_else(|| format!("glTF image {index} runs past its buffer"))?
                .to_vec()
        } else {
            return Err(format!("glTF image {index} has no data"));
        };
        if matches!(mime, Some("image/webp" | "image/ktx2"))
            || is_webp(&bytes)
            || operandi_basisu::is_ktx2(&bytes)
        {
            let (ext, data) = convert_picture(&bytes, &label)?;
            return self.write_picture(&label, ext, &data);
        }
        let ext = match mime {
            Some("image/png") => "png",
            Some("image/jpeg") => "jpg",
            Some("image/webp") => "webp",
            Some("image/ktx2") => "ktx2",
            _ if bytes.starts_with(b"\x89PNG") => "png",
            _ if bytes.starts_with(&[0xFF, 0xD8]) => "jpg",
            _ => "bin",
        };
        self.write_picture(&label, ext, &bytes)
    }

    /// Write a picture's bytes into the textures folder as `label.ext`
    /// (numbered when another picture already has the name).
    fn write_picture(&mut self, label: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.textures).map_err(|e| {
            format!(
                "Couldn't make {} for the file's pictures: {e}",
                self.textures.display()
            )
        })?;
        let mut path = self.textures.join(format!("{label}.{ext}"));
        let mut n = 2;
        while path.exists() && std::fs::read(&path).ok().as_deref() != Some(bytes) {
            path = self.textures.join(format!("{label}_{n}.{ext}"));
            n += 1;
        }
        if !path.exists() {
            std::fs::write(&path, bytes)
                .map_err(|e| format!("Couldn't unpack {}: {e}", path.display()))?;
        }
        self.unpacked += 1;
        Ok(path)
    }
}

/// Whether `bytes` are a WebP picture (a RIFF file of form WEBP).
fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

/// Whether an external picture is WebP or KTX2, by its MIME type or
/// extension, and so is converted on import.
fn needs_converting(path: &Path, mime: Option<&str>) -> bool {
    matches!(mime, Some("image/webp" | "image/ktx2"))
        || path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("webp") || e.eq_ignore_ascii_case("ktx2"))
}

/// A WebP (EXT_texture_webp) or KTX2 (KHR_texture_basisu) picture as a
/// file Operandi's viewport, renderer and exporter all read: PNG, or EXR
/// for an HDR KTX2 picture. Returns the extension and the bytes.
fn convert_picture(bytes: &[u8], label: &str) -> Result<(&'static str, Vec<u8>)> {
    let picture = if operandi_basisu::is_ktx2(bytes) {
        let p = operandi_basisu::decode_ktx2(bytes)
            .map_err(|e| format!("KTX2 picture {label}: {e}"))?;
        let bad = || format!("KTX2 picture {label} has the wrong size");
        match p.pixels {
            operandi_basisu::Pixels::Rgba8(px) => image::DynamicImage::ImageRgba8(
                image::RgbaImage::from_raw(p.width, p.height, px).ok_or_else(bad)?,
            ),
            operandi_basisu::Pixels::RgbaHalf(px) => image::DynamicImage::ImageRgba32F(
                image::Rgba32FImage::from_raw(
                    p.width,
                    p.height,
                    px.into_iter().map(half_to_f32).collect(),
                )
                .ok_or_else(bad)?,
            ),
        }
    } else {
        image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
            .map_err(|e| format!("WebP picture {label} can't be read: {e}"))?
    };
    let (ext, format) = match picture {
        image::DynamicImage::ImageRgba32F(_) => ("exr", image::ImageFormat::OpenExr),
        _ => ("png", image::ImageFormat::Png),
    };
    let mut out = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut out, format)
        .map_err(|e| format!("Picture {label} can't be converted: {e}"))?;
    Ok((ext, out.into_inner()))
}

/// An IEEE half float's bits as f32.
fn half_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((h >> 10) & 0x1F);
    let frac = f32::from(h & 0x3FF);
    sign * match exp {
        0 => frac * 2f32.powi(-24),
        31 if frac == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        e => (1.0 + frac / 1024.0) * 2f32.powi(e - 15),
    }
}

/// A picture's size, or 1 × 1 for a file that is missing (it then shows
/// with the missing-file look, as in a USD import).
/// Read with `image` (from the file's header), so interchange doesn't
/// reach up into the node graph (area order, docs/AREA_DEPENDENCIES.md).
fn picture_size(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path)
        .ok()
        .or_else(|| (!path.is_file()).then_some((1, 1)))
}

fn layers(img: Img) -> Src {
    Src::Layers {
        under: None,
        layers: vec![(img, BlendMode::Normal, 1.)],
    }
}

/// One channel of a picture times a factor, or the factor alone.
fn scaled(img: Option<Img>, channel: u8, factor: f64) -> Src {
    match img {
        Some(mut img) => {
            img.channel = Some(channel);
            img.scale = factor;
            layers(img)
        }
        None => Src::Const(vec![factor]),
    }
}

fn number(v: Option<&Value>, default: f64) -> f64 {
    v.and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn floats(v: Option<&Value>, default: &[f64]) -> Vec<f64> {
    match v.and_then(Value::as_array) {
        Some(a) if a.len() == default.len() => a
            .iter()
            .zip(default)
            .map(|(x, d)| x.as_f64().filter(|v| v.is_finite()).unwrap_or(*d))
            .collect(),
        _ => default.to_vec(),
    }
}

/// KHR_texture_transform as an Image Map's Repeat, Rotation (degrees) and
/// Tile Offset in Operandi's UVs (V up; import turns glTF's V over).
///
/// glTF: uv' = T(offset) R(rotation) S(scale) uv with V down. Seen
/// through the V turn F (v → 1 − v) that is F·T·R·S·F, whose linear part is
/// R(−rotation)·S(scale): Operandi's Rotation then Repeat. What's left is a
/// shift by F·T·R·S·F applied to (0, 0).
pub fn uv_transform(t: &Value) -> ([f64; 2], f64, [f64; 2]) {
    let offset = floats(t.get("offset"), &[0., 0.]);
    let rotation = number(t.get("rotation"), 0.);
    let scale = floats(t.get("scale"), &[1., 1.]);
    let (s, c) = rotation.sin_cos();
    // F·T·R·S·F at (0, 0): F(0,0) = (0,1); S → (0, sv); R → (−s·sv, c·sv);
    // T → (ou − s·sv, ov + c·sv); F → (u, 1 − v).
    let u = offset[0] - s * scale[1];
    let v = 1.0 - (offset[1] + c * scale[1]);
    let clean = |x: f64| if x.abs() < 1e-12 { 0. } else { x };
    (
        [scale[0], scale[1]],
        clean(-rotation.to_degrees()),
        [clean(u), clean(v)],
    )
}

/// A KHR_texture_transform as an affine map of glTF UVs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct UvAffine {
    /// Rows of the 2 × 3 matrix.
    m: [[f64; 3]; 2],
}

impl UvAffine {
    const IDENTITY: Self = Self {
        m: [[1., 0., 0.], [0., 1., 0.]],
    };

    fn of(t: Option<&Value>) -> Self {
        let Some(t) = t else { return Self::IDENTITY };
        let o = floats(t.get("offset"), &[0., 0.]);
        let r = number(t.get("rotation"), 0.);
        let sc = floats(t.get("scale"), &[1., 1.]);
        let (s, c) = r.sin_cos();
        // uv' = T · R · S · uv (KHR_texture_transform).
        Self {
            m: [[c * sc[0], -s * sc[1], o[0]], [s * sc[0], c * sc[1], o[1]]],
        }
    }

    fn apply(&self, uv: [f32; 2]) -> [f32; 2] {
        let (u, v) = (f64::from(uv[0]), f64::from(uv[1]));
        let [a, b] = self.m;
        [
            (a[0] * u + a[1] * v + a[2]) as f32,
            (b[0] * u + b[1] * v + b[2]) as f32,
        ]
    }
}

/// The (material, texture set) pairs that some primitive stores as
/// integers (KHR_mesh_quantization).
fn quantized_uv_sets(root: &Value) -> BTreeSet<(usize, usize)> {
    let accessors = root.get("accessors").and_then(Value::as_array);
    let mut out = BTreeSet::new();
    let primitives = root
        .get("meshes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| m.get("primitives").and_then(Value::as_array))
        .flatten();
    for p in primitives {
        let Some(material) = p.get("material").and_then(Value::as_u64) else {
            continue;
        };
        let Some(attributes) = p.get("attributes").and_then(Value::as_object) else {
            continue;
        };
        for (name, a) in attributes {
            let Some(set) = name.strip_prefix("TEXCOORD_").and_then(|n| n.parse().ok()) else {
                continue;
            };
            let kind = a
                .as_u64()
                .and_then(|a| accessors?.get(a as usize)?.get("componentType")?.as_u64());
            if kind.is_some_and(|k| k != 5126) {
                out.insert((material as usize, set));
            }
        }
    }
    out
}

/// The texture sets of a material whose every picture has the same
/// texture transform (not the identity), with that transform.
fn uniform_transforms(material: &Value) -> BTreeMap<usize, UvAffine> {
    fn infos<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        if let Some(o) = v.as_object() {
            for (k, v) in o {
                if k.ends_with("Texture") && v.get("index").is_some() {
                    out.push(v);
                } else {
                    infos(v, out);
                }
            }
        }
    }
    let mut found = Vec::new();
    infos(material, &mut found);
    let mut sets: BTreeMap<usize, Option<UvAffine>> = BTreeMap::new();
    for info in found {
        let t = info.pointer("/extensions/KHR_texture_transform");
        let set = t
            .and_then(|t| t.get("texCoord"))
            .or_else(|| info.get("texCoord"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let m = UvAffine::of(t);
        sets.entry(set)
            .and_modify(|seen| {
                if *seen != Some(m) {
                    *seen = None;
                }
            })
            .or_insert(Some(m));
    }
    sets.into_iter()
        .filter_map(|(set, m)| Some((set, m.filter(|m| *m != UvAffine::IDENTITY)?)))
        .collect()
}

/// A node's local matrix.
fn node_matrix(node: &gltf::Node) -> DMat4 {
    let m = node.transform().matrix();
    DMat4::from_cols_array_2d(&m.map(|c| c.map(f64::from)))
}

/// A local matrix as an item transform (XYZ rotation order); shear is
/// left out with a note.
fn transform(m: DMat4, notes: &mut BTreeSet<String>) -> Transform {
    let (scale, rotation, translation) = m.to_scale_rotation_translation();
    let rebuilt = DMat4::from_scale_rotation_translation(scale, rotation, translation);
    let size = m.to_cols_array().iter().fold(1.0f64, |a, v| a.max(v.abs()));
    if !rebuilt.abs_diff_eq(m, 1e-6 * size) {
        notes.insert("Some glTF node matrices had shear, which was left out".into());
    }
    let mut t = Transform::default();
    let order = RotationOrder::Xyz;
    t.set_rotation_order(order);
    t.translation = translation;
    t.rotation = order.angles(normalized(rotation));
    t.scale = scale;
    t
}

fn normalized(q: DQuat) -> DQuat {
    if q.is_finite() && q.length_squared() > 0. {
        q.normalize()
    } else {
        DQuat::IDENTITY
    }
}

/// A glTF camera as camera settings.
fn camera_settings(c: &Value) -> crate::camera_light::CameraSettings {
    let mut out = crate::camera_light::new_scene_camera_settings();
    let positive = |v: Option<&Value>| {
        v.and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v > 0.)
    };
    match c.get("type").and_then(Value::as_str) {
        Some("orthographic") => {
            let o = c.get("orthographic").cloned().unwrap_or(Value::Null);
            out.projection = Projection::Orthographic;
            // The film is the view (as in a USD import): the target sits
            // at the focal length.
            if let Some(y) = positive(o.get("ymag")) {
                out.film_height = 2. * y;
            }
            if let Some(x) = positive(o.get("xmag")) {
                out.film_width = 2. * x;
            }
            out.target_distance = out.focal_length;
            out.film_fit = FilmFit::Horizontal;
            if let Some(n) = o.get("znear").and_then(Value::as_f64).filter(|v| *v >= 0.) {
                out.clip_near = n.max(1e-4);
                out.clipping = true;
            }
            if let Some(f) = positive(o.get("zfar")) {
                out.clip_far = f;
                out.clipping = true;
            }
        }
        _ => {
            let p = c.get("perspective").cloned().unwrap_or(Value::Null);
            if let Some(fov) = positive(p.get("yfov")).filter(|f| *f < std::f64::consts::PI) {
                // The vertical field of view is exact on the film's height.
                out.film_fit = FilmFit::Vertical;
                out.focal_length = out.film_height / 2. / (fov / 2.).tan();
            }
            if let Some(a) = positive(p.get("aspectRatio")) {
                out.film_width = out.film_height * a;
            }
            if let Some(n) = positive(p.get("znear")) {
                out.clip_near = n;
                out.clipping = true;
            }
            if let Some(f) = positive(p.get("zfar")) {
                out.clip_far = f;
                out.clipping = true;
            }
        }
    }
    out
}

/// A KHR_lights_punctual light as light settings. Photometric to Cycles'
/// units: a point or spot of I candela gets 4πI/683 W, as Operandi hands
/// Cycles 4π × intensity; a directional light of E lux a sun strength of
/// E/683 W/m².
fn light_settings(l: &Value, notes: &mut BTreeSet<String>) -> Option<LightSettings> {
    let kind = match l.get("type").and_then(Value::as_str) {
        Some("directional") => LightKind::Directional,
        Some("point") => LightKind::Point,
        Some("spot") => LightKind::Spot,
        other => {
            notes.insert(format!(
                "glTF light of type {} left out",
                other.unwrap_or("(none)")
            ));
            return None;
        }
    };
    let mut out = LightSettings::new(kind);
    let colour = floats(l.get("color"), &[1., 1., 1.]);
    out.color = [colour[0], colour[1], colour[2]].map(|c| c.max(0.));
    let intensity = number(l.get("intensity"), 1.).max(0.);
    match kind {
        LightKind::Directional => {
            out.intensity = intensity
                / LUMENS_PER_WATT
                / crate::camera_light_defaults::CYCLES_SUN_STRENGTH_PER_INTENSITY;
        }
        _ => {
            out.intensity = intensity / LUMENS_PER_WATT;
            out.radius = 0.;
        }
    }
    if kind == LightKind::Spot {
        let spot = l.get("spot").cloned().unwrap_or(Value::Null);
        let outer = number(spot.get("outerConeAngle"), std::f64::consts::FRAC_PI_4);
        let inner = number(spot.get("innerConeAngle"), 0.).min(outer);
        out.cone_angle = 2. * outer;
        out.soft_edge = (outer - inner).max(0.);
    }
    if l.get("range").is_some() {
        notes.insert("glTF light range left out (lights fall off physically)".into());
    }
    Some(out)
}

/// A file name from an image's name: letters, digits, `-`, `_`, `.` and
/// spaces only.
fn safe_name(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    stem.chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect::<String>()
        .trim()
        .to_owned()
}
