//! How Polygon Bevel reads a profile from the shared library
//! (`profile.rs`, PR-10, PR-20). Samples describe shape coordinates, not
//! mesh output; the contour kernel supplies topology and correspondence.
//!
//! Each sample is one ring: `y` is the share of Shift, `x` the share of
//! Inset. Linear and Smooth (the former "Original" shapes) keep their
//! measured sampling and counts 1, 2, 3, 4, 8 (BV-Q02, PR-43). Every other
//! profile uses its own points at Segments 1 and is resampled evenly along
//! its length otherwise (provisional, PR-Q06).
use crate::{BevelOptions, Profile, ProfileShape, Result};
use glam::DVec2;

/// Bevel's name for a profile it can use (all of the shared library).
pub type BevelProfile = Profile;

/// Keep Aspect: Inset as a share of Shift for `profile`.
pub fn bevel_aspect(profile: &Profile) -> f64 {
    match profile {
        Profile::Shape(ProfileShape::Linear) => 1.,
        Profile::Shape(ProfileShape::Smooth) => 1. / (1.01393 + 0.000442005),
        other => {
            let points = other.points();
            let (lo, hi) = y_bounds(&points);
            let width = points.iter().map(|q| q.x).fold(f64::MIN, f64::max)
                - points.iter().map(|q| q.x).fold(f64::MAX, f64::min);
            if hi - lo > 0. && width > 0. {
                width / (hi - lo)
            } else {
                1.
            }
        }
    }
}

/// The out extent a profile is normalised by: its own, widened to 0..1.
fn y_bounds(points: &[DVec2]) -> (f64, f64) {
    (
        points.iter().map(|x| x.y).fold(0., f64::min),
        points.iter().map(|x| x.y).fold(1., f64::max),
    )
}

/// The original shapes' measured sampling (unchanged from before the
/// shared library, PR-43).
fn original_samples(shape: ProfileShape, segments: u32) -> Result<Vec<DVec2>> {
    if ![1, 2, 3, 4, 8].contains(&segments) {
        // Spec: BV-Q02
        return Err(
            "Profile count must be 1, 2, 3, 4 or 8 (1 uses the sampled original shape)".into(),
        );
    }
    let points = crate::profile::SMOOTH_ANCHORS;
    let linear = shape == ProfileShape::Linear;
    let divisions = match (linear, segments) {
        (true, 8) => [3, 2, 2],
        (true, _) => [1, 1, 1],
        (false, 8) => [2, 2, 3],
        (false, _) => [2, 4, 4],
    };
    let mut samples = vec![points[0]];
    for (segment, &count) in divisions.iter().enumerate() {
        for k in 1..=count {
            let t = k as f64 / count as f64;
            samples.push(if linear {
                points[segment].lerp(points[segment + 1], t * t * (3. - 2. * t))
            } else {
                crate::profile::smooth_at(segment, t)
            });
        }
    }
    // Measured original smooth shape normalizes its sampled vertical extent;
    // the explicit eight-point workflow uses the authored control bounds.
    let (lo, hi) = if !linear && segments == 8 {
        (-0.000442005, 1.01393)
    } else {
        y_bounds(&samples)
    };
    for q in &mut samples {
        q.y = (q.y - lo) / (hi - lo);
    }
    if segments > 1 && samples.len() > segments as usize {
        let last = *samples.last().unwrap();
        samples.truncate(segments as usize - 1);
        samples.push(last);
    }
    Ok(samples)
}

/// Bevel's rings for `profile` with `p`'s Segments and Reverse switches.
pub fn bevel_samples(profile: &Profile, p: &BevelOptions) -> Result<Vec<DVec2>> {
    let mut samples = match profile {
        Profile::Shape(shape) if shape.is_original_bevel_shape() => {
            original_samples(*shape, p.segments)?
        }
        other => {
            let points = other.points();
            if points.len() < 2 {
                return Err(format!("Profile {} has too few points", other.label()));
            }
            let mut samples = if p.segments <= 1 {
                points
            } else {
                crate::profile::resample(&points, p.segments as usize)
            };
            let (lo, hi) = y_bounds(&samples);
            for q in &mut samples {
                q.y = (q.y - lo) / (hi - lo);
            }
            samples
        }
    };
    if p.reverse_direction {
        samples.reverse();
        for q in &mut samples {
            q.y = 1. - q.y;
        }
    }
    for q in &mut samples {
        q.x = (1. - q.x) * if p.reverse_inset { -1. } else { 1. };
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The originals' numbers before the merge (PR-43): Linear at count 1
    /// and Smooth at count 8.
    #[test]
    fn original_shapes_keep_their_numbers() {
        let p = BevelOptions {
            segments: 1,
            ..Default::default()
        };
        let linear = bevel_samples(&ProfileShape::Linear.into(), &p).unwrap();
        assert_eq!(linear.len(), 4);
        assert!((linear[1] - DVec2::new(0.8, 0.1)).length() < 1e-12);
        let p8 = BevelOptions {
            segments: 8,
            ..Default::default()
        };
        let smooth = bevel_samples(&ProfileShape::Smooth.into(), &p8).unwrap();
        assert_eq!(smooth.len(), 8);
        assert!((smooth[0] - DVec2::new(1., 0.000442005 / 1.014372005)).length() < 1e-9);
        assert_eq!(smooth.last().unwrap().x, 0.);
        assert!(
            bevel_samples(
                &ProfileShape::Smooth.into(),
                &BevelOptions {
                    segments: 5,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn new_shapes_take_any_count() {
        for count in [1, 5, 7, 12] {
            let p = BevelOptions {
                segments: count,
                ..Default::default()
            };
            let s = bevel_samples(&ProfileShape::Round.into(), &p).unwrap();
            let expected = if count == 1 { 9 } else { count as usize };
            assert_eq!(s.len(), expected);
            // From the face (full inset, no shift) to the cap.
            assert!((s[0] - DVec2::new(1., 0.)).length() < 1e-12);
            assert!((*s.last().unwrap() - DVec2::new(0., 1.)).length() < 1e-12);
        }
    }

    #[test]
    fn aspect_of_the_originals_is_unchanged() {
        assert_eq!(bevel_aspect(&ProfileShape::Linear.into()), 1.);
        assert!((bevel_aspect(&ProfileShape::Smooth.into()) - 1. / 1.014372005).abs() < 1e-12);
        assert!((bevel_aspect(&ProfileShape::Round.into()) - 1.).abs() < 1e-12);
    }
}
