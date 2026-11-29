//! A glTF file's buffers, made plain before the scene is read (glTF
//! stage 2): meshopt-compressed buffer views are decoded, Draco-compressed
//! primitives (KHR_draco_mesh_compression) are unpacked into plain
//! accessors, and quantized vertex attributes (KHR_mesh_quantization) are
//! turned into floats, so the rest of the reader only ever sees plain
//! float data.
//!
//! Both steps rewrite the JSON in place: a decoded view or a converted
//! accessor keeps its index and points into a new buffer appended to
//! `buffers` (and to the JSON's `buffers` list, without a URI).
use super::gltf_io;
use super::gltf_meshopt::{self, Filter, Mode};
use crate::Result;
use serde_json::{Value, json};
use std::path::Path;

/// Draco mesh compression's extension name.
pub const DRACO: &str = "KHR_draco_mesh_compression";

/// The names under which meshopt compression is written.
pub const MESHOPT: [&str; 2] = ["EXT_meshopt_compression", "KHR_meshopt_compression"];

const FLOAT: u64 = 5126;

/// What the preparation changed, for the import notes.
#[derive(Debug, Default)]
pub struct Prepared {
    pub buffers: Vec<Vec<u8>>,
    pub decoded_views: usize,
    pub draco_primitives: usize,
    pub dequantized: usize,
}

/// Load every buffer, decode meshopt views and dequantize attributes.
pub fn prepare(root: &mut Value, blob: Option<Vec<u8>>, folder: Option<&Path>) -> Result<Prepared> {
    let mut out = Prepared {
        buffers: load(root, blob, folder)?,
        ..Default::default()
    };
    out.decoded_views = meshopt(root, &mut out.buffers)?;
    out.draco_primitives = draco(root, &mut out.buffers)?;
    out.dequantized = dequantize(root, &mut out.buffers)?;
    Ok(out)
}

fn ext(v: &Value) -> Option<&Value> {
    MESHOPT
        .iter()
        .find_map(|name| v.get("extensions").and_then(|e| e.get(*name)))
}

fn index(v: &Value, key: &str) -> Option<usize> {
    v.get(key).and_then(Value::as_u64).map(|n| n as usize)
}

fn list<'a>(root: &'a Value, key: &str) -> &'a [Value] {
    root.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn load(root: &Value, mut blob: Option<Vec<u8>>, folder: Option<&Path>) -> Result<Vec<Vec<u8>>> {
    let mut buffers = Vec::new();
    for (i, buffer) in list(root, "buffers").iter().enumerate() {
        let length = index(buffer, "byteLength").unwrap_or(0);
        let fallback = ext(buffer)
            .and_then(|e| e.get("fallback"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let data = match buffer.get("uri").and_then(Value::as_str) {
            // A meshopt fallback holds nothing a decoder needs.
            _ if fallback => Vec::new(),
            Some(uri) => gltf_io::load_uri(uri, folder)?,
            None if i == 0 => blob.take().ok_or("GLB is missing its binary chunk")?,
            None => return Err(format!("glTF buffer {i} has no data")),
        };
        if !fallback && data.len() < length {
            return Err(format!("glTF buffer {i} is shorter than declared"));
        }
        buffers.push(data);
    }
    Ok(buffers)
}

/// Append `data` as a new buffer and return its index.
fn add_buffer(root: &mut Value, buffers: &mut Vec<Vec<u8>>, data: Vec<u8>) -> usize {
    let list = root
        .as_object_mut()
        .map(|o| o.entry("buffers").or_insert_with(|| json!([])))
        .and_then(Value::as_array_mut);
    if let Some(list) = list {
        list.push(json!({ "byteLength": data.len() }));
    }
    buffers.push(data);
    buffers.len() - 1
}

fn meshopt(root: &mut Value, buffers: &mut Vec<Vec<u8>>) -> Result<usize> {
    let mut decoded = Vec::new();
    let mut places = Vec::new();
    for (i, view) in list(root, "bufferViews").iter().enumerate() {
        let Some(e) = ext(view) else { continue };
        let need =
            |key: &str| index(e, key).ok_or_else(|| format!("meshopt view {i} has no {key}"));
        let buffer = need("buffer")?;
        let offset = index(e, "byteOffset").unwrap_or(0);
        let length = need("byteLength")?;
        let stride = need("byteStride")?;
        let count = need("count")?;
        let mode = e
            .get("mode")
            .and_then(Value::as_str)
            .and_then(Mode::parse)
            .ok_or_else(|| format!("meshopt view {i} has an unknown mode"))?;
        let filter = match e.get("filter").and_then(Value::as_str) {
            None => Filter::None,
            Some(f) => Filter::parse(f).ok_or_else(|| format!("meshopt filter {f} is unknown"))?,
        };
        let src = buffers
            .get(buffer)
            .and_then(|b| b.get(offset..offset.checked_add(length)?))
            .ok_or_else(|| format!("meshopt view {i} runs past its buffer"))?;
        let data = gltf_meshopt::decode(mode, filter, count, stride, src)
            .map_err(|err| format!("glTF buffer view {i}: {err}"))?;
        while decoded.len() % 4 != 0 {
            decoded.push(0);
        }
        places.push((i, decoded.len(), data.len()));
        decoded.extend(data);
    }
    if places.is_empty() {
        return Ok(0);
    }
    let buffer = add_buffer(root, buffers, decoded);
    let views = root
        .get_mut("bufferViews")
        .and_then(Value::as_array_mut)
        .ok_or("glTF buffer views missing")?;
    for &(i, offset, length) in &places {
        let view = &mut views[i];
        view["buffer"] = json!(buffer);
        view["byteOffset"] = json!(offset);
        view["byteLength"] = json!(length);
        if let Some(e) = view.get_mut("extensions").and_then(Value::as_object_mut) {
            for name in MESHOPT {
                e.remove(name);
            }
        }
    }
    Ok(places.len())
}

/// Elements per accessor type.
fn width(kind: &str) -> Option<usize> {
    Some(match kind {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT2" => 4,
        "MAT3" => 9,
        "MAT4" => 16,
        _ => return None,
    })
}

fn component_size(kind: u64) -> Option<usize> {
    Some(match kind {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return None,
    })
}

fn component(kind: u64, b: &[u8], normalized: bool) -> f64 {
    match kind {
        5126 => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        5120 => {
            let v = f64::from(b[0] as i8);
            if normalized { (v / 127.).max(-1.) } else { v }
        }
        5121 => {
            let v = f64::from(b[0]);
            if normalized { v / 255. } else { v }
        }
        5122 => {
            let v = f64::from(i16::from_le_bytes([b[0], b[1]]));
            if normalized { (v / 32767.).max(-1.) } else { v }
        }
        5123 => {
            let v = f64::from(u16::from_le_bytes([b[0], b[1]]));
            if normalized { v / 65535. } else { v }
        }
        _ => f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
    }
}

/// How an accessor's components are stored.
#[derive(Clone, Copy)]
struct Layout {
    kind: u64,
    width: usize,
    normalized: bool,
}

/// Read `count` elements at a buffer view.
fn read_view(
    root: &Value,
    buffers: &[Vec<u8>],
    view: usize,
    offset: usize,
    count: usize,
    layout: Layout,
) -> Result<Vec<f64>> {
    let Layout {
        kind,
        width,
        normalized,
    } = layout;
    let v = list(root, "bufferViews")
        .get(view)
        .ok_or_else(|| format!("glTF buffer view {view} is missing"))?;
    let data = index(v, "buffer")
        .and_then(|b| buffers.get(b))
        .ok_or_else(|| format!("glTF buffer view {view} names a missing buffer"))?;
    let size = component_size(kind).ok_or("glTF accessor has an unknown component type")?;
    if width > 4 && size < 4 {
        // Matrix columns of small components are padded; nothing the
        // reader takes is stored that way.
        return Err("glTF matrices of small integers aren't read".into());
    }
    let stride = index(v, "byteStride")
        .filter(|&s| s > 0)
        .unwrap_or(size * width);
    let start = index(v, "byteOffset").unwrap_or(0) + offset;
    let mut out = Vec::with_capacity(count.min(1 << 24) * width);
    for k in 0..count {
        for c in 0..width {
            let at = start + k * stride + c * size;
            let b = data
                .get(at..at + size)
                .ok_or("glTF accessor runs past its buffer")?;
            out.push(component(kind, b, normalized));
        }
    }
    Ok(out)
}

/// An accessor's elements as numbers (sparse values applied):
/// floats as they are, normalized integers as glTF reads them.
pub fn accessor_values(
    root: &Value,
    buffers: &[Vec<u8>],
    index_: usize,
) -> Result<(Vec<f64>, usize)> {
    let a = list(root, "accessors")
        .get(index_)
        .ok_or_else(|| format!("glTF accessor {index_} is missing"))?;
    let count = index(a, "count").unwrap_or(0);
    let kind = a
        .get("componentType")
        .and_then(Value::as_u64)
        .unwrap_or(FLOAT);
    let w = a
        .get("type")
        .and_then(Value::as_str)
        .and_then(width)
        .ok_or_else(|| format!("glTF accessor {index_} has an unknown type"))?;
    let normalized = a
        .get("normalized")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let offset = index(a, "byteOffset").unwrap_or(0);
    let layout = Layout {
        kind,
        width: w,
        normalized,
    };
    let mut values = match index(a, "bufferView") {
        Some(view) => read_view(root, buffers, view, offset, count, layout)?,
        None => vec![
            0.0;
            count
                .checked_mul(w)
                .filter(|&n| n < 1 << 30)
                .ok_or("glTF accessor is too large")?
        ],
    };
    if let Some(sparse) = a.get("sparse") {
        let n = index(sparse, "count").unwrap_or(0);
        let ix = &sparse["indices"];
        let at = read_view(
            root,
            buffers,
            index(ix, "bufferView").ok_or("glTF sparse indices have no buffer view")?,
            index(ix, "byteOffset").unwrap_or(0),
            n,
            Layout {
                kind: ix
                    .get("componentType")
                    .and_then(Value::as_u64)
                    .unwrap_or(5125),
                width: 1,
                normalized: false,
            },
        )?;
        let vs = &sparse["values"];
        let new = read_view(
            root,
            buffers,
            index(vs, "bufferView").ok_or("glTF sparse values have no buffer view")?,
            index(vs, "byteOffset").unwrap_or(0),
            n,
            layout,
        )?;
        for (k, &i) in at.iter().enumerate() {
            let i = i as usize;
            if i >= count {
                return Err(format!(
                    "glTF accessor {index_} has a sparse index out of range"
                ));
            }
            values[i * w..i * w + w].copy_from_slice(&new[k * w..k * w + w]);
        }
    }
    Ok((values, w))
}

/// `v` written as one component of glTF type `kind`.
fn put(out: &mut Vec<u8>, kind: u64, v: f32) {
    match kind {
        5120 => out.push(v as i8 as u8),
        5121 => out.push(v as u8),
        5122 => out.extend((v as i16).to_le_bytes()),
        5123 => out.extend((v as u16).to_le_bytes()),
        5125 => out.extend((v as u32).to_le_bytes()),
        _ => out.extend(v.to_le_bytes()),
    }
}

/// Unpack every Draco-compressed primitive: its indices and each
/// attribute become new accessors over one new buffer, and the extension
/// is dropped. An attribute Draco stored as floats (positions it
/// quantized come back as floats) is written as floats; one it stored as
/// integers keeps the file's own component type and normalization, so
/// colours, joints and weights read as the file meant. Returns how many
/// primitives were unpacked.
fn draco(root: &mut Value, buffers: &mut Vec<Vec<u8>>) -> Result<usize> {
    use draco_core::{decoder_buffer::DecoderBuffer, mesh::Mesh, mesh_decoder::MeshDecoder};
    // (mesh, primitive, buffer view, glTF attribute → Draco unique id).
    let mut jobs = Vec::new();
    for (m, mesh) in list(root, "meshes").iter().enumerate() {
        for (p, prim) in list(mesh, "primitives").iter().enumerate() {
            let Some(e) = prim.get("extensions").and_then(|e| e.get(DRACO)) else {
                continue;
            };
            let view = index(e, "bufferView")
                .ok_or_else(|| format!("Draco primitive {m}/{p} has no buffer view"))?;
            let ids: Vec<(String, u32)> = e
                .get("attributes")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), u32::try_from(v.as_u64()?).ok()?)))
                .collect();
            jobs.push((m, p, view, ids));
        }
    }
    if jobs.is_empty() {
        return Ok(0);
    }
    let mut data: Vec<u8> = Vec::new();
    let new_buffer = buffers.len();
    // (accessor JSON, its bytes' offset and length, the file's accessor
    // it stands for).
    let mut made: Vec<(Value, usize, usize, Option<usize>)> = Vec::new();
    // Per job: indices accessor and attribute name → accessor, as
    // positions in `made`.
    let mut wiring = Vec::new();
    for (m, p, view, ids) in &jobs {
        let v = list(root, "bufferViews")
            .get(*view)
            .ok_or_else(|| format!("Draco primitive {m}/{p}: buffer view {view} is missing"))?;
        let start = index(v, "byteOffset").unwrap_or(0);
        let length = index(v, "byteLength").unwrap_or(0);
        let bytes = index(v, "buffer")
            .and_then(|b| buffers.get(b))
            .and_then(|b| b.get(start..start.checked_add(length)?))
            .ok_or_else(|| format!("Draco primitive {m}/{p} runs past its buffer"))?;
        let mut decoded = Mesh::new();
        MeshDecoder::new()
            .decode(&mut DecoderBuffer::new(bytes), &mut decoded)
            .map_err(|e| format!("Draco primitive {m}/{p} can't be decoded: {e:?}"))?;
        let prim = &list(root, "meshes")[*m]["primitives"][*p];
        let accessor_of = |name: &str| {
            prim.pointer(&format!("/attributes/{name}"))
                .and_then(Value::as_u64)
                .and_then(|a| list(root, "accessors").get(a as usize))
        };
        let align = |data: &mut Vec<u8>| {
            while !data.len().is_multiple_of(4) {
                data.push(0);
            }
        };
        // Indices: Draco's faces, as 32-bit.
        align(&mut data);
        let at = data.len();
        for f in 0..decoded.num_faces() {
            for corner in decoded.face(draco_core::FaceIndex(f as u32)) {
                data.extend(corner.0.to_le_bytes());
            }
        }
        made.push((
            json!({"componentType": 5125, "count": decoded.num_faces() * 3, "type": "SCALAR"}),
            at,
            data.len() - at,
            index(prim, "indices"),
        ));
        let indices = made.len() - 1;
        let mut attributes = Vec::new();
        let points = decoded.num_points();
        for (name, id) in ids {
            let att = decoded.attribute_by_unique_id(*id).ok_or_else(|| {
                format!("Draco primitive {m}/{p} has no attribute {id} for {name}")
            })?;
            let original = accessor_of(name);
            let kind_name = original
                .and_then(|a| a.get("type"))
                .and_then(Value::as_str)
                .unwrap_or(match att.num_components() {
                    1 => "SCALAR",
                    2 => "VEC2",
                    3 => "VEC3",
                    _ => "VEC4",
                });
            let w = width(kind_name).ok_or_else(|| format!("{name} has an unknown type"))?;
            let values = att.read_f32s(points, w);
            let floats = att.data_type() == draco_core::DataType::Float32;
            let (kind, normalized) = match original {
                Some(a) if !floats => (
                    a.get("componentType")
                        .and_then(Value::as_u64)
                        .unwrap_or(FLOAT),
                    a.get("normalized")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                ),
                _ => (FLOAT, false),
            };
            let size = component_size(kind)
                .ok_or_else(|| format!("{name} has an unknown component type"))?;
            align(&mut data);
            let at = data.len();
            for row in values.chunks(w) {
                let before = data.len();
                for &v in row {
                    put(&mut data, kind, v);
                }
                // Each element starts 4-byte aligned.
                data.resize(before + (w * size).div_ceil(4) * 4, 0);
            }
            let mut accessor = json!({
                "componentType": kind,
                "count": points,
                "type": kind_name,
                "byteStride": (w * size).div_ceil(4) * 4,
            });
            if normalized {
                accessor["normalized"] = json!(true);
            }
            if name == "POSITION" {
                let mut lo = vec![f32::INFINITY; w];
                let mut hi = vec![f32::NEG_INFINITY; w];
                for row in values.chunks(w) {
                    for c in 0..w {
                        lo[c] = lo[c].min(row[c]);
                        hi[c] = hi[c].max(row[c]);
                    }
                }
                if points > 0 {
                    accessor["min"] = json!(lo);
                    accessor["max"] = json!(hi);
                }
            }
            let place = prim
                .pointer(&format!("/attributes/{name}"))
                .and_then(Value::as_u64)
                .map(|a| a as usize);
            made.push((accessor, at, data.len() - at, place));
            attributes.push((name.clone(), made.len() - 1));
        }
        wiring.push((indices, attributes));
    }
    let buffer = add_buffer(root, buffers, data);
    debug_assert_eq!(buffer, new_buffer);
    let first_view = list(root, "bufferViews").len();
    let o = root.as_object_mut().ok_or("glTF root isn't an object")?;
    let views = o
        .entry("bufferViews")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or("glTF buffer views aren't a list")?;
    for (accessor, at, length, _) in &made {
        let mut view = json!({"buffer": buffer, "byteOffset": at, "byteLength": length});
        if let Some(stride) = accessor.get("byteStride") {
            view["byteStride"] = stride.clone();
        }
        views.push(view);
    }
    let accessors = o
        .entry("accessors")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or("glTF accessors aren't a list")?;
    // Each made accessor takes the place of the file's (which has no data
    // of its own) the first time; a file accessor two Draco primitives
    // share gets a new one for the second.
    let mut taken = std::collections::BTreeSet::new();
    let mut slot = Vec::with_capacity(made.len());
    for (k, (accessor, _, _, place)) in made.into_iter().enumerate() {
        let mut accessor = accessor;
        if let Some(a) = accessor.as_object_mut() {
            a.remove("byteStride");
        }
        accessor["bufferView"] = json!(first_view + k);
        match place.filter(|&p| p < accessors.len() && taken.insert(p)) {
            Some(p) => {
                accessors[p] = accessor;
                slot.push(p);
            }
            None => {
                accessors.push(accessor);
                slot.push(accessors.len() - 1);
            }
        }
    }
    let meshes = o
        .get_mut("meshes")
        .and_then(Value::as_array_mut)
        .ok_or("glTF meshes missing")?;
    for ((m, p, _, _), (indices, attributes)) in jobs.iter().zip(wiring) {
        let prim = &mut meshes[*m]["primitives"][*p];
        prim["indices"] = json!(slot[indices]);
        for (name, a) in attributes {
            prim["attributes"][name.as_str()] = json!(slot[a]);
        }
        if let Some(e) = prim.get_mut("extensions").and_then(Value::as_object_mut) {
            e.remove(DRACO);
        }
    }
    Ok(jobs.len())
}

/// Attributes the reader takes as floats.
fn takes_floats(name: &str) -> bool {
    matches!(name, "POSITION" | "NORMAL" | "TANGENT") || name.starts_with("TEXCOORD_")
}

fn dequantize(root: &mut Value, buffers: &mut Vec<Vec<u8>>) -> Result<usize> {
    let mut wanted = std::collections::BTreeSet::new();
    for mesh in list(root, "meshes") {
        for p in list(mesh, "primitives") {
            let sets = std::iter::once(p.get("attributes"))
                .chain(list(p, "targets").iter().map(Some))
                .flatten();
            for set in sets {
                let Some(set) = set.as_object() else { continue };
                for (name, a) in set {
                    if let Some(a) = a.as_u64().filter(|_| takes_floats(name)) {
                        wanted.insert(a as usize);
                    }
                }
            }
        }
    }
    let accessors = list(root, "accessors");
    let convert: Vec<usize> = wanted
        .into_iter()
        .filter(|&a| {
            accessors.get(a).is_some_and(|a| {
                a.get("componentType").and_then(Value::as_u64) != Some(FLOAT)
                    || a.get("sparse").is_some()
            })
        })
        .collect();
    if convert.is_empty() {
        return Ok(0);
    }
    let mut data = Vec::new();
    let mut made = Vec::new();
    for &a in &convert {
        let (values, w) = accessor_values(root, buffers, a)?;
        let mut min = vec![f64::INFINITY; w];
        let mut max = vec![f64::NEG_INFINITY; w];
        for row in values.chunks_exact(w) {
            for c in 0..w {
                min[c] = min[c].min(row[c]);
                max[c] = max[c].max(row[c]);
            }
        }
        let offset = data.len();
        for v in &values {
            data.extend_from_slice(&(*v as f32).to_le_bytes());
        }
        made.push((a, offset, data.len() - offset, min, max, values.is_empty()));
    }
    let buffer = add_buffer(root, buffers, data);
    for (a, offset, length, min, max, empty) in made {
        let views = root
            .as_object_mut()
            .map(|o| o.entry("bufferViews").or_insert_with(|| json!([])))
            .and_then(Value::as_array_mut)
            .ok_or("glTF buffer views missing")?;
        views.push(json!({ "buffer": buffer, "byteOffset": offset, "byteLength": length.max(1) }));
        let view = views.len() - 1;
        let accessor = &mut root["accessors"][a];
        let Some(o) = accessor.as_object_mut() else {
            continue;
        };
        o.insert("bufferView".into(), json!(view));
        o.insert("byteOffset".into(), json!(0));
        o.insert("componentType".into(), json!(FLOAT));
        o.remove("normalized");
        o.remove("sparse");
        if empty {
            o.remove("min");
            o.remove("max");
        } else {
            o.insert("min".into(), json!(min));
            o.insert("max".into(), json!(max));
        }
    }
    Ok(convert.len())
}
