//! The meshoptimizer bitstream decoder for EXT_meshopt_compression and
//! KHR_meshopt_compression (glTF stage 2).
//!
//! A port of meshoptimizer's reference decoder
//! (`js/meshopt_decoder_reference.js`, MIT, © 2016-2026 Arseny
//! Kapoulkine; the reference decoder by Jasper St. Pierre), by way of
//! glTFKit's Python port (MIT, © 2026 Leonard Billeke). See
//! docs/DEPENDENCIES.md for both notices. Every read is bounds-checked, so
//! a damaged stream is an error, never a panic.
use crate::Result;

/// How a compressed buffer view is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Attributes,
    Triangles,
    Indices,
}

/// The filter applied after the vertex codec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    None,
    Octahedral,
    Quaternion,
    Exponential,
    Color,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "ATTRIBUTES" => Self::Attributes,
            "TRIANGLES" => Self::Triangles,
            "INDICES" => Self::Indices,
            _ => return None,
        })
    }
}

impl Filter {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "NONE" => Self::None,
            "OCTAHEDRAL" => Self::Octahedral,
            "QUATERNION" => Self::Quaternion,
            "EXPONENTIAL" => Self::Exponential,
            "COLOR" => Self::Color,
            _ => return None,
        })
    }
}

/// Decode `count` elements of `stride` bytes from `src`.
pub fn decode(
    mode: Mode,
    filter: Filter,
    count: usize,
    stride: usize,
    src: &[u8],
) -> Result<Vec<u8>> {
    let size = count
        .checked_mul(stride)
        .filter(|&n| n <= MAX_BYTES)
        .ok_or("meshopt buffer view is too large")?;
    match mode {
        Mode::Attributes => {
            if stride == 0 || !stride.is_multiple_of(4) || stride > 256 {
                return Err(format!("meshopt vertex stride {stride} is invalid"));
            }
            let mut out = vertices(count, stride, src)?;
            apply_filter(&mut out, filter, count, stride)?;
            Ok(out)
        }
        Mode::Triangles | Mode::Indices => {
            if stride != 2 && stride != 4 {
                return Err(format!("meshopt index stride {stride} is invalid"));
            }
            let indices = if mode == Mode::Triangles {
                triangles(count, src)?
            } else {
                sequence(count, src)?
            };
            let mut out = Vec::with_capacity(size);
            for i in indices {
                if stride == 2 {
                    out.extend_from_slice(&(i as u16).to_le_bytes());
                } else {
                    out.extend_from_slice(&i.to_le_bytes());
                }
            }
            Ok(out)
        }
    }
}

/// Larger decoded views are refused (a damaged count, not a real mesh).
const MAX_BYTES: usize = 1 << 31;

fn bad() -> String {
    "meshopt data is damaged".into()
}

fn at(src: &[u8], i: usize) -> Result<u8> {
    src.get(i).copied().ok_or_else(bad)
}

fn slice(src: &[u8], from: usize, n: usize) -> Result<&[u8]> {
    src.get(from..from.checked_add(n).ok_or_else(bad)?)
        .ok_or_else(bad)
}

fn dezig8(v: u8) -> u8 {
    (v >> 1) ^ 0u8.wrapping_sub(v & 1)
}

fn dezig16(v: u16) -> u16 {
    (v >> 1) ^ 0u16.wrapping_sub(v & 1)
}

fn dezig32(v: u32) -> u32 {
    (v >> 1) ^ 0u32.wrapping_sub(v & 1)
}

/// Bits per delta for each header mode: v0, then v1 with control 0 and 1.
const HEADER_MODES: [[u8; 4]; 3] = [[0, 2, 4, 8], [0, 1, 2, 4], [1, 2, 4, 8]];

fn vertices(count: usize, stride: usize, src: &[u8]) -> Result<Vec<u8>> {
    let head = at(src, 0)?;
    if head != 0xA0 && head != 0xA1 {
        return Err(format!("meshopt vertex header {head:#x} is unknown"));
    }
    let version = head & 0x0F;
    let max_block = ((0x2000 / stride) & !0x0F).min(0x100);
    let tail_size = if version == 0 {
        stride
    } else {
        stride + stride / 4
    };
    let padded = tail_size.max(if version == 0 { 32 } else { 24 });
    if src.len() < 1 + padded {
        return Err(bad());
    }
    let tail = src.len() - tail_size;
    let mut temp = src[tail..tail + stride].to_vec();
    let channels = &src[tail + stride..tail + tail_size];
    let mut out = vec![0u8; count * stride];
    let mut deltas = vec![0u8; max_block * stride];
    let mut offs = 1usize;
    let mut base = 0;
    while base < count {
        let n = (count - base).min(max_block);
        let groups = n.div_ceil(16);
        let header_bytes = groups.div_ceil(4);
        let control_offs = offs;
        if version != 0 {
            offs += stride / 4;
        }
        deltas.fill(0);
        for byte in 0..stride {
            let row = byte * n;
            let control = if version == 0 {
                0
            } else {
                (at(src, control_offs + (byte >> 2))? >> ((byte & 3) << 1)) & 3
            };
            if control == 2 {
                continue;
            }
            if control == 3 {
                deltas[row..row + n].copy_from_slice(slice(src, offs, n)?);
                offs += n;
                continue;
            }
            let hdr = offs;
            offs += header_bytes;
            let modes = HEADER_MODES[if version == 0 {
                0
            } else {
                control as usize + 1
            }];
            for g in 0..groups {
                let mode = (at(src, hdr + (g >> 2))? >> ((g & 3) << 1)) & 3;
                let bits = modes[mode as usize];
                let d0 = row + (g << 4);
                // The last group of a block may run past `n`: those deltas
                // land in the next row (or the spare tail) and are unused,
                // exactly as in the reference decoder.
                let mut put = |m: usize, v: u8| {
                    if let Some(d) = deltas.get_mut(d0 + m) {
                        *d = v;
                    }
                };
                match bits {
                    0 => {}
                    8 => {
                        let block = slice(src, offs, 16)?;
                        for (m, &v) in block.iter().enumerate() {
                            put(m, v);
                        }
                        offs += 16;
                    }
                    _ => {
                        let sel = offs;
                        offs += usize::from(bits) * 2;
                        for m in 0..16 {
                            let (shift, mask, idx) = match bits {
                                1 => (m & 7, 1u8, m >> 3),
                                2 => (6 - ((m & 3) << 1), 3, m >> 2),
                                _ => (4 - ((m & 1) << 2), 0x0F, m >> 1),
                            };
                            let mut d = (at(src, sel + idx)? >> shift) & mask;
                            if d == mask {
                                d = at(src, offs)?;
                                offs += 1;
                            }
                            put(m, d);
                        }
                    }
                }
            }
        }
        for elem in 0..n {
            let dst = (base + elem) * stride;
            for group in (0..stride).step_by(4) {
                let channel = if version == 0 {
                    0
                } else {
                    channels[group >> 2]
                };
                let delta = |byte: usize| deltas[byte * n + elem];
                match channel & 3 {
                    0 => {
                        for byte in group..group + 4 {
                            let v = temp[byte].wrapping_add(dezig8(delta(byte)));
                            temp[byte] = v;
                            out[dst + byte] = v;
                        }
                    }
                    1 => {
                        for byte in [group, group + 2] {
                            let d = u16::from_le_bytes([delta(byte), delta(byte + 1)]);
                            let t = u16::from_le_bytes([temp[byte], temp[byte + 1]]);
                            let v = t.wrapping_add(dezig16(d)).to_le_bytes();
                            temp[byte..byte + 2].copy_from_slice(&v);
                            out[dst + byte..dst + byte + 2].copy_from_slice(&v);
                        }
                    }
                    2 => {
                        let d = u32::from_le_bytes([
                            delta(group),
                            delta(group + 1),
                            delta(group + 2),
                            delta(group + 3),
                        ]);
                        let t = u32::from_le_bytes([
                            temp[group],
                            temp[group + 1],
                            temp[group + 2],
                            temp[group + 3],
                        ]);
                        let v = (t ^ d.rotate_right(u32::from(channel >> 4))).to_le_bytes();
                        temp[group..group + 4].copy_from_slice(&v);
                        out[dst + group..dst + group + 4].copy_from_slice(&v);
                    }
                    _ => return Err(bad()),
                }
            }
        }
        base += n;
    }
    if offs != src.len() - padded {
        return Err(bad());
    }
    Ok(out)
}

fn apply_filter(out: &mut [u8], filter: Filter, count: usize, stride: usize) -> Result<()> {
    let round = |x: f64| (x + 0.5).floor() as i64;
    match filter {
        Filter::None => {}
        Filter::Octahedral => {
            if stride != 4 && stride != 8 {
                return Err(bad());
            }
            let wide = stride == 8;
            let max = if wide { 32767.0 } else { 127.0 };
            for e in out.chunks_exact_mut(stride).take(count) {
                let get = |e: &[u8], k: usize| -> f64 {
                    if wide {
                        f64::from(i16::from_le_bytes([e[2 * k], e[2 * k + 1]]))
                    } else {
                        f64::from(e[k] as i8)
                    }
                };
                let one = get(e, 2);
                let mut x = get(e, 0) / one;
                let mut y = get(e, 1) / one;
                let z = 1.0 - x.abs() - y.abs();
                let t = (-z).max(0.0);
                x -= if x >= 0.0 { t } else { -t };
                y -= if y >= 0.0 { t } else { -t };
                let h = max / (x * x + y * y + z * z).sqrt();
                for (k, v) in [x, y, z].into_iter().enumerate() {
                    let r = js_int(v * h, round);
                    if wide {
                        e[2 * k..2 * k + 2].copy_from_slice(&(r as i16).to_le_bytes());
                    } else {
                        e[k] = r as i8 as u8;
                    }
                }
            }
        }
        Filter::Quaternion => {
            if stride != 8 {
                return Err(bad());
            }
            for e in out.as_chunks_mut::<8>().0.iter_mut().take(count) {
                let c = |k: usize| i16::from_le_bytes([e[2 * k], e[2 * k + 1]]);
                let iw = c(3);
                let max = (iw & 3) as usize;
                let s = std::f64::consts::FRAC_1_SQRT_2 / f64::from(iw | 3);
                let x = f64::from(c(0)) * s;
                let y = f64::from(c(1)) * s;
                let z = f64::from(c(2)) * s;
                let w = (1.0 - x * x - y * y - z * z).max(0.0).sqrt();
                let mut q = [0i16; 4];
                q[(max + 1) % 4] = js_int(x * 32767.0, round) as i16;
                q[(max + 2) % 4] = js_int(y * 32767.0, round) as i16;
                q[(max + 3) % 4] = js_int(z * 32767.0, round) as i16;
                q[max] = js_int(w * 32767.0, round) as i16;
                for (k, v) in q.into_iter().enumerate() {
                    e[2 * k..2 * k + 2].copy_from_slice(&v.to_le_bytes());
                }
            }
        }
        Filter::Exponential => {
            for w in out
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .take(count * stride / 4)
            {
                let v = i32::from_le_bytes([w[0], w[1], w[2], w[3]]);
                let exp = v >> 24;
                let mantissa = (v << 8) >> 8;
                let scale = f32::from_bits(((exp + 127) as u32) << 23);
                let f = (f64::from(scale) * f64::from(mantissa)) as f32;
                w.copy_from_slice(&f.to_le_bytes());
            }
        }
        Filter::Color => {
            if stride != 4 && stride != 8 {
                return Err(bad());
            }
            let wide = stride == 8;
            let max = f64::from((1u32 << (stride * 2)) - 1);
            for e in out.chunks_exact_mut(stride).take(count) {
                let (u, s): (Vec<i64>, Vec<i64>) = (0..4)
                    .map(|k| {
                        if wide {
                            let b = [e[2 * k], e[2 * k + 1]];
                            (
                                i64::from(u16::from_le_bytes(b)),
                                i64::from(i16::from_le_bytes(b)),
                            )
                        } else {
                            (i64::from(e[k]), i64::from(e[k] as i8))
                        }
                    })
                    .unzip();
                let (y, co, cg, ai) = (u[0], s[1], s[2], u[3]);
                let bits = 64 - i64::from(ai.leading_zeros());
                let scale_a = (1i64 << bits) - 1;
                let rgba = if scale_a == 0 {
                    [0; 4]
                } else {
                    let mut a = ai & (scale_a >> 1);
                    a = (a << 1) | (a & 1);
                    let ss = max / scale_a as f64;
                    [y + co - cg, y + cg, y - co - cg, a].map(|v| round(v as f64 * ss))
                };
                for (k, v) in rgba.into_iter().enumerate() {
                    if wide {
                        e[2 * k..2 * k + 2].copy_from_slice(&(v as u16).to_le_bytes());
                    } else {
                        e[k] = v as u8;
                    }
                }
            }
        }
    }
    Ok(())
}

/// JavaScript's typed-array store of a rounded number (NaN stores 0).
fn js_int(x: f64, round: impl Fn(f64) -> i64) -> i64 {
    if x.is_finite() { round(x) } else { 0 }
}

fn leb(src: &[u8], offs: &mut usize) -> Result<u32> {
    let mut n = 0u32;
    let mut shift = 0;
    loop {
        let b = at(src, *offs)?;
        *offs += 1;
        if shift < 32 {
            n |= u32::from(b & 0x7F) << shift;
        }
        if b < 0x80 {
            return Ok(n);
        }
        shift += 7;
        if shift > 35 {
            return Err(bad());
        }
    }
}

struct Fifo<const N: usize> {
    data: [u32; N],
    offset: usize,
}

impl<const N: usize> Fifo<N> {
    fn new() -> Self {
        Self {
            data: [0; N],
            offset: 0,
        }
    }
    fn read(&self, n: usize) -> u32 {
        self.data[(self.offset + N * 2 - 1 - n) & (N - 1)]
    }
    fn push(&mut self, v: u32) {
        self.data[self.offset] = v;
        self.offset = (self.offset + 1) & (N - 1);
    }
}

fn triangles(count: usize, src: &[u8]) -> Result<Vec<u32>> {
    if at(src, 0)? != 0xE1 || !count.is_multiple_of(3) {
        return Err("meshopt index header is unknown".into());
    }
    let tris = count / 3;
    if src.len() < 1 + tris + 16 {
        return Err(bad());
    }
    let mut data = 1 + tris;
    let aux = src.len() - 16;
    let mut edges = Fifo::<32>::new();
    let mut verts = Fifo::<16>::new();
    let (mut next, mut last) = (0u32, 0u32);
    let mut out = Vec::with_capacity(count);
    for code in (1usize..).take(tris) {
        let c0 = src[code];
        let (b0, b1) = (usize::from(c0 >> 4), c0 & 0x0F);
        let mut fresh = || {
            let v = next;
            next = next.wrapping_add(1);
            v
        };
        if b0 < 0x0F {
            let a = edges.read(b0 << 1);
            let b = edges.read((b0 << 1) + 1);
            let c = match b1 {
                0 => {
                    let c = fresh();
                    verts.push(c);
                    c
                }
                1..=0x0C => verts.read(usize::from(b1)),
                0x0D => {
                    last = last.wrapping_sub(1);
                    verts.push(last);
                    last
                }
                0x0E => {
                    last = last.wrapping_add(1);
                    verts.push(last);
                    last
                }
                _ => {
                    last = last.wrapping_add(dezig32(leb(src, &mut data)?));
                    verts.push(last);
                    last
                }
            };
            edges.push(b);
            edges.push(c);
            edges.push(c);
            edges.push(a);
            out.extend([a, b, c]);
        } else {
            let (a, b, c, push_b, push_c);
            if b1 < 0x0E {
                let e = src[aux + usize::from(b1)];
                let (z, w) = (usize::from(e >> 4), usize::from(e & 0x0F));
                a = fresh();
                b = if z == 0 { fresh() } else { verts.read(z - 1) };
                c = if w == 0 { fresh() } else { verts.read(w - 1) };
                push_b = z == 0;
                push_c = w == 0;
            } else {
                let e = at(src, data)?;
                data += 1;
                if e == 0 {
                    next = 0;
                }
                let (z, w) = (usize::from(e >> 4), usize::from(e & 0x0F));
                let mut decode = |data: &mut usize| -> Result<u32> {
                    last = last.wrapping_add(dezig32(leb(src, data)?));
                    Ok(last)
                };
                a = if b1 == 0x0E {
                    let v = next;
                    next = next.wrapping_add(1);
                    v
                } else {
                    decode(&mut data)?
                };
                b = match z {
                    0 => {
                        let v = next;
                        next = next.wrapping_add(1);
                        v
                    }
                    0x0F => decode(&mut data)?,
                    _ => verts.read(z - 1),
                };
                c = match w {
                    0 => {
                        let v = next;
                        next = next.wrapping_add(1);
                        v
                    }
                    0x0F => decode(&mut data)?,
                    _ => verts.read(w - 1),
                };
                push_b = z == 0 || z == 0x0F;
                push_c = w == 0 || w == 0x0F;
            }
            verts.push(a);
            if push_b {
                verts.push(b);
            }
            if push_c {
                verts.push(c);
            }
            for v in [a, b, b, c, c, a] {
                edges.push(v);
            }
            out.extend([a, b, c]);
        }
    }
    Ok(out)
}

fn sequence(count: usize, src: &[u8]) -> Result<Vec<u32>> {
    if at(src, 0)? != 0xD1 {
        return Err("meshopt index sequence header is unknown".into());
    }
    let mut offs = 1;
    let mut last = [0u32; 2];
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let v = leb(src, &mut offs)?;
        let k = (v & 1) as usize;
        last[k] = last[k].wrapping_add(dezig32(v >> 1));
        out.push(last[k]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    /// Streams written by meshoptimizer's own encoder (npm meshoptimizer)
    /// with what its decoder makes of them: vertex codec v0 and v1 at
    /// several levels, every filter, index buffers and sequences.
    #[test]
    fn decodes_like_meshoptimizer() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("testdata/meshopt_cases.json")).unwrap();
        let b64 = |v: &serde_json::Value| {
            base64::engine::general_purpose::STANDARD
                .decode(v.as_str().unwrap())
                .unwrap()
        };
        assert!(cases.len() >= 18);
        for (i, c) in cases.iter().enumerate() {
            let mode = Mode::parse(c["mode"].as_str().unwrap()).unwrap();
            let filter = Filter::parse(c["filter"].as_str().unwrap()).unwrap();
            let count = c["count"].as_u64().unwrap() as usize;
            let stride = c["stride"].as_u64().unwrap() as usize;
            let got = decode(mode, filter, count, stride, &b64(&c["src"])).unwrap();
            let want = b64(&c["expected"]);
            let what = format!("case {i}: {mode:?} {filter:?} stride {stride}");
            if matches!(filter, Filter::None | Filter::Exponential) {
                assert_eq!(got, want, "{what}");
                continue;
            }
            // The filters follow the reference decoder's double-precision
            // maths; meshoptimizer's own decoder works in single
            // precision, so a rounding step may land one unit apart.
            assert_eq!(got.len(), want.len(), "{what}");
            let unit = if stride == 8 { 2 } else { 1 };
            for (a, b) in got.chunks(unit).zip(want.chunks(unit)) {
                let v = |c: &[u8]| {
                    if unit == 2 {
                        i32::from(i16::from_le_bytes([c[0], c[1]]))
                    } else {
                        i32::from(c[0] as i8)
                    }
                };
                let d = (v(a) - v(b)).rem_euclid(1 << (8 * unit));
                assert!(
                    d <= 1 || d == (1 << (8 * unit)) - 1,
                    "{what}: {a:?} vs {b:?}"
                );
            }
        }
    }

    #[test]
    fn damaged_streams_are_errors() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("testdata/meshopt_cases.json")).unwrap();
        for c in &cases {
            let src = base64::engine::general_purpose::STANDARD
                .decode(c["src"].as_str().unwrap())
                .unwrap();
            let mode = Mode::parse(c["mode"].as_str().unwrap()).unwrap();
            let filter = Filter::parse(c["filter"].as_str().unwrap()).unwrap();
            let count = c["count"].as_u64().unwrap() as usize;
            let stride = c["stride"].as_u64().unwrap() as usize;
            for cut in [1, src.len() / 2, src.len() - 1] {
                // Never a panic; a short vertex stream is always refused.
                let r = decode(mode, filter, count, stride, &src[..cut]);
                if mode == Mode::Attributes {
                    assert!(r.is_err());
                }
            }
        }
        assert!(decode(Mode::Attributes, Filter::None, 4, 6, &[0xA0; 64]).is_err());
        assert!(decode(Mode::Triangles, Filter::None, 4, 4, &[0xE1; 64]).is_err());
    }
}
