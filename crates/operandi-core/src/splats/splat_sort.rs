//! Back-to-front order for drawing splats with alpha blending, with
//! frustum and tiny-splat culling. A counting sort over quantised view
//! depth: O(n), and the few splats that share a bucket blend the same
//! either way. Runs off the drawing thread (the app sorts on a worker and
//! swaps the order in a frame later).
//!
//! Adapted from GSplatKit `source/gs_render.hpp` (`cullAndDepth`,
//! `bucketSort`) at commit eb5d12515a50067992cf1cb1480c8ed66c177210
//! (github.com/Hesekiel2517/GSplatKit).
//!
//! Copyright (c) 2026 Leonard Billeke. Licensed under the MIT licence; the
//! full text is in `LICENSES/MIT-GSplatKit.txt`.

use glam::{Mat4, Vec3, Vec4};

/// Depth buckets. Enough that neighbours in one bucket overlap too little
/// to show a wrong order.
const BUCKETS: usize = 2048;

/// Culling for a sort.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SortCull {
    /// Drop splats entirely outside the view.
    pub frustum: bool,
    /// Drop splats smaller than this on screen, in pixels; 0 is off. Cuts
    /// at three quarters of it so the shader can fade the band above.
    pub min_pixels: f32,
    /// Viewport height in pixels (for `min_pixels`).
    pub viewport_height: f32,
}

impl Default for SortCull {
    fn default() -> Self {
        Self {
            frustum: true,
            min_pixels: 0.0,
            viewport_height: 1.0,
        }
    }
}

/// Orders `visible` (indices into `positions`/`radii`) back to front for
/// the view `model_view` (item space to view space, camera looking down
/// -Z) and `projection`, dropping culled splats.
pub fn back_to_front(
    positions: &[Vec3],
    radii: &[f32],
    visible: &[u32],
    model_view: Mat4,
    projection: Mat4,
    cull: SortCull,
) -> Vec<u32> {
    let mut keep = Vec::with_capacity(visible.len());
    let mut depth = Vec::with_capacity(visible.len());
    let pixel_scale = projection.y_axis.y * cull.viewport_height * 0.5;
    let x_scale = projection.x_axis.x;
    for &i in visible {
        let p = positions[i as usize];
        let radius = radii[i as usize];
        let view = model_view * p.extend(1.0);
        if cull.frustum || cull.min_pixels > 0.0 {
            let clip: Vec4 = projection * view;
            let w = clip.w;
            if w > 1e-6 {
                if cull.min_pixels > 0.0 && radius * pixel_scale / w < cull.min_pixels * 0.75 {
                    continue;
                }
                if cull.frustum {
                    let margin = w * 0.25 + radius * x_scale + 1e-6;
                    if clip.x < -w - margin
                        || clip.x > w + margin
                        || clip.y < -w - margin
                        || clip.y > w + margin
                    {
                        continue;
                    }
                }
            } else if cull.frustum {
                continue; // behind the camera
            }
        }
        depth.push(view.z);
        keep.push(i);
    }
    bucket_sort(&depth, &keep)
}

/// Sorts `items` by ascending `depth` (view Z is negative in front of the
/// camera, so ascending is far to near).
fn bucket_sort(depth: &[f32], items: &[u32]) -> Vec<u32> {
    if items.is_empty() {
        return Vec::new();
    }
    let (lo, hi) = depth
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(*d), hi.max(*d)));
    let span = if hi - lo > 1e-9 { hi - lo } else { 1.0 };
    let bucket_of = |d: f32| {
        (((d - lo) / span * (BUCKETS - 1) as f32) as isize).clamp(0, BUCKETS as isize - 1) as usize
    };
    let mut start = vec![0u32; BUCKETS + 1];
    let buckets: Vec<usize> = depth.iter().map(|d| bucket_of(*d)).collect();
    for &b in &buckets {
        start[b + 1] += 1;
    }
    for b in 0..BUCKETS {
        start[b + 1] += start[b];
    }
    let mut sorted = vec![0u32; items.len()];
    for (item, &b) in items.iter().zip(&buckets) {
        sorted[start[b] as usize] = *item;
        start[b] += 1;
    }
    sorted
}

/// True when the view turned enough since `sorted_for` (the view
/// direction the current order was made for) that the order needs
/// redoing. A reversed view always re-sorts at once, or the cloud draws
/// inside out.
pub fn needs_resort(sorted_for: Vec3, now: Vec3) -> bool {
    sorted_for.normalize_or_zero().dot(now.normalize_or_zero()) < 0.999
}
