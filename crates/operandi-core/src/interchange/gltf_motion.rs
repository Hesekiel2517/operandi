//! glTF skins and node animation, read into the scene the glTF reader
//! builds (gltf_scene.rs).
//!
//! Skins: each skin's joints become joints, their setup pose the bind pose
//! the file's inverse bind matrices describe (the mesh's placement times
//! the inverse of each matrix), held in the joints' transform channels as
//! setup values while the items keep the nodes' own pose. Each joint gets
//! a weight map named after it on the mesh (from JOINTS_n / WEIGHTS_n) and
//! the mesh a Skin step after its morph steps (glTF morphs, then skins).
//!
//! Animation: each node's translation, rotation and scale tracks are
//! sampled on every frame and at every file key (LINEAR, STEP and
//! CUBICSPLINE as glTF defines them) and keyed on its transform channels.
//! Several animations are laid out one after another, a second apart, each
//! with a range marker named after it; where a node isn't animated in one
//! of them it holds its own pose there. The frame rate is set to the one
//! the keys are spaced on, where they fit a common one.
use super::{Reader, transform};
use crate::anim_curve::{Curve, Slope};
use crate::animation::{self, AnimChannel, ChannelKey, Marker, TRANSFORM_CHANNELS};
use crate::locator::LocatorKind;
use crate::skin::{self, SkinValues};
use crate::time_tick::{FrameRate, Tick};
use crate::{Result, Transform};
use glam::{DMat4, DQuat, DVec3};
use gltf::animation::{Interpolation, util::ReadOutputs};
use std::collections::{BTreeMap, BTreeSet};

/// Seconds between one animation's end and the next one's start.
const CLIP_GAP: f64 = 1.0;
/// Frame rates the keys are matched against.
const STANDARD_FPS: [i64; 7] = [24, 25, 30, 48, 50, 60, 120];

impl Reader<'_> {
    /// Binds every skinned mesh node's mesh to its skin's joints.
    pub(super) fn skins(&mut self) -> Result<()> {
        // (joint item, its setup world), first skin first; then the mesh
        // items and their skins.
        let mut setups: Vec<(u64, DMat4)> = Vec::new();
        let mut bound: Vec<(u64, usize, Vec<u64>)> = Vec::new();
        let buffers = self.buffers;
        for node in self.document.nodes() {
            let (Some(skin), Some(mesh)) = (node.skin(), node.mesh()) else {
                continue;
            };
            let Some(&item) = self.node_items.get(&node.index()) else {
                continue;
            };
            if self.built.get(&mesh.index()) != Some(&item)
                || !self.skin_points.contains_key(&mesh.index())
            {
                self.notes
                    .insert("Skinned glTF meshes used more than once are bound only once".into());
                continue;
            }
            if bound.iter().any(|(i, _, _)| *i == item) {
                continue;
            }
            let mesh_world = self.scene.world_matrix(item)?;
            let reader = skin.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
            let inverse: Vec<DMat4> = reader
                .read_inverse_bind_matrices()
                .map(|m| {
                    m.map(|m| DMat4::from_cols_array_2d(&m.map(|c| c.map(f64::from))))
                        .collect()
                })
                .unwrap_or_default();
            let mut joints = Vec::new();
            for (k, j) in skin.joints().enumerate() {
                let Some(&id) = self.node_items.get(&j.index()) else {
                    continue;
                };
                joints.push(id);
                if let Some(it) = self.scene.item_mut(id)
                    && it.locator == Some(LocatorKind::Group)
                {
                    it.locator = Some(LocatorKind::Joint);
                }
                let ibm = inverse.get(k).copied().unwrap_or(DMat4::IDENTITY);
                if ibm.determinant().abs() > 1e-18 && !setups.iter().any(|(i, _)| *i == id) {
                    setups.push((id, mesh_world * ibm.inverse()));
                }
            }
            if joints.len() != skin.joints().count() {
                self.notes
                    .insert("Some glTF skin joints weren't in the scene and were left out".into());
            }
            bound.push((
                item,
                mesh.index(),
                skin.joints()
                    .map(|j| self.node_items.get(&j.index()).copied().unwrap_or(0))
                    .collect(),
            ));
        }
        // Parents first, so each joint's setup sits on its parent's.
        let depth = |scene: &crate::Scene, id: u64| {
            let mut d = 0;
            let mut at = scene.item(id).and_then(|i| i.parent);
            while let Some(p) = at {
                d += 1;
                if d > 256 {
                    break;
                }
                at = scene.item(p).and_then(|i| i.parent);
            }
            d
        };
        setups.sort_by_key(|(id, _)| depth(&self.scene, *id));
        for (id, world) in setups {
            let parent = self.scene.item(id).and_then(|i| i.parent);
            let above = match parent {
                Some(p) => skin::setup_world(&self.scene, p)?,
                None => DMat4::IDENTITY,
            };
            let local = above.inverse() * world;
            let t = transform(local, &mut self.notes);
            let near = self
                .scene
                .item(id)
                .map_or(t.rotation, |i| nearest_angles(&t, i.transform.rotation));
            let values = [
                t.translation.x,
                t.translation.y,
                t.translation.z,
                near.x,
                near.y,
                near.z,
                t.scale.x,
                t.scale.y,
                t.scale.z,
            ];
            for (name, rest) in TRANSFORM_CHANNELS.iter().zip(values) {
                self.scene.animation.channels.insert(
                    ChannelKey::new(id, name),
                    AnimChannel {
                        curve: Curve::default(),
                        rest,
                    },
                );
            }
        }
        for (item, mesh, joints) in bound {
            self.bind(item, mesh, &joints)?;
        }
        Ok(())
    }

    /// Mesh item `item`'s weight maps (one per joint, named after it) and
    /// its Skin step. `joints`: the skin's joint items in slot order (0:
    /// not in the scene).
    fn bind(&mut self, item: u64, mesh: usize, joints: &[u64]) -> Result<()> {
        let Some(points) = self.skin_points.get(&mesh) else {
            return Ok(());
        };
        let mut maps: Vec<BTreeMap<u32, f64>> = vec![BTreeMap::new(); joints.len()];
        for (p, influences) in points.iter().enumerate() {
            for &(slot, w) in influences {
                if let Some(map) = maps.get_mut(usize::from(slot)) {
                    *map.entry(p as u32).or_insert(0.) += w;
                }
            }
        }
        let names: Vec<String> = joints
            .iter()
            .map(|&j| {
                self.scene
                    .item(j)
                    .map_or_else(|| "Joint".to_owned(), |i| i.name.clone())
            })
            .collect();
        let mut values = SkinValues {
            interpolation: skin::LINEAR,
            ..Default::default()
        };
        {
            let it = self.scene.item_mut(item).ok_or("No mesh")?;
            let mut built = it.mesh.open().clone();
            let mut taken: BTreeSet<String> =
                built.attributes.point_weights.keys().cloned().collect();
            for (k, map) in maps.into_iter().enumerate() {
                if joints[k] == 0 || values.joints.contains(&joints[k]) {
                    continue;
                }
                let mut name = names[k].clone();
                let mut n = 2;
                while taken.contains(&name) {
                    name = format!("{} {n}", names[k]);
                    n += 1;
                }
                taken.insert(name.clone());
                built.attributes.point_weights.insert(name.clone(), map);
                values.add(joints[k], &name);
            }
            it.mesh = built.into();
        }
        crate::skin_bind::insert_skin(&mut self.scene, item, &values)?;
        // glTF morphs, then the skin: the Skin step after the morph steps.
        if let Some(stack) = self
            .scene
            .item_mut(item)
            .and_then(|i| i.mesh_stack.as_mut())
            && !stack.ops.is_empty()
        {
            let step = stack.ops.remove(0);
            let after = stack
                .ops
                .iter()
                .rposition(|o| o.kind.type_id() == super::MORPH_INFLUENCE)
                .map_or(0, |i| i + 1);
            stack.ops.insert(after, step);
        }
        Ok(())
    }

    /// Keys the nodes' animated transforms, every animation one after
    /// another on the timeline.
    pub(super) fn animations(&mut self, turn: DMat4) -> Result<()> {
        let buffers = self.buffers;
        // Per animation: its name, time range and each node's tracks.
        let mut clips: Vec<Clip> = Vec::new();
        for (a, anim) in self.document.animations().enumerate() {
            let mut nodes: BTreeMap<usize, [Option<Track>; 3]> = BTreeMap::new();
            let mut morphs = false;
            for channel in anim.channels() {
                let node = channel.target().node().index();
                let reader = channel.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
                let (Some(inputs), Some(outputs)) = (reader.read_inputs(), reader.read_outputs())
                else {
                    continue;
                };
                let input: Vec<f64> = inputs.map(f64::from).collect();
                let (slot, output): (usize, Vec<[f64; 4]>) = match outputs {
                    ReadOutputs::Translations(v) => (
                        0,
                        v.map(|p| [p[0], p[1], p[2], 0.].map(f64::from)).collect(),
                    ),
                    ReadOutputs::Rotations(v) => {
                        (1, v.into_f32().map(|q| q.map(f64::from)).collect())
                    }
                    ReadOutputs::Scales(v) => (
                        2,
                        v.map(|p| [p[0], p[1], p[2], 0.].map(f64::from)).collect(),
                    ),
                    ReadOutputs::MorphTargetWeights(_) => {
                        morphs = true;
                        continue;
                    }
                };
                let interpolation = channel.sampler().interpolation();
                let per = if interpolation == Interpolation::CubicSpline {
                    3
                } else {
                    1
                };
                if input.is_empty() || output.len() < input.len() * per {
                    self.notes
                        .insert("Some glTF animation tracks were malformed and left out".into());
                    continue;
                }
                nodes.entry(node).or_default()[slot] = Some(Track {
                    input,
                    output,
                    interpolation,
                });
            }
            if morphs {
                self.notes.insert(
                    "Animated glTF morph weights aren't imported yet; the morph steps keep the file's weights".into(),
                );
            }
            let (lo, hi) = nodes.values().flatten().flatten().fold(
                (f64::INFINITY, f64::NEG_INFINITY),
                |(lo, hi), t| {
                    (
                        lo.min(t.input[0]),
                        hi.max(*t.input.last().unwrap_or(&t.input[0])),
                    )
                },
            );
            if nodes.is_empty() || !lo.is_finite() {
                continue;
            }
            let name = anim
                .name()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map_or_else(|| format!("Animation {}", a + 1), str::to_owned);
            clips.push(Clip {
                name,
                lo,
                hi,
                offset: 0.,
                nodes,
            });
        }
        if clips.is_empty() {
            return Ok(());
        }
        if let Some(fps) = match_fps(&clips) {
            self.scene.time.rate = FrameRate::new(fps, 1);
        }
        let rate = self.scene.time.rate;
        let fps = rate.as_f64();
        // Clip times: the first where the file puts it (from 0 if it starts
        // before), each next one on a frame a gap after the one before.
        let mut cursor = 0.;
        for (k, c) in clips.iter_mut().enumerate() {
            c.offset = if k == 0 {
                (-c.lo).max(0.)
            } else {
                ((cursor - c.lo) * fps - 1e-6).ceil() / fps
            };
            cursor = c.hi + c.offset + CLIP_GAP;
        }
        let tick = |seconds: f64| {
            let f = seconds * fps;
            let f = if (f - f.round()).abs() < 1e-4 {
                f.round()
            } else {
                f
            };
            animation::at_frames(rate, f)
        };
        let animated: BTreeSet<usize> =
            clips.iter().flat_map(|c| c.nodes.keys().copied()).collect();
        let mut keyed = 0;
        for node in animated {
            let Some(&id) = self.node_items.get(&node) else {
                continue;
            };
            let Some(gnode) = self.document.nodes().nth(node) else {
                continue;
            };
            let (t, r, s) = gnode.transform().decomposed();
            let rest = Rest {
                t: DVec3::from_array(t.map(f64::from)),
                r: DQuat::from_array(r.map(f64::from)),
                s: DVec3::from_array(s.map(f64::from)),
            };
            let root = self.scene.item(id).is_some_and(|i| i.parent.is_none());
            let Some(current) = self.scene.item(id).map(|i| i.transform.clone()) else {
                continue;
            };
            let stepped = clips
                .iter()
                .filter_map(|c| c.nodes.get(&node))
                .flatten()
                .flatten()
                .all(|t| t.interpolation == Interpolation::Step);
            let mut samples: Vec<(Tick, [f64; 9])> = Vec::new();
            let mut prev = current.rotation;
            for c in &clips {
                let none: [Option<Track>; 3] = Default::default();
                let tracks = c.nodes.get(&node).unwrap_or(&none);
                let mut times: Vec<f64> = vec![c.lo, c.hi];
                for t in tracks.iter().flatten() {
                    times.extend(t.input.iter().copied().filter(|&x| x >= c.lo && x <= c.hi));
                }
                if !stepped && tracks.iter().any(Option::is_some) {
                    let first = ((c.lo + c.offset) * fps - 1e-6).ceil() as i64;
                    let last = ((c.hi + c.offset) * fps + 1e-6).floor() as i64;
                    times.extend((first..=last).map(|f| f as f64 / fps - c.offset));
                }
                times.sort_by(f64::total_cmp);
                for at in times {
                    let tr = tracks[0].as_ref().map_or(rest.t, |t| t.vec(at));
                    let ro = tracks[1].as_ref().map_or(rest.r, |t| t.quat(at));
                    let sc = tracks[2].as_ref().map_or(rest.s, |t| t.vec(at));
                    let local = DMat4::from_scale_rotation_translation(sc, ro, tr);
                    let m = if root { turn * local } else { local };
                    // A sampled pose is scale, turn and move by construction:
                    // a "shear" there is a scale through zero, not the file's.
                    let tf = transform(m, &mut BTreeSet::new());
                    let angles = nearest_angles(&tf, prev);
                    prev = angles;
                    let when = tick(at + c.offset);
                    if samples.last().is_some_and(|(t, _)| *t == when) {
                        samples.pop();
                    }
                    samples.push((
                        when,
                        [
                            tf.translation.x,
                            tf.translation.y,
                            tf.translation.z,
                            angles.x,
                            angles.y,
                            angles.z,
                            tf.scale.x,
                            tf.scale.y,
                            tf.scale.z,
                        ],
                    ));
                }
            }
            let now = [
                current.translation.x,
                current.translation.y,
                current.translation.z,
                current.rotation.x,
                current.rotation.y,
                current.rotation.z,
                current.scale.x,
                current.scale.y,
                current.scale.z,
            ];
            for (c, name) in TRANSFORM_CHANNELS.iter().enumerate() {
                if samples.iter().all(|(_, v)| !differs(v[c], now[c])) {
                    continue;
                }
                let key = ChannelKey::new(id, name);
                let rest = self
                    .scene
                    .animation
                    .channels
                    .get(&key)
                    .map_or(now[c], |ch| ch.rest);
                let mut curve = Curve {
                    stepped,
                    ..Curve::default()
                };
                for &(t, v) in &samples {
                    let mut k = animation::new_key(t, v[c]);
                    k.slope_in = if stepped { Slope::Flat } else { Slope::Linear };
                    k.slope_out = if stepped {
                        Slope::Stepped
                    } else {
                        Slope::Linear
                    };
                    curve.keys.push(k);
                }
                self.scene
                    .animation
                    .channels
                    .insert(key, AnimChannel { curve, rest });
                keyed += 1;
            }
        }
        if keyed == 0 {
            return Ok(());
        }
        let next = self
            .scene
            .animation
            .markers
            .iter()
            .map(|m| m.id)
            .max()
            .unwrap_or(0);
        for (c, id) in clips.iter().zip(next + 1..) {
            let start = tick(c.lo + c.offset);
            self.scene.animation.markers.push(Marker {
                id,
                time: start,
                length: Tick(tick(c.hi + c.offset).0 - start.0),
                owner: None,
                label: c.name.clone(),
                show_label: true,
                shape: Default::default(),
                color: [0.95, 0.75, 0.2],
                frame_limits: false,
            });
        }
        let first = &clips[0];
        let last = &clips[clips.len() - 1];
        self.scene.time.start = tick((first.lo + first.offset).min(0.));
        self.scene.time.end = tick(last.hi + last.offset);
        self.scene.time.current = tick(first.lo + first.offset);
        let now = self.scene.time.current;
        animation::pose(&mut self.scene, now);
        if clips.len() > 1 {
            self.notes.insert(format!(
                "{} glTF animations laid out one after another (markers name them)",
                clips.len()
            ));
        }
        Ok(())
    }
}

/// One glTF animation.
struct Clip {
    name: String,
    lo: f64,
    hi: f64,
    /// Seconds from file time to scene time.
    offset: f64,
    /// Node index → its translation, rotation and scale tracks.
    nodes: BTreeMap<usize, [Option<Track>; 3]>,
}

/// A node's pose where it isn't animated.
struct Rest {
    t: DVec3,
    r: DQuat,
    s: DVec3,
}

/// One sampler: key times (seconds) and values (xyz, or a quaternion's
/// xyzw); CUBICSPLINE holds in-tangent, value, out-tangent per key.
struct Track {
    input: Vec<f64>,
    output: Vec<[f64; 4]>,
    interpolation: Interpolation,
}

impl Track {
    /// The segment `t` falls in and how far along it (0..1), the segment's
    /// length in seconds; before the first or after the last key, that key.
    fn at(&self, t: f64) -> (usize, f64, f64) {
        let n = self.input.len();
        if n == 1 || t <= self.input[0] {
            return (0, 0., 0.);
        }
        if t >= self.input[n - 1] {
            return (n - 1, 0., 0.);
        }
        let k = self
            .input
            .partition_point(|&x| x <= t)
            .saturating_sub(1)
            .min(n - 2);
        let d = self.input[k + 1] - self.input[k];
        let s = if d > 0. { (t - self.input[k]) / d } else { 0. };
        (k, s, d)
    }

    /// Key `k`'s value, in-tangent and out-tangent.
    fn key(&self, k: usize) -> ([f64; 4], [f64; 4], [f64; 4]) {
        if self.interpolation == Interpolation::CubicSpline {
            (
                self.output[3 * k + 1],
                self.output[3 * k],
                self.output[3 * k + 2],
            )
        } else {
            let v = self.output[k];
            (v, [0.; 4], [0.; 4])
        }
    }

    /// The value at `t`, as four numbers (glTF's cubic Hermite for
    /// CUBICSPLINE; `slerp` decides how LINEAR blends).
    fn sample(&self, t: f64, slerp: bool) -> [f64; 4] {
        let (k, s, d) = self.at(t);
        let (v0, _, b0) = self.key(k);
        if s == 0. || self.interpolation == Interpolation::Step {
            return v0;
        }
        let (v1, a1, _) = self.key(k + 1);
        match self.interpolation {
            Interpolation::Linear if slerp => {
                let q0 = DQuat::from_array(v0).normalize();
                let q1 = DQuat::from_array(v1).normalize();
                q0.slerp(q1, s).to_array()
            }
            Interpolation::Linear => std::array::from_fn(|i| v0[i] + (v1[i] - v0[i]) * s),
            _ => {
                let (s2, s3) = (s * s, s * s * s);
                let h00 = 2. * s3 - 3. * s2 + 1.;
                let h10 = s3 - 2. * s2 + s;
                let h01 = -2. * s3 + 3. * s2;
                let h11 = s3 - s2;
                std::array::from_fn(|i| {
                    h00 * v0[i] + h10 * d * b0[i] + h01 * v1[i] + h11 * d * a1[i]
                })
            }
        }
    }

    fn vec(&self, t: f64) -> DVec3 {
        let v = self.sample(t, false);
        DVec3::new(v[0], v[1], v[2])
    }

    fn quat(&self, t: f64) -> DQuat {
        let q = DQuat::from_array(self.sample(t, true));
        if q.is_finite() && q.length_squared() > 0. {
            q.normalize()
        } else {
            DQuat::IDENTITY
        }
    }
}

/// The common frame rate the keys are spaced on: the one nearest the
/// typical key spacing, if most tracks' keys land on its frames.
fn match_fps(clips: &[Clip]) -> Option<i64> {
    let tracks: Vec<&Track> = clips
        .iter()
        .flat_map(|c| c.nodes.values().flatten().flatten())
        .collect();
    let median = |mut v: Vec<f64>| -> Option<f64> {
        if v.is_empty() {
            return None;
        }
        v.sort_by(f64::total_cmp);
        Some(v[v.len() / 2])
    };
    let steps: Vec<f64> = tracks
        .iter()
        .filter(|t| t.input.len() > 2)
        .filter_map(|t| {
            median(
                t.input
                    .windows(2)
                    .map(|w| w[1] - w[0])
                    .filter(|&d| d > 1e-6)
                    .collect(),
            )
        })
        .collect();
    let step = median(steps)?;
    let best = *STANDARD_FPS.iter().min_by(|a, b| {
        (1. / **a as f64 - step)
            .abs()
            .total_cmp(&(1. / **b as f64 - step).abs())
    })?;
    let fits = tracks
        .iter()
        .filter(|t| {
            t.input
                .iter()
                .all(|&x| (x * best as f64 - (x * best as f64).round()).abs() < 0.02)
        })
        .count();
    (fits * 10 >= tracks.len() * 6).then_some(best)
}

/// Angles decomposed from matrices can jump between samples: by whole
/// turns, or to the other angle triple that makes the same rotation
/// (first and last axes half a turn on, the middle one mirrored). Of
/// those, the one nearest `prev` (radians).
fn nearest_angles(t: &Transform, prev: DVec3) -> DVec3 {
    use std::f64::consts::{PI, TAU};
    let near = |v: f64, p: f64| v + ((p - v) / TAU).round() * TAU;
    let [a, b, c] = t.rotation_order().axes();
    let r = t.rotation;
    let mut other = r;
    other[a] += PI;
    other[b] = PI - r[b];
    other[c] += PI;
    [r, other]
        .into_iter()
        .map(|mut v| {
            for i in 0..3 {
                v[i] = near(v[i], prev[i]);
            }
            v
        })
        .min_by(|x, y| {
            x.distance_squared(prev)
                .total_cmp(&y.distance_squared(prev))
        })
        .unwrap_or(r)
}

/// Values a key would tell apart (a hair above float noise).
fn differs(a: f64, b: f64) -> bool {
    (a - b).abs() > 1e-9 * a.abs().max(b.abs()).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(interpolation: Interpolation, output: Vec<[f64; 4]>) -> Track {
        Track {
            input: vec![0., 2.],
            output,
            interpolation,
        }
    }

    #[test]
    fn samplers_follow_the_gltf_interpolations() {
        let (a, b) = ([0.; 4], [1., 2., 3., 0.]);
        let linear = track(Interpolation::Linear, vec![a, b]);
        assert_eq!(linear.vec(1.), DVec3::new(0.5, 1., 1.5));
        assert_eq!(linear.vec(-1.), DVec3::ZERO);
        assert_eq!(linear.vec(5.), DVec3::new(1., 2., 3.));
        let step = track(Interpolation::Step, vec![a, b]);
        assert_eq!(step.vec(1.99), DVec3::ZERO);
        assert_eq!(step.vec(2.), DVec3::new(1., 2., 3.));
        // Flat tangents: a smooth step, half way at the middle, a quarter
        // of the way in at 0.5 s less than linear's.
        let cubic = track(Interpolation::CubicSpline, vec![a, a, a, a, b, a]);
        assert_eq!(cubic.vec(1.), DVec3::new(0.5, 1., 1.5));
        assert!(cubic.vec(0.5).x < 0.25);
        // Out-tangent 1 from 0 to 0 over 2 s: h10(0.5) · 2 s · 1 = 0.25.
        let t = [1., 0., 0., 0.];
        let lean = track(Interpolation::CubicSpline, vec![a, a, t, a, a, a]);
        assert!((lean.vec(1.).x - 0.25).abs() < 1e-12);
        let half = DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2);
        let turn = track(
            Interpolation::Linear,
            vec![DQuat::IDENTITY.to_array(), half.to_array()],
        );
        let mid = turn.quat(1.);
        assert!(mid.angle_between(DQuat::from_rotation_z(std::f64::consts::FRAC_PI_4)) < 1e-9);
    }

    #[test]
    fn the_frame_rate_comes_from_the_key_spacing() {
        let clip = |input: Vec<f64>| Clip {
            name: String::new(),
            lo: 0.,
            hi: 1.,
            offset: 0.,
            nodes: BTreeMap::from([(
                0,
                [
                    Some(Track {
                        output: vec![[0.; 4]; input.len()],
                        input,
                        interpolation: Interpolation::Linear,
                    }),
                    None,
                    None,
                ],
            )]),
        };
        let every = |fps: f64| (0..=30).map(|f| f as f64 / fps).collect::<Vec<_>>();
        assert_eq!(match_fps(&[clip(every(30.))]), Some(30));
        assert_eq!(match_fps(&[clip(every(25.))]), Some(25));
        assert_eq!(match_fps(&[clip(vec![0., 0.013, 0.31, 0.77])]), None);
    }
}
