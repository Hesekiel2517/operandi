//! A glTF file's buffers, made plain before the scene is read (glTF
//! stage 2): meshopt-compressed buffer views are decoded, and quantized
//! vertex attributes (KHR_mesh_quantization) are turned into floats, so
//! the rest of the reader only ever sees plain float data.
//!
//! Both steps rewrite the JSON in place: a decoded view or a converted
//! accessor keeps its index and points into a new buffer appended to
//! `buffers` (and to the JSON's `buffers` list, without a URI).
use super::gltf_io;
use super::gltf_meshopt::{self, Filter, Mode};
use crate::Result;
use serde_json::{Value, json};
use std::path::Path;

/// The names under which meshopt compression is written.
pub const MESHOPT: [&str; 2] = ["EXT_meshopt_compression", "KHR_meshopt_compression"];

const FLOAT: u64 = 5126;

/// What the preparation changed, for the import notes.
#[derive(Debug, Default)]
pub struct Prepared {
    pub buffers: Vec<Vec<u8>>,
    pub decoded_views: usize,
    pub dequantized: usize,
}

/// Load every buffer, decode meshopt views and dequantize attributes.
pub fn prepare(root: &mut Value, blob: Option<Vec<u8>>, folder: Option<&Path>) -> Result<Prepared> {
    let mut out = Prepared {
        buffers: load(root, blob, folder)?,
        ..Default::default()
    };
    out.decoded_views = meshopt(root, &mut out.buffers)?;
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
