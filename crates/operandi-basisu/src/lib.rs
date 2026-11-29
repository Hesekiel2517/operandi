//! KTX2 / Basis Universal pictures (glTF's KHR_texture_basisu) as plain
//! pixels, through the vendored Basis Universal transcoder (Apache-2.0,
//! Binomial LLC; vendor/basis_universal) and Operandi's C shim.

/// A KTX2 picture's first image, transcoded.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Pixels,
    /// The file says its colours are sRGB-encoded.
    pub srgb: bool,
}

/// The picture's pixels, rows top to bottom.
#[derive(Debug, Clone, PartialEq)]
pub enum Pixels {
    /// 8-bit RGBA.
    Rgba8(Vec<u8>),
    /// RGBA half floats (`half` bits) of an HDR picture.
    RgbaHalf(Vec<u16>),
}

unsafe extern "C" {
    fn operandi_basisu_ktx2(
        data: *const u8,
        len: usize,
        width: *mut u32,
        height: *mut u32,
        hdr: *mut i32,
        srgb: *mut i32,
        pixels: *mut *mut u8,
        size: *mut usize,
    ) -> i32;
    fn operandi_basisu_free(pixels: *mut u8);
}

/// Whether `bytes` start like a KTX2 file.
pub fn is_ktx2(bytes: &[u8]) -> bool {
    bytes.starts_with(&[
        0xAB, b'K', b'T', b'X', b' ', b'2', b'0', 0xBB, b'\r', b'\n', 0x1A, b'\n',
    ])
}

/// Transcode a KTX2 file's first image (level 0, layer 0, face 0).
pub fn decode_ktx2(bytes: &[u8]) -> Result<Picture, String> {
    if !is_ktx2(bytes) {
        return Err("not a KTX2 file".into());
    }
    let (mut w, mut h, mut hdr, mut srgb) = (0u32, 0u32, 0i32, 0i32);
    let mut pixels: *mut u8 = std::ptr::null_mut();
    let mut size = 0usize;
    // SAFETY: every pointer is valid for the call; the shim reads `bytes`
    // within `len` and on success hands back a malloc'd buffer of `size`
    // bytes that is copied and freed below.
    let code = unsafe {
        operandi_basisu_ktx2(
            bytes.as_ptr(),
            bytes.len(),
            &mut w,
            &mut h,
            &mut hdr,
            &mut srgb,
            &mut pixels,
            &mut size,
        )
    };
    if code != 0 || pixels.is_null() {
        return Err(match code {
            1 => "the KTX2 file can't be read (not Basis Universal)",
            2 => "the KTX2 file can't be started",
            4 => "not enough memory for the KTX2 picture",
            _ => "the KTX2 picture can't be transcoded",
        }
        .into());
    }
    // SAFETY: the shim returned `size` initialised bytes at `pixels`.
    let raw = unsafe { std::slice::from_raw_parts(pixels, size) }.to_vec();
    // SAFETY: `pixels` came from the shim's allocator and is freed once.
    unsafe { operandi_basisu_free(pixels) };
    let pixels = if hdr != 0 {
        Pixels::RgbaHalf(
            raw.as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes(*b))
                .collect(),
        )
    } else {
        Pixels::Rgba8(raw)
    };
    Ok(Picture {
        width: w,
        height: h,
        pixels,
        srgb: srgb != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Basis Universal's own test pictures (from the library's
    /// test_files, Apache-2.0): an ETC1S one and a UASTC one with
    /// Zstandard supercompression both transcode to their size, in colour.
    #[test]
    fn transcodes_basis_ktx2_files() {
        for bytes in [
            &include_bytes!("../testdata/kodim23.ktx2")[..],
            &include_bytes!("../testdata/base_xuastc_zstd.ktx2")[..],
        ] {
            assert!(is_ktx2(bytes));
            let p = decode_ktx2(bytes).unwrap();
            assert!(p.width > 0 && p.height > 0);
            let Pixels::Rgba8(px) = &p.pixels else {
                panic!("LDR expected")
            };
            assert_eq!(px.len(), (p.width * p.height * 4) as usize);
            assert!(
                px.as_chunks::<4>().0.iter().any(|c| c[0] != c[2]),
                "has colour"
            );
        }
    }

    #[test]
    fn rejects_what_isnt_ktx2() {
        assert!(decode_ktx2(b"not a picture").is_err());
        let mut broken = include_bytes!("../testdata/kodim23.ktx2").to_vec();
        broken.truncate(200);
        assert!(decode_ktx2(&broken).is_err());
    }
}
