//! Copy-on-write 64 × 64 tiles: how a [`PaintImage`](crate::PaintImage)
//! stores its samples, so a copy of an image (a stroke's working copy, an
//! undo step) shares every tile it doesn't change.
//!
//! Adapted from TextureCraft `crates/texel/src/tile.rs` at 9c1b9cbc (MIT OR
//! Apache-2.0, Copyright (c) 2026 ArtCraft Team and the TextureCraft
//! contributors; see docs/licenses/texturecraft-LICENSE-MIT.txt): the
//! shared tile table and shared tiles, unallocated tiles reading as zero.
//! Here the tiles hold any sample type and the image's own channels.
use std::sync::Arc;

/// Tile side in pixels.
pub const TILE: u32 = 64;
/// Pixels per tile.
pub const TILE_AREA: usize = (TILE * TILE) as usize;

/// A tile's samples: `TILE_AREA × channels`, row by row, channels
/// interleaved. Tiles over the image's right and bottom edges are full
/// size; their pixels past the edge are never read.
pub type TileData<T> = Arc<[T]>;

/// An image's samples in tiles. Cloning shares the tile table and every
/// tile (one reference count); the first write after a clone copies the
/// table (a pointer per tile) and then each tile it writes.
#[derive(Clone, Debug)]
pub struct Tiles<T> {
    width: u32,
    height: u32,
    channels: usize,
    across: u32,
    down: u32,
    /// `None`: every sample of the tile is zero (a new blank image costs
    /// no memory).
    table: Arc<Vec<Option<TileData<T>>>>,
}

/// Where a pixel is: its tile's slot and the offset of its first sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub slot: usize,
    pub offset: usize,
}

impl<T: Copy + Default + PartialEq> Tiles<T> {
    /// All samples zero.
    pub fn new(width: u32, height: u32, channels: usize) -> Tiles<T> {
        let (across, down) = (width.div_ceil(TILE), height.div_ceil(TILE));
        Tiles {
            width,
            height,
            channels,
            across,
            down,
            table: Arc::new(vec![None; across as usize * down as usize]),
        }
    }

    /// From samples row by row from the top (`width × height × channels`).
    pub fn from_flat(width: u32, height: u32, channels: usize, flat: &[T]) -> Tiles<T> {
        let mut t = Tiles::new(width, height, channels);
        let table = Arc::make_mut(&mut t.table);
        let row = width as usize * channels;
        for ty in 0..t.down {
            for tx in 0..t.across {
                let mut data = vec![T::default(); TILE_AREA * channels];
                let (x0, y0) = (tx * TILE, ty * TILE);
                let w = (TILE.min(width - x0) as usize) * channels;
                for ly in 0..TILE.min(height - y0) {
                    let from = (y0 + ly) as usize * row + x0 as usize * channels;
                    let to = ly as usize * TILE as usize * channels;
                    data[to..to + w].copy_from_slice(&flat[from..from + w]);
                }
                table[(ty * t.across + tx) as usize] = Some(data.into());
            }
        }
        t
    }

    /// The samples row by row from the top.
    pub fn to_flat(&self) -> Vec<T> {
        let row = self.width as usize * self.channels;
        let mut flat = vec![T::default(); row * self.height as usize];
        for ty in 0..self.down {
            for tx in 0..self.across {
                let Some(data) = &self.table[(ty * self.across + tx) as usize] else {
                    continue;
                };
                let (x0, y0) = (tx * TILE, ty * TILE);
                let w = (TILE.min(self.width - x0) as usize) * self.channels;
                for ly in 0..TILE.min(self.height - y0) {
                    let to = (y0 + ly) as usize * row + x0 as usize * self.channels;
                    let from = ly as usize * TILE as usize * self.channels;
                    flat[to..to + w].copy_from_slice(&data[from..from + w]);
                }
            }
        }
        flat
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Tiles across and down.
    pub fn grid(&self) -> (u32, u32) {
        (self.across, self.down)
    }

    /// Pixel (x, y)'s place.
    #[inline]
    pub fn at(&self, x: u32, y: u32) -> At {
        At {
            slot: ((y / TILE) * self.across + x / TILE) as usize,
            offset: (((y % TILE) * TILE + x % TILE) as usize) * self.channels,
        }
    }

    /// Sample `k` of the pixel at `at`.
    #[inline]
    pub fn get(&self, at: At, k: usize) -> T {
        match &self.table[at.slot] {
            Some(d) => d[at.offset + k],
            None => T::default(),
        }
    }

    /// The pixel's samples (`channels` of them), or `None` in a zero tile.
    #[inline]
    pub fn pixel(&self, at: At) -> Option<&[T]> {
        self.table[at.slot]
            .as_ref()
            .map(|d| &d[at.offset..at.offset + self.channels])
    }

    /// A tile's samples to write, copied first when shared and made when
    /// it was a zero tile.
    #[inline]
    pub fn tile_mut(&mut self, slot: usize) -> &mut [T] {
        let len = TILE_AREA * self.channels;
        let table = Arc::make_mut(&mut self.table);
        let tile = table[slot].get_or_insert_with(|| vec![T::default(); len].into());
        Arc::make_mut(tile)
    }

    /// The tiles in `slots` (ascending, each once) to write, each copied
    /// first when shared and made when it was a zero tile. They are
    /// separate borrows, so several threads can write them at once.
    pub fn tiles_mut(&mut self, slots: &[usize]) -> Vec<&mut [T]> {
        debug_assert!(slots.windows(2).all(|w| w[0] < w[1]));
        let len = TILE_AREA * self.channels;
        let table = Arc::make_mut(&mut self.table);
        let mut want = slots.iter().copied().peekable();
        let mut out = Vec::with_capacity(slots.len());
        for (slot, tile) in table.iter_mut().enumerate() {
            if want.peek() != Some(&slot) {
                continue;
            }
            want.next();
            let tile = tile.get_or_insert_with(|| vec![T::default(); len].into());
            out.push(Arc::make_mut(tile));
        }
        out
    }

    #[inline]
    pub fn set(&mut self, at: At, k: usize, value: T) {
        self.tile_mut(at.slot)[at.offset + k] = value;
    }

    /// The tile in `slot`, `None` for a zero tile.
    pub fn tile(&self, slot: usize) -> Option<&[T]> {
        self.table[slot].as_deref()
    }

    /// Every pixel `px` (`channels` samples): one tile, shared by all.
    pub fn fill_pixel(&mut self, px: &[T]) {
        let mut data = vec![T::default(); TILE_AREA * self.channels];
        for p in data.chunks_exact_mut(self.channels) {
            p.copy_from_slice(px);
        }
        let tile: TileData<T> = data.into();
        let n = self.table.len();
        self.table = Arc::new(vec![Some(tile); n]);
    }

    /// Every sample zero again: the tiles go.
    pub fn clear(&mut self) {
        let n = self.table.len();
        self.table = Arc::new(vec![None; n]);
    }

    /// The very same tile table (a clone nothing has written since).
    pub fn same_table(&self, other: &Tiles<T>) -> bool {
        Arc::ptr_eq(&self.table, &other.table)
    }

    /// Whether `slot` holds the very same tile in both (both zero counts).
    /// Only meaningful for images of one size.
    pub fn same_tile(&self, other: &Tiles<T>, slot: usize) -> bool {
        match (&self.table[slot], &other.table[slot]) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Tiles holding memory of their own (not zero tiles).
    pub fn allocated(&self) -> usize {
        self.table.iter().filter(|t| t.is_some()).count()
    }
}

impl<T: Copy + Default + PartialEq> PartialEq for Tiles<T> {
    /// The same samples (a zero tile equals a tile of zeros).
    fn eq(&self, other: &Self) -> bool {
        if (self.width, self.height, self.channels) != (other.width, other.height, other.channels) {
            return false;
        }
        if self.same_table(other) {
            return true;
        }
        let zero = T::default();
        self.table
            .iter()
            .zip(other.table.iter())
            .all(|pair| match pair {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
                (Some(a), None) | (None, Some(a)) => a.iter().all(|v| *v == zero),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_round_trip_with_partial_edge_tiles() {
        let (w, h, c) = (130u32, 70u32, 3usize);
        let flat: Vec<u16> = (0..w as usize * h as usize * c).map(|i| i as u16).collect();
        let t = Tiles::from_flat(w, h, c, &flat);
        assert_eq!(t.grid(), (3, 2));
        assert_eq!(t.to_flat(), flat);
        let at = t.at(129, 69);
        assert_eq!(t.get(at, 2), flat[(69 * 130 + 129) * 3 + 2]);
    }

    #[test]
    fn clones_share_tiles_until_written() {
        let mut a: Tiles<u8> = Tiles::new(200, 200, 4);
        a.set(a.at(1, 1), 0, 9);
        let mut b = a.clone();
        assert!(a.same_table(&b));
        b.set(b.at(150, 150), 3, 7);
        assert!(!a.same_table(&b));
        let first = a.at(1, 1).slot;
        assert!(a.same_tile(&b, first), "an untouched tile stays shared");
        assert!(!a.same_tile(&b, b.at(150, 150).slot));
        assert_eq!(a.get(a.at(150, 150), 3), 0);
        assert_eq!(b.get(b.at(150, 150), 3), 7);
        assert_eq!(b.get(b.at(1, 1), 0), 9);
    }

    #[test]
    fn zero_tiles_equal_tiles_of_zeros() {
        let a: Tiles<f32> = Tiles::new(64, 64, 1);
        let mut b = a.clone();
        b.set(b.at(3, 3), 0, 0.);
        assert_eq!(a, b);
        b.set(b.at(3, 3), 0, 1.);
        assert_ne!(a, b);
        assert_eq!(a.allocated(), 0);
        assert_eq!(b.allocated(), 1);
    }
}
