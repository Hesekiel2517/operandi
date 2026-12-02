//! Big meshes no part of which is in a view aren't drawn in it. The
//! graphics card runs every corner of a drawn mesh through its vertex
//! stage whether or not it lands on screen: with nine items showing a
//! 486k-quad model and one of them in view, that was 21 of a frame's
//! 24 ms (2026-12-02).
use super::*;

/// How far past an edge of the view (as a share of the view's half width
/// or height) a mesh's box may reach and still count as in view: its wire
/// is a few points wide, and the card places it in single precision.
const EDGE_MARGIN: f64 = 0.05;
/// The share of the near distance a box must stay under to count as
/// wholly nearer than the near plane.
const NEAR_MARGIN: f64 = 0.5;

/// Whether the box `lo`..`hi` placed by `matrix` lies wholly outside what
/// `camera` shows (gpu_scene.rs `camera_uniform`, projected as the shader
/// does): every corner beyond the same side of the view, or, in
/// perspective, nearer than the near plane.
pub(super) fn out_of_view(camera: &[f32; 24], lo: DVec3, hi: DVec3, matrix: glam::DMat4) -> bool {
    let v = |i: usize| DVec3::new(camera[i].into(), camera[i + 1].into(), camera[i + 2].into());
    let (eye, right, up, forward) = (v(0), v(4), v(8), v(12));
    let (sx, sy) = (f64::from(camera[16]), f64::from(camera[17]));
    let perspective = camera[18] > 0.5;
    let near = f64::from(camera[19]);
    // Per side (right, left, top, bottom, near): every corner so far is
    // beyond it.
    let mut beyond = [true; 5];
    for i in 0..8 {
        let corner = DVec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        );
        let p = matrix.transform_point3(corner) - eye;
        if !p.is_finite() {
            return false;
        }
        let (x, y, z) = (p.dot(right) * sx, p.dot(up) * sy, p.dot(forward));
        // Clip space: x and y within ±w, w the depth in perspective.
        let w = if perspective { z } else { 1. } * (1. + EDGE_MARGIN);
        let sides = [
            x > w,
            -x > w,
            y > w,
            -y > w,
            perspective && z < near * NEAR_MARGIN,
        ];
        for (all, this) in beyond.iter_mut().zip(sides) {
            *all &= this;
        }
    }
    beyond.contains(&true)
}

#[cfg(test)]
thread_local! {
    /// Items left undrawn for being out of view, on this thread (tests).
    static LEFT_OUT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
/// Counts an item left undrawn for being out of view (tests read it).
pub(super) fn count_left_out() {
    #[cfg(test)]
    LEFT_OUT.with(|n| n.set(n.get() + 1));
}
/// How many times this thread's frames left an item undrawn for being
/// out of view.
#[cfg(test)]
pub(crate) fn left_out() -> u64 {
    LEFT_OUT.with(std::cell::Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box counted as out of view has no point that projects into the
    /// view, in perspective and orthographic views, boxes all round the
    /// camera and behind it; and boxes at the orbit centre are in view.
    #[test]
    fn boxes_out_of_view_have_no_point_on_screen() {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(900., 600.));
        let mut culled = 0;
        for view in [View::Perspective, View::Front, View::Top] {
            let mut camera = Camera {
                view,
                ..Default::default()
            };
            camera.yaw += 0.4;
            camera.pitch -= 0.3;
            let uniform = crate::gpu_scene::camera_uniform(&camera, r, false);
            let turn = glam::DMat4::from_scale_rotation_translation(
                DVec3::new(1.5, 0.5, 2.),
                glam::DQuat::from_rotation_y(0.7),
                DVec3::ZERO,
            );
            for k in 0..400 {
                // Centres on a growing spiral round the orbit centre.
                let (a, b) = (f64::from(k) * 0.61, f64::from(k) * 0.37);
                let reach = 0.05 * f64::from(k);
                let centre = DVec3::new(a.cos() * b.cos(), b.sin(), a.sin() * b.cos()) * reach;
                let matrix = glam::DMat4::from_translation(centre) * turn;
                let (lo, hi) = (DVec3::splat(-0.5), DVec3::splat(0.5));
                let out = out_of_view(&uniform, lo, hi, matrix);
                if k == 0 {
                    assert!(!out, "a box at the orbit centre is in view");
                }
                if !out {
                    continue;
                }
                culled += 1;
                for s in 0..125 {
                    let at =
                        DVec3::new(f64::from(s % 5), f64::from(s / 5 % 5), f64::from(s / 25)) / 4.;
                    let p = matrix.transform_point3(lo + (hi - lo) * at);
                    let on_screen = camera.project(p, r).is_some_and(|(q, _)| r.contains(q));
                    assert!(!on_screen, "{view:?} box {k}: {p} is on screen");
                }
            }
        }
        assert!(
            culled > 300,
            "boxes off to the sides are out of view: {culled}"
        );
    }
}
