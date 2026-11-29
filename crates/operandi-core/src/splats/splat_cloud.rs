//! Gaussian splat clouds: reading 3D Gaussian Splatting `.ply` files (the
//! layout from Kerbl et al., *3D Gaussian Splatting for Real-Time Radiance
//! Field Rendering*, 2023) into splats the viewport can draw, and writing a
//! cleaned-up copy back with every attribute kept.
//!
//! A 3DGS file is an ordinary binary PLY whose `vertex` element carries
//! `x y z`, `f_dc_0..2` (spherical-harmonic band 0, the base colour),
//! `f_rest_*` (higher SH bands), `opacity` (before a sigmoid), `scale_0..2`
//! (log sigma per axis) and `rot_0..3` (a quaternion, w first). Only
//! `binary_little_endian` files with all-float32 properties are read, the
//! layout every trainer writes.
//!
//! Adapted from GSplatKit `source/gs_ply.hpp` at commit
//! eb5d12515a50067992cf1cb1480c8ed66c177210 (github.com/Hesekiel2517/GSplatKit),
//! moved from C++ to Rust and from file seeks to a byte slice. No code of
//! the 3DGS reference implementation is used.
//!
//! Copyright (c) 2026 Leonard Billeke. Licensed under the MIT licence; the
//! full text is in `LICENSES/MIT-GSplatKit.txt`.

use crate::Result;
use glam::{Quat, Vec3};

/// SH band 0 constant: colour = 0.5 + C0 * f_dc.
pub const SH_C0: f32 = 0.282_094_8;

/// One splat, decoded for drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splat {
    pub position: Vec3,
    /// Half-axis along the largest sigma (world units, size scale applied).
    pub axis_u: Vec3,
    /// Half-axis along the second largest sigma.
    pub axis_v: Vec3,
    /// Base colour (SH band 0), 0..1.
    pub rgb: Vec3,
    /// Opacity after the sigmoid, 0..1.
    pub alpha: f32,
    /// Largest linear sigma, before the size scale (the "Hide Above Size"
    /// filter compares against it).
    pub max_scale: f32,
    /// SH band 1: `[coefficient 0..3][channel r, g, b]`, zero without SH.
    pub sh1: [f32; 9],
    /// World-space extent, for culling.
    pub radius: f32,
    /// The record's index in the source file.
    pub index: u32,
}

/// How a file is read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadOptions {
    /// Keep at most this many splats by uniform subsampling; 0 keeps all.
    pub max_points: u32,
    /// Turn the file's COLMAP axes (Y down, Z forward) into Y up: a 180°
    /// rotation about X. Most trainers write COLMAP axes.
    pub flip_axes: bool,
    /// Multiplies every splat's size.
    pub size_scale: f32,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self {
            max_points: 0,
            flip_axes: true,
            size_scale: 1.0,
        }
    }
}

/// The loaded cloud.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SplatCloud {
    pub splats: Vec<Splat>,
    /// Records in the file.
    pub total_count: u32,
    /// Subsampling step: every `step`-th record was read.
    pub step: u32,
    /// The file carries SH band 1.
    pub has_sh: bool,
}

impl SplatCloud {
    /// Axis-aligned bounds of the splat centres, or `None` when empty.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let first = self.splats.first()?.position;
        Some(self.splats.iter().fold((first, first), |(lo, hi), s| {
            (lo.min(s.position), hi.max(s.position))
        }))
    }
}

/// The parsed header of a 3DGS PLY.
#[derive(Clone, Debug, PartialEq)]
pub struct SplatHeader {
    /// Vertex property names, in record order (all float32).
    pub properties: Vec<String>,
    pub count: u32,
    /// Byte offset of the first record.
    pub data_offset: usize,
}

impl SplatHeader {
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.properties.iter().position(|p| p == name)
    }
    /// Bytes per record.
    pub fn record_bytes(&self) -> usize {
        self.properties.len() * 4
    }
}

/// True when `bytes` is a PLY whose vertex element has the 3DGS
/// properties. Cheap: reads only the header. The mesh PLY reader uses this
/// to hand splat files over instead of importing a point mesh.
pub fn is_splat_ply(bytes: &[u8]) -> bool {
    let Some(text) = header_text(bytes) else {
        return false;
    };
    let mut in_vertex = false;
    let mut found = [false; 4];
    for line in text.lines() {
        let mut words = line.split_ascii_whitespace();
        match words.next() {
            Some("element") => in_vertex = words.next() == Some("vertex"),
            Some("property") if in_vertex => {
                let name = words.last().unwrap_or("");
                for (slot, want) in found
                    .iter_mut()
                    .zip(["f_dc_0", "opacity", "scale_0", "rot_0"])
                {
                    *slot |= name == want;
                }
            }
            _ => {}
        }
    }
    found.iter().all(|f| *f)
}

/// The header lines up to and including `end_header`, when `bytes` starts
/// like a PLY.
fn header_text(bytes: &[u8]) -> Option<&str> {
    if !bytes.starts_with(b"ply") {
        return None;
    }
    let end = find(bytes, b"end_header")?;
    std::str::from_utf8(&bytes[..end + b"end_header".len()]).ok()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    // Headers are short; the body can be gigabytes, so stop looking after
    // a generous header size.
    let limit = hay.len().min(1 << 20);
    hay[..limit].windows(needle.len()).position(|w| w == needle)
}

/// Reads the header. Errors name what's unsupported.
pub fn read_header(bytes: &[u8]) -> Result<SplatHeader> {
    if !bytes.starts_with(b"ply") {
        return Err("not a PLY file".into());
    }
    let end = find(bytes, b"end_header").ok_or("PLY header has no end_header")?;
    let text =
        std::str::from_utf8(&bytes[..end]).map_err(|_| "PLY header is not text".to_string())?;
    // The body starts after the line break that ends `end_header`.
    let mut data_offset = end + b"end_header".len();
    if bytes.get(data_offset) == Some(&b'\r') {
        data_offset += 1;
    }
    if bytes.get(data_offset) == Some(&b'\n') {
        data_offset += 1;
    }

    let mut little_endian = false;
    let mut element_index = 0usize;
    let mut in_vertex = false;
    let mut count = None;
    let mut properties = Vec::new();
    for line in text.lines() {
        let mut words = line.split_ascii_whitespace();
        match words.next() {
            Some("format") => little_endian = words.next() == Some("binary_little_endian"),
            Some("element") => {
                let name = words.next().unwrap_or("");
                in_vertex = name == "vertex";
                if in_vertex {
                    if element_index != 0 {
                        return Err("the vertex element must come first".into());
                    }
                    let n = words.next().and_then(|w| w.parse::<u32>().ok());
                    count = Some(n.ok_or("vertex element has no count")?);
                }
                element_index += 1;
            }
            Some("property") if in_vertex => {
                let kind = words.next().unwrap_or("");
                if kind != "float" && kind != "float32" {
                    return Err(format!("unsupported splat property type {kind}"));
                }
                let name = words.next().ok_or("property has no name")?;
                properties.push(name.to_string());
            }
            _ => {}
        }
    }
    if !little_endian {
        return Err("only binary_little_endian splat files are supported".into());
    }
    let count = count.filter(|n| *n > 0).ok_or("no vertex element")?;
    if properties.is_empty() {
        return Err("no vertex properties".into());
    }
    Ok(SplatHeader {
        properties,
        count,
        data_offset,
    })
}

fn sigmoid(x: f32) -> f32 {
    if x < -30.0 {
        0.0
    } else if x > 30.0 {
        1.0
    } else {
        1.0 / (1.0 + (-x).exp())
    }
}

/// The 180° rotation about X that turns COLMAP axes into Y up.
pub fn flip_rotation() -> Quat {
    Quat::from_xyzw(1.0, 0.0, 0.0, 0.0)
}

/// Reads a 3DGS PLY.
pub fn load(bytes: &[u8], options: LoadOptions) -> Result<SplatCloud> {
    let header = read_header(bytes)?;
    let at = |name: &str| header.index_of(name);
    let (Some(ix), Some(iy), Some(iz)) = (at("x"), at("y"), at("z")) else {
        return Err("missing 3DGS properties (x, y, z)".into());
    };
    let (Some(ir), Some(io), Some(is0)) = (at("f_dc_0"), at("opacity"), at("scale_0")) else {
        return Err("missing 3DGS properties (f_dc_0, opacity, scale_0)".into());
    };
    let (ig, ib) = (at("f_dc_1"), at("f_dc_2"));
    let (is1, is2) = (at("scale_1"), at("scale_2"));
    let iq0 = at("rot_0").filter(|i| i + 3 < header.properties.len());
    // f_rest is channel-major: 0..14 red, 15..29 green, 30..44 blue. Band 1
    // is the first three coefficients of each channel.
    let ish = at("f_rest_0").filter(|_| at("f_rest_32").is_some());

    let record_bytes = header.record_bytes();
    let available = (bytes.len().saturating_sub(header.data_offset) / record_bytes) as u32;
    let count = header.count.min(available);
    if count == 0 {
        return Err("splat file has no records".into());
    }
    let step = if options.max_points > 0 {
        count.div_ceil(options.max_points).max(1)
    } else {
        1
    };
    // Subsampling thins the surface; grow the survivors so they still
    // cover it (area per splat grows by `step`, radius by its root).
    let size_scale = options.size_scale * (step as f32).sqrt();
    let flip = options.flip_axes;

    let mut splats = Vec::with_capacity((count / step + 1) as usize);
    let mut record = vec![0f32; header.properties.len()];
    for i in (0..count).step_by(step as usize) {
        let start = header.data_offset + i as usize * record_bytes;
        for (value, chunk) in record
            .iter_mut()
            .zip(bytes[start..start + record_bytes].as_chunks::<4>().0)
        {
            *value = f32::from_le_bytes(*chunk);
        }
        let r = |i: Option<usize>, or: f32| i.map_or(or, |i| record[i]);

        let mut position = Vec3::new(record[ix], record[iy], record[iz]);
        if flip {
            position.y = -position.y;
            position.z = -position.z;
        }
        let rgb = (Vec3::splat(0.5) + SH_C0 * Vec3::new(record[ir], r(ig, 0.0), r(ib, 0.0)))
            .clamp(Vec3::ZERO, Vec3::ONE);
        let alpha = sigmoid(record[io]);
        let sigma = Vec3::new(
            record[is0].exp(),
            r(is1, record[is0]).exp(),
            r(is2, record[is0]).exp(),
        );
        let max_scale = sigma.max_element();

        let mut rotation = Quat::IDENTITY;
        if let Some(q) = iq0 {
            // The file stores w, x, y, z.
            let raw = Quat::from_xyzw(record[q + 1], record[q + 2], record[q + 3], record[q]);
            if raw.length_squared() > 1e-24 {
                rotation = raw.normalize();
            }
            if flip {
                rotation = flip_rotation() * rotation;
            }
        }
        let mut sh1 = [0f32; 9];
        if let Some(sh) = ish {
            for (c, coefficient) in sh1.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                for (channel, value) in coefficient.iter_mut().enumerate() {
                    let mut v = record[sh + channel * 15 + c];
                    // 180° about X flips the y and z basis functions.
                    if flip && (c == 0 || c == 1) {
                        v = -v;
                    }
                    *value = v;
                }
            }
        }

        // The two largest axes span the splat's disc.
        let columns = [rotation * Vec3::X, rotation * Vec3::Y, rotation * Vec3::Z];
        let mut order = [0usize, 1, 2];
        order.sort_by(|a, b| sigma[*b].total_cmp(&sigma[*a]));
        let axis_u = columns[order[0]] * sigma[order[0]] * size_scale;
        let axis_v = columns[order[1]] * sigma[order[1]] * size_scale;
        splats.push(Splat {
            position,
            axis_u,
            axis_v,
            rgb,
            alpha,
            max_scale,
            sh1,
            radius: axis_u.length().max(axis_v.length()),
            index: i,
        });
    }
    Ok(SplatCloud {
        splats,
        total_count: count,
        step,
        has_sh: ish.is_some(),
    })
}

/// Writes the records named by `keep` (indices into the source file, in
/// any order; written in that order) as a new 3DGS PLY. The records are
/// byte copies, so every attribute (all SH bands, extra properties)
/// survives unchanged.
pub fn write_records(source: &[u8], keep: &[u32]) -> Result<Vec<u8>> {
    write_records_with(source, keep, |_, _, _| {})
}

/// [`write_records`], letting `patch` change each record's values first
/// (`patch(source index, header, values)`); a record `patch` leaves alone
/// is still a byte copy. Bake writes deformed splats this way.
pub fn write_records_with(
    source: &[u8],
    keep: &[u32],
    mut patch: impl FnMut(u32, &SplatHeader, &mut [f32]),
) -> Result<Vec<u8>> {
    let header = read_header(source)?;
    let mut values = vec![0f32; header.properties.len()];
    let mut before = values.clone();
    let record_bytes = header.record_bytes();
    let mut out = Vec::with_capacity(256 + keep.len() * record_bytes);
    out.extend_from_slice(
        format!(
            "ply\nformat binary_little_endian 1.0\nelement vertex {}\n",
            keep.len()
        )
        .as_bytes(),
    );
    for name in &header.properties {
        out.extend_from_slice(format!("property float {name}\n").as_bytes());
    }
    out.extend_from_slice(b"end_header\n");
    for &i in keep {
        let start = header.data_offset + i as usize * record_bytes;
        let record = source
            .get(start..start + record_bytes)
            .ok_or_else(|| format!("splat {i} is past the end of the source file"))?;
        for (value, chunk) in values.iter_mut().zip(record.as_chunks::<4>().0) {
            *value = f32::from_le_bytes(*chunk);
        }
        before.copy_from_slice(&values);
        patch(i, &header, &mut values);
        if values
            .iter()
            .zip(&before)
            .all(|(a, b)| a.to_bits() == b.to_bits())
        {
            out.extend_from_slice(record);
        } else {
            values
                .iter()
                .for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
        }
    }
    Ok(out)
}
