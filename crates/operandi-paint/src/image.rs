//! A paintable image: width × height pixels of one [`Format`] at one
//! [`Depth`] (PNT-01..05).
//!
//! Pixels are stored at the image's own depth (8-bit, 16-bit or 32-bit
//! float), so saving writes back what was loaded. Every operation reads
//! and writes through normalised `[f32; 4]` RGBA values: grey reads as
//! three equal channels, an image without alpha reads alpha 1, and writes
//! to whole-number depths clamp to 0..1.
//!
//! The samples live in 64 × 64 copy-on-write tiles (`tile.rs`), so copies
//! share what they don't change: a stroke's working copy costs nothing at
//! the press, an undo step keeps only the tiles its stroke touched, and the
//! views find a change's tiles by comparing two pictures
//! ([`PaintImage::changed_tiles`]).
pub use crate::tile::{At, TILE, Tiles};

/// Smallest and largest side New Image and Set Resolution accept (PNT-02).
pub const MIN_SIZE: u32 = 64;
pub use operandi_files::MAX_TEXTURE_SIDE as MAX_SIZE;
/// New Image's starting resolution (PNT-02).
pub const DEFAULT_SIZE: u32 = 2048;
/// The one-time note for images painting handles less well (PNT-05).
pub const SQUARE_POW2_NOTE: &str = "Painting works best on square and power of 2 images.";

/// Which channels an image has (PNT-03).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Format {
    Gray,
    Rgb,
    #[default]
    Rgba,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::Gray, Format::Rgb, Format::Rgba];
    pub fn label(self) -> &'static str {
        match self {
            Format::Gray => "Gray",
            Format::Rgb => "RGB",
            Format::Rgba => "RGBA",
        }
    }
    /// The format a typed word names (`gray`, `rgb`, `rgba`, any case).
    pub fn named(word: &str) -> Option<Format> {
        Format::ALL
            .into_iter()
            .find(|f| f.label().eq_ignore_ascii_case(word.trim()))
            .or_else(|| {
                word.trim()
                    .eq_ignore_ascii_case("grey")
                    .then_some(Format::Gray)
            })
    }
    pub fn channels(self) -> usize {
        match self {
            Format::Gray => 1,
            Format::Rgb => 3,
            Format::Rgba => 4,
        }
    }
    pub fn has_alpha(self) -> bool {
        self == Format::Rgba
    }
}

/// How each channel is stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Depth {
    #[default]
    U8,
    U16,
    /// Floating Point (PNT-04): 32-bit floats, saved as OpenEXR by default.
    F32,
}

impl Depth {
    pub fn bits(self) -> u32 {
        match self {
            Depth::U8 => 8,
            Depth::U16 => 16,
            Depth::F32 => 32,
        }
    }
    pub fn is_float(self) -> bool {
        self == Depth::F32
    }
}

/// The stored samples in 64 × 64 copy-on-write tiles ([`Tiles`]): a copy
/// of an image shares every tile until one is written, so a stroke's
/// working copy and each undo step cost only the tiles they change.
#[derive(Clone, Debug, PartialEq)]
pub enum Pixels {
    U8(Tiles<u8>),
    U16(Tiles<u16>),
    F32(Tiles<f32>),
}

/// Samples row by row from the top, channels interleaved: what image
/// files read and write.
#[derive(Clone, Debug, PartialEq)]
pub enum Samples {
    U8(Vec<u8>),
    U16(Vec<u16>),
    F32(Vec<f32>),
}

impl Samples {
    pub fn depth(&self) -> Depth {
        match self {
            Samples::U8(_) => Depth::U8,
            Samples::U16(_) => Depth::U16,
            Samples::F32(_) => Depth::F32,
        }
    }
    fn len(&self) -> usize {
        match self {
            Samples::U8(v) => v.len(),
            Samples::U16(v) => v.len(),
            Samples::F32(v) => v.len(),
        }
    }
}

/// One tile's samples, borrowed for writing.
enum TileSamples<'a> {
    U8(&'a mut [u8]),
    U16(&'a mut [u16]),
    F32(&'a mut [f32]),
}

impl TileSamples<'_> {
    /// Writes the first `n` of `values` from sample `offset` on.
    #[inline]
    fn write(&mut self, offset: usize, values: &[f32], n: usize) {
        match self {
            TileSamples::U8(d) => {
                for (o, v) in d[offset..offset + n].iter_mut().zip(values) {
                    *o = to_u8(*v);
                }
            }
            TileSamples::U16(d) => {
                for (o, v) in d[offset..offset + n].iter_mut().zip(values) {
                    *o = to_u16(*v);
                }
            }
            TileSamples::F32(d) => d[offset..offset + n].copy_from_slice(&values[..n]),
        }
    }
}

/// Writes pixel colour `rgba` as [`PaintImage::set`] stores it: a grey
/// image takes the colour's luma, an image without alpha ignores it.
#[inline]
fn store(format: Format, rgba: [f32; 4], mut write: impl FnMut(&[f32], usize)) {
    match format {
        Format::Gray => write(&[luma([rgba[0], rgba[1], rgba[2]])], 1),
        Format::Rgb => write(&rgba, 3),
        Format::Rgba => write(&rgba, 4),
    }
}

/// One tile of an image, to write on a thread of its own
/// ([`PaintImage::tiles_mut`]).
pub struct TileWriter<'a> {
    format: Format,
    samples: TileSamples<'a>,
}

impl TileWriter<'_> {
    /// Sets the tile's pixel `local` (row by row within the tile, [`TILE`]
    /// a row) exactly as [`PaintImage::set`] sets it.
    #[inline]
    pub fn set(&mut self, local: usize, rgba: [f32; 4]) {
        let at = local * self.format.channels();
        let samples = &mut self.samples;
        store(self.format, rgba, |v, n| samples.write(at, v, n));
    }
}

#[inline]
fn from_u8(v: u8) -> f32 {
    f32::from(v) / 255.
}
#[inline]
fn from_u16(v: u16) -> f32 {
    f32::from(v) / 65535.
}
#[inline]
fn to_u8(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}
#[inline]
fn to_u16(value: f32) -> u16 {
    (value.clamp(0., 1.) * 65535.).round() as u16
}

impl Pixels {
    fn new(layout: Layout) -> Pixels {
        let (w, h, c) = (layout.width, layout.height, layout.format.channels());
        match layout.depth {
            Depth::U8 => Pixels::U8(Tiles::new(w, h, c)),
            Depth::U16 => Pixels::U16(Tiles::new(w, h, c)),
            Depth::F32 => Pixels::F32(Tiles::new(w, h, c)),
        }
    }
    #[inline]
    fn at(&self, x: u32, y: u32) -> At {
        match self {
            Pixels::U8(t) => t.at(x, y),
            Pixels::U16(t) => t.at(x, y),
            Pixels::F32(t) => t.at(x, y),
        }
    }
    /// The first `n` samples of the pixel at `at`, normalised.
    #[inline]
    fn read(&self, at: At, n: usize) -> [f32; 4] {
        let mut out = [0f32; 4];
        match self {
            Pixels::U8(t) => {
                if let Some(p) = t.pixel(at) {
                    for (o, v) in out.iter_mut().zip(&p[..n]) {
                        *o = from_u8(*v);
                    }
                }
            }
            Pixels::U16(t) => {
                if let Some(p) = t.pixel(at) {
                    for (o, v) in out.iter_mut().zip(&p[..n]) {
                        *o = from_u16(*v);
                    }
                }
            }
            Pixels::F32(t) => {
                if let Some(p) = t.pixel(at) {
                    out[..n].copy_from_slice(&p[..n]);
                }
            }
        }
        out
    }
    /// Writes the first `n` of `values` into the pixel at `at`.
    #[inline]
    fn write(&mut self, at: At, values: &[f32], n: usize) {
        let mut tile = match self {
            Pixels::U8(t) => TileSamples::U8(t.tile_mut(at.slot)),
            Pixels::U16(t) => TileSamples::U16(t.tile_mut(at.slot)),
            Pixels::F32(t) => TileSamples::F32(t.tile_mut(at.slot)),
        };
        tile.write(at.offset, values, n);
    }
    fn grid(&self) -> (u32, u32) {
        match self {
            Pixels::U8(t) => t.grid(),
            Pixels::U16(t) => t.grid(),
            Pixels::F32(t) => t.grid(),
        }
    }
    fn same_tile(&self, other: &Pixels, slot: usize) -> bool {
        match (self, other) {
            (Pixels::U8(a), Pixels::U8(b)) => a.same_tile(b, slot),
            (Pixels::U16(a), Pixels::U16(b)) => a.same_tile(b, slot),
            (Pixels::F32(a), Pixels::F32(b)) => a.same_tile(b, slot),
            _ => false,
        }
    }
    fn same_table(&self, other: &Pixels) -> bool {
        match (self, other) {
            (Pixels::U8(a), Pixels::U8(b)) => a.same_table(b),
            (Pixels::U16(a), Pixels::U16(b)) => a.same_table(b),
            (Pixels::F32(a), Pixels::F32(b)) => a.same_table(b),
            _ => false,
        }
    }
    fn allocated(&self) -> usize {
        match self {
            Pixels::U8(t) => t.allocated(),
            Pixels::U16(t) => t.allocated(),
            Pixels::F32(t) => t.allocated(),
        }
    }
}

/// An image's size and storage, without its pixels: what New Image asks
/// for and what the Images list shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Layout {
    pub width: u32,
    pub height: u32,
    pub format: Format,
    pub depth: Depth,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaintImage {
    pub width: u32,
    pub height: u32,
    pub format: Format,
    pub depth: Depth,
    pub pixels: Pixels,
}

/// Why an image can't be made or changed.
pub type Result<T> = std::result::Result<T, String>;

/// Checks a side against New Image's range (PNT-02).
pub fn check_side(side: u32) -> Result<()> {
    if (MIN_SIZE..=MAX_SIZE).contains(&side) {
        Ok(())
    } else {
        Err(format!(
            "Resolution must be {MIN_SIZE} to {MAX_SIZE} pixels (got {side})"
        ))
    }
}

/// Rec. 709 luma, for writing a colour into a grey image.
pub fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

impl PaintImage {
    /// All samples 0: colour 0, alpha 0 (PNT-06, Set Color off).
    pub fn new(layout: Layout) -> Result<PaintImage> {
        (layout.width as usize)
            .checked_mul(layout.height as usize)
            .and_then(|p| p.checked_mul(layout.format.channels()))
            .ok_or("The image is too large")?;
        let pixels = Pixels::new(layout);
        Ok(PaintImage {
            width: layout.width,
            height: layout.height,
            format: layout.format,
            depth: layout.depth,
            pixels,
        })
    }

    /// New Image (PNT-01..07): blank, or every pixel `color` with full
    /// alpha when Set Color is on.
    pub fn filled(layout: Layout, color: Option<[f32; 3]>) -> Result<PaintImage> {
        let mut image = PaintImage::new(layout)?;
        if let Some(c) = color {
            image.fill([c[0], c[1], c[2], 1.]);
        }
        Ok(image)
    }

    pub fn layout(&self) -> Layout {
        Layout {
            width: self.width,
            height: self.height,
            format: self.format,
            depth: self.depth,
        }
    }

    pub fn pixel_count(&self) -> usize {
        self.width as usize * self.height as usize
    }

    /// 0 × 0 images can't be painted (PNT-15).
    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Square with power-of-two sides (PNT-05).
    pub fn is_square_pow2(&self) -> bool {
        is_square_pow2(self.width, self.height)
    }

    /// Samples row by row from the top (an image file's pixels) as an
    /// image; `None` when their number doesn't match the size.
    pub fn from_samples(
        width: u32,
        height: u32,
        format: Format,
        samples: Samples,
    ) -> Option<PaintImage> {
        let c = format.channels();
        if samples.len() != width as usize * height as usize * c {
            return None;
        }
        let depth = samples.depth();
        let pixels = match &samples {
            Samples::U8(v) => Pixels::U8(Tiles::from_flat(width, height, c, v)),
            Samples::U16(v) => Pixels::U16(Tiles::from_flat(width, height, c, v)),
            Samples::F32(v) => Pixels::F32(Tiles::from_flat(width, height, c, v)),
        };
        Some(PaintImage {
            width,
            height,
            format,
            depth,
            pixels,
        })
    }

    /// The samples row by row from the top.
    pub fn samples(&self) -> Samples {
        match &self.pixels {
            Pixels::U8(t) => Samples::U8(t.to_flat()),
            Pixels::U16(t) => Samples::U16(t.to_flat()),
            Pixels::F32(t) => Samples::F32(t.to_flat()),
        }
    }

    #[inline]
    fn place(&self, i: usize) -> At {
        let w = self.width as usize;
        self.pixels.at((i % w) as u32, (i / w) as u32)
    }

    /// Pixel `i` (row-major from the top) as normalised RGBA.
    #[inline]
    pub fn get(&self, i: usize) -> [f32; 4] {
        let at = self.place(i);
        match self.format {
            Format::Gray => {
                let v = self.pixels.read(at, 1)[0];
                [v, v, v, 1.]
            }
            Format::Rgb => {
                let [r, g, b, _] = self.pixels.read(at, 3);
                [r, g, b, 1.]
            }
            Format::Rgba => self.pixels.read(at, 4),
        }
    }

    /// Sets pixel `i`; a grey image takes the colour's luma, an image
    /// without alpha ignores it.
    #[inline]
    pub fn set(&mut self, i: usize, rgba: [f32; 4]) {
        let at = self.place(i);
        let pixels = &mut self.pixels;
        store(self.format, rgba, |v, n| pixels.write(at, v, n));
    }

    /// Writers for the tiles in `slots` (ascending, each once; slot =
    /// tile row × tiles across + tile column), copied first where shared,
    /// for writing them on several threads at once.
    pub fn tiles_mut(&mut self, slots: &[usize]) -> Vec<TileWriter<'_>> {
        let format = self.format;
        let wrap = |samples| TileWriter { format, samples };
        match &mut self.pixels {
            Pixels::U8(t) => t
                .tiles_mut(slots)
                .into_iter()
                .map(TileSamples::U8)
                .map(wrap)
                .collect(),
            Pixels::U16(t) => t
                .tiles_mut(slots)
                .into_iter()
                .map(TileSamples::U16)
                .map(wrap)
                .collect(),
            Pixels::F32(t) => t
                .tiles_mut(slots)
                .into_iter()
                .map(TileSamples::F32)
                .map(wrap)
                .collect(),
        }
    }

    /// Copies pixel `from` onto pixel `to` exactly (no conversion).
    pub fn copy_pixel(&mut self, from: usize, to: usize) {
        fn copy<T: Copy + Default + PartialEq>(t: &mut Tiles<T>, a: At, b: At, c: usize) {
            let mut px = [T::default(); 4];
            for (k, v) in px.iter_mut().enumerate().take(c) {
                *v = t.get(a, k);
            }
            t.tile_mut(b.slot)[b.offset..b.offset + c].copy_from_slice(&px[..c]);
        }
        let c = self.format.channels();
        let (a, b) = (self.place(from), self.place(to));
        match &mut self.pixels {
            Pixels::U8(t) => copy(t, a, b, c),
            Pixels::U16(t) => copy(t, a, b, c),
            Pixels::F32(t) => copy(t, a, b, c),
        }
    }

    /// Every pixel `rgba` (as `set` stores it). The tiles all share one
    /// tile until painted.
    pub fn fill(&mut self, rgba: [f32; 4]) {
        if self.is_empty() {
            return;
        }
        self.set(0, rgba);
        let at = self.place(0);
        let c = self.format.channels();
        match &mut self.pixels {
            Pixels::U8(t) => {
                let px: Vec<u8> = (0..c).map(|k| t.get(at, k)).collect();
                t.fill_pixel(&px);
            }
            Pixels::U16(t) => {
                let px: Vec<u16> = (0..c).map(|k| t.get(at, k)).collect();
                t.fill_pixel(&px);
            }
            Pixels::F32(t) => {
                let px: Vec<f32> = (0..c).map(|k| t.get(at, k)).collect();
                t.fill_pixel(&px);
            }
        }
    }

    /// Clear Image (PNT-24): every sample 0, as a new blank image.
    pub fn clear(&mut self) {
        match &mut self.pixels {
            Pixels::U8(t) => t.clear(),
            Pixels::U16(t) => t.clear(),
            Pixels::F32(t) => t.clear(),
        }
    }

    /// Invert Image (PNT-23): colour becomes 1 − colour, alpha is kept.
    /// Float values clamp to 0..1 first.
    pub fn invert(&mut self) {
        let c = self.format.channels();
        let colour = if self.format.has_alpha() { 3 } else { c };
        for i in 0..self.pixel_count() {
            let at = self.place(i);
            let v = self.pixels.read(at, c);
            let out: [f32; 4] = std::array::from_fn(|k| {
                if k < colour {
                    1. - v[k].clamp(0., 1.)
                } else {
                    v[k]
                }
            });
            self.pixels.write(at, &out, c);
        }
    }

    /// The tiles across and down ([`TILE`] pixels a side).
    pub fn tile_grid(&self) -> (u32, u32) {
        self.pixels.grid()
    }

    /// Tile (tx, ty)'s pixels inside the image: (x0, y0, x1, y1), inclusive.
    pub fn tile_rect(&self, tx: u32, ty: u32) -> (u32, u32, u32, u32) {
        let (x0, y0) = (tx * TILE, ty * TILE);
        (
            x0,
            y0,
            (x0 + TILE).min(self.width) - 1,
            (y0 + TILE).min(self.height) - 1,
        )
    }

    /// The tiles (tx, ty) whose samples may differ from `older`'s: those
    /// that aren't the very same tile. `None` when the two differ in size
    /// or storage (everything changed).
    pub fn changed_tiles(&self, older: &PaintImage) -> Option<Vec<(u32, u32)>> {
        if self.layout() != older.layout() {
            return None;
        }
        if self.pixels.same_table(&older.pixels) {
            return Some(Vec::new());
        }
        let (across, down) = self.tile_grid();
        let mut out = Vec::new();
        for ty in 0..down {
            for tx in 0..across {
                if !self
                    .pixels
                    .same_tile(&older.pixels, (ty * across + tx) as usize)
                {
                    out.push((tx, ty));
                }
            }
        }
        Some(out)
    }

    /// Tiles that hold memory of their own (blank tiles don't; tiles a
    /// copy shares count in each).
    pub fn allocated_tiles(&self) -> usize {
        self.pixels.allocated()
    }

    /// 8-bit RGBA only: appends pixels x0..=x1 of row y as stored
    /// (`false` for other storage).
    pub fn extend_rgba8_row(&self, y: u32, x0: u32, x1: u32, out: &mut Vec<u8>) -> bool {
        let (Format::Rgba, Pixels::U8(t)) = (self.format, &self.pixels) else {
            return false;
        };
        let mut x = x0;
        while x <= x1 {
            let end = ((x / TILE + 1) * TILE - 1).min(x1);
            let at = t.at(x, y);
            let n = (end - x + 1) as usize * 4;
            match t.tile(at.slot) {
                Some(d) => out.extend_from_slice(&d[at.offset..at.offset + n]),
                None => out.resize(out.len() + n, 0),
            }
            x = end + 1;
        }
        true
    }

    /// Bilinear sample at pixel coordinates (centres at +0.5), edges clamped.
    pub fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let (w, h) = (self.width as i64, self.height as i64);
        let fx = (x - 0.5).max(0.);
        let fy = (y - 0.5).max(0.);
        let x0 = (fx.floor() as i64).min(w - 1);
        let y0 = (fy.floor() as i64).min(h - 1);
        let x1 = (x0 + 1).min(w - 1);
        let y1 = (y0 + 1).min(h - 1);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: i64, y: i64| self.get((y * w + x) as usize);
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bottom = c[k] + (d[k] - c[k]) * tx;
            top + (bottom - top) * ty
        })
    }

    /// Set Resolution (PNT-25): the same picture at a new size, filtered
    /// bilinearly, keeping format and depth.
    pub fn resized(&self, width: u32, height: u32) -> Result<PaintImage> {
        check_side(width)?;
        check_side(height)?;
        if self.is_empty() {
            return Err("This image is empty (0 × 0).".into());
        }
        let mut out = PaintImage::new(Layout {
            width,
            height,
            ..self.layout()
        })?;
        let (sx, sy) = (
            self.width as f32 / width as f32,
            self.height as f32 / height as f32,
        );
        for y in 0..height {
            for x in 0..width {
                let v = self.sample((x as f32 + 0.5) * sx, (y as f32 + 0.5) * sy);
                out.set((y * width + x) as usize, v);
            }
        }
        Ok(out)
    }
}

pub fn is_square_pow2(width: u32, height: u32) -> bool {
    width == height && width.is_power_of_two()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_image_side_boundary() {
        assert_eq!(MAX_SIZE, 16_384);
        assert!(check_side(MAX_SIZE - 1).is_ok());
        assert!(check_side(MAX_SIZE).is_ok());
        assert_eq!(
            check_side(MAX_SIZE + 1).unwrap_err(),
            "Resolution must be 64 to 16384 pixels (got 16385)"
        );
    }

    fn layout(format: Format, depth: Depth) -> Layout {
        Layout {
            width: 64,
            height: 64,
            format,
            depth,
        }
    }

    #[test]
    fn new_image_is_zero_colour_zero_alpha() {
        let image = PaintImage::filled(layout(Format::Rgba, Depth::U8), None).unwrap();
        assert!((0..image.pixel_count()).all(|i| image.get(i) == [0.; 4]));
    }

    #[test]
    fn set_color_fills_with_full_alpha() {
        let image =
            PaintImage::filled(layout(Format::Rgba, Depth::F32), Some([0.25, 0.5, 2.])).unwrap();
        assert_eq!(image.get(17), [0.25, 0.5, 2., 1.]);
        let grey = PaintImage::filled(layout(Format::Gray, Depth::U8), Some([1., 1., 1.])).unwrap();
        assert_eq!(grey.get(0), [1., 1., 1., 1.]);
    }

    #[test]
    fn invert_keeps_alpha_and_clamps_floats() {
        let mut image = PaintImage::new(layout(Format::Rgba, Depth::F32)).unwrap();
        image.set(0, [2., -1., 0.25, 0.5]);
        image.invert();
        assert_eq!(image.get(0), [0., 1., 0.75, 0.5]);
        let mut eight = PaintImage::new(layout(Format::Rgb, Depth::U8)).unwrap();
        eight.invert();
        assert_eq!(eight.get(3), [1., 1., 1., 1.]);
    }

    #[test]
    fn resize_is_bilinear_and_checks_range() {
        let mut image = PaintImage::new(Layout {
            width: 64,
            height: 64,
            format: Format::Gray,
            depth: Depth::F32,
        })
        .unwrap();
        for y in 0..64 {
            for x in 0..64 {
                image.set(y * 64 + x, [x as f32 / 63.; 4]);
            }
        }
        let big = image.resized(128, 128).unwrap();
        assert_eq!(big.layout().format, Format::Gray);
        // A ramp stays a ramp, edges clamped.
        assert!((big.get(0)[0] - 0.).abs() < 1e-6);
        assert!((big.get(127)[0] - 1.).abs() < 1e-6);
        assert!((big.get(64)[0] - 0.5).abs() < 0.02);
        assert!(image.resized(32, 32).is_err());
        assert!(image.resized(MAX_SIZE + 1, 64).is_err());
    }

    #[test]
    fn square_pow2() {
        assert!(is_square_pow2(2048, 2048));
        assert!(!is_square_pow2(2048, 1024));
        assert!(!is_square_pow2(1000, 1000));
    }
}
