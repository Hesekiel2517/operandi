//! glTF 2.0, as `.gltf` (JSON with the binary data embedded as a base64 data
//! URI, so the export is one file) and `.glb` (binary container).
//!
//! Import is `gltf_scene.rs` (the node tree as items, shader tree
//! materials) and export `gltf_write.rs` (the hierarchy as nodes, shader
//! tree materials through `gltf_material.rs`); this file keeps what both
//! use: the binary builder, the GLB container, tangents, buffer URIs and
//! the Set Material settings Operandi keeps in a material's `extras`.
use crate::Result;
use base64::Engine;
use glam::{DVec2, DVec3};
use serde_json::{Value, json};
use std::path::Path;

/// The material table key for a tag: empty means `Default`.
pub(super) fn material_key(tag: &str) -> &str {
    if crate::material::is_default_name(tag) {
        crate::material::DEFAULT_MATERIAL
    } else {
        tag
    }
}

/// Settings for an imported glTF material; `None` for Operandi's own
/// placeholder (a tag without stored settings) and anything invalid.
pub(super) fn read_material(m: &gltf::Material) -> Option<crate::Material> {
    let extras: Option<Value> = m
        .extras()
        .as_ref()
        .and_then(|raw| serde_json::from_str(raw.get()).ok());
    if let Some(extras) = &extras {
        if extras.get("operandiPlaceholder") == Some(&Value::Bool(true)) {
            return None;
        }
        if let Some(own) = extras.get("operandi") {
            // Exports before shader tree Tier 1 stored Specular as the
            // reflectance; they carry no "operandiSpecular" marker.
            let amount = extras.get("operandiSpecular") == Some(&Value::from("amount"));
            return serde_json::from_value::<crate::Material>(own.clone())
                .ok()
                .map(|mut m| {
                    if !amount {
                        m.specular = crate::material::specular_amount_for_reflectance(m.specular);
                    }
                    m
                })
                .filter(|m| m.validate().is_ok());
        }
    }
    let [r, g, b, _] = m.pbr_metallic_roughness().base_color_factor();
    let material = crate::Material {
        color: [r, g, b].map(|c| f64::from(c).clamp(0.0, 1.0)),
        diffuse: 1.0,
        ..Default::default()
    };
    material.validate().is_ok().then_some(material)
}

/// Resolve a buffer URI: an embedded base64 data URI, or a file beside the
/// glTF. Remote URLs and paths outside the glTF's folder are refused.
pub(super) fn load_uri(uri: &str, folder: Option<&Path>) -> Result<Vec<u8>> {
    if let Some(data) = uri.strip_prefix("data:") {
        let (_, payload) = data
            .split_once(";base64,")
            .ok_or("glTF data URI is not base64")?;
        return base64::engine::general_purpose::STANDARD
            .decode(payload)
            .map_err(|e| format!("glTF data URI: {e}"));
    }
    let relative = percent_decode(uri);
    let path = Path::new(&relative);
    if uri.contains("://")
        || path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!("glTF buffer '{uri}' is outside the file's folder"));
    }
    let full = folder.unwrap_or(Path::new(".")).join(path);
    operandi_files::read_whole(&full, super::MAX_IMPORT_BYTES)
        .map_err(|e| format!("glTF buffer '{uri}': {e}"))
}

pub(super) fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = bytes.get(i + 1..i + 3)
            && let Ok(hex) = std::str::from_utf8(hex)
            && let Ok(v) = u8::from_str_radix(hex, 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Binary data and the JSON views onto it.
#[derive(Default)]
pub(super) struct Builder {
    pub bin: Vec<u8>,
    pub views: Vec<Value>,
    pub accessors: Vec<Value>,
}
impl Builder {
    /// Append 4-byte values as one buffer view and accessor; returns its index.
    pub fn accessor(
        &mut self,
        data: &[u8],
        count: usize,
        kind: &str,
        component: u32,
        target: u32,
        extra: Value,
    ) -> usize {
        let offset = self.bin.len();
        self.bin.extend_from_slice(data);
        // Keep every view on a 4-byte boundary (2-byte indices may end
        // short of one).
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let mut view = json!({"buffer": 0, "byteOffset": offset, "byteLength": data.len()});
        // 0: data no vertex or index buffer reads (animation, skins).
        if target != 0 {
            view["target"] = json!(target);
        }
        self.views.push(view);
        let mut accessor = json!({
            "bufferView": self.views.len() - 1, "componentType": component,
            "count": count, "type": kind
        });
        if let (Value::Object(a), Value::Object(e)) = (&mut accessor, extra) {
            a.extend(e);
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }
}

pub(super) const FLOAT: u32 = 5126;
pub(super) const UNSIGNED_INT: u32 = 5125;
pub(super) const UNSIGNED_SHORT: u32 = 5123;
pub(super) const ARRAY_BUFFER: u32 = 34962;
pub(super) const ELEMENT_ARRAY_BUFFER: u32 = 34963;

pub(super) fn floats(values: impl IntoIterator<Item = f64>) -> Vec<u8> {
    values
        .into_iter()
        .flat_map(|v| (v as f32).to_le_bytes())
        .collect()
}

/// GLB container: 12-byte header, a JSON chunk padded with spaces and a BIN
/// chunk padded with zeros, each to a 4-byte boundary.
pub(super) fn glb(mut json: Vec<u8>, mut bin: Vec<u8>) -> Vec<u8> {
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    // No geometry (Save Geometry off): no BIN chunk.
    let bin_chunk = if bin.is_empty() { 0 } else { 8 + bin.len() };
    let total = 12 + 8 + json.len() + bin_chunk;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
    }
    out
}

/// Per-vertex tangents (xyz, w = handedness) from triangle UV slopes.
pub(super) fn vertex_tangents<'a>(
    pos: &[DVec3],
    nrm: &[DVec3],
    tex: &[DVec2],
    indices: impl Iterator<Item = &'a u32>,
) -> Vec<glam::DVec4> {
    let mut tan = vec![DVec3::ZERO; pos.len()];
    let mut bit = vec![DVec3::ZERO; pos.len()];
    let indices: Vec<usize> = indices.map(|&i| i as usize).collect();
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = *t;
        let (e1, e2) = (pos[b] - pos[a], pos[c] - pos[a]);
        let (d1, d2) = (tex[b] - tex[a], tex[c] - tex[a]);
        let det = d1.x * d2.y - d2.x * d1.y;
        if det.abs() < 1e-20 {
            continue;
        }
        let r = 1. / det;
        let s = (e1 * d2.y - e2 * d1.y) * r;
        let u = (e2 * d1.x - e1 * d2.x) * r;
        for &i in t {
            tan[i] += s;
            bit[i] += u;
        }
    }
    (0..pos.len())
        .map(|i| {
            let n = nrm[i];
            let mut t = (tan[i] - n * n.dot(tan[i])).normalize_or_zero();
            if t == DVec3::ZERO {
                t = n.any_orthonormal_vector();
            }
            let w = if n.cross(t).dot(bit[i]) < 0. { -1. } else { 1. };
            t.extend(w)
        })
        .collect()
}
