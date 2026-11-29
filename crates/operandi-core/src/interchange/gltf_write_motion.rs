//! glTF export of morph targets, skins and node animation (the import's
//! counterpart, gltf_motion.rs).
//!
//! A mesh whose Mesh Stack is only Morph Influence and Skin steps goes out
//! in its rest shape (its Base Mesh): each enabled Morph Influence step
//! becomes a morph target (the morph map's offsets, the step's Strength as
//! the default weight, `extras.targetNames` naming them) and the Skin step
//! a glTF skin. Its joints' inverse bind matrices are the setup-pose
//! worlds' inverses times the mesh's world, so the file bends the mesh as
//! the scene does; each point keeps its up to eight strongest effective
//! influences (JOINTS_0/1, WEIGHTS_0/1). Points no joint moves hang on one
//! extra joint under the mesh node, so they stay put.
//!
//! Animation (when the export writes animation, TL-83): every node is
//! sampled once a frame and written as LINEAR translation, rotation and
//! scale tracks where it moves. Range markers on the scene become one
//! glTF animation each, named after them (the first at the scene's times,
//! the others from 0, as the import lays them out); with none, the scene
//! range is one animation.
use super::super::gltf_io::{ARRAY_BUFFER, FLOAT, UNSIGNED_SHORT, floats};
use super::Writer;
use crate::animation;
use crate::mesh_stack::OpKind;
use crate::meshop_morph_influence::MORPH_INFLUENCE_ID;
use crate::skin::{self, SKIN_OP, SkinValues};
use crate::{Item, Mesh, Result};
use glam::{DMat4, DQuat, DVec3};
use serde_json::{Value, json};

/// The most joints a point keeps (two sets of four).
const MOST: usize = 8;

impl Writer<'_> {
    /// The morph targets of `owner`'s enabled Morph Influence steps, on
    /// every primitive of `out` (the glTF mesh). `points`: each vertex's
    /// scene point.
    pub(super) fn morph_targets(
        &mut self,
        owner: &Item,
        mesh: &Mesh,
        points: &[u32],
        out: &mut Value,
    ) {
        let Some(stack) = &owner.mesh_stack else {
            return;
        };
        let mut names = Vec::new();
        let mut weights = Vec::new();
        let mut targets = Vec::new();
        for op in stack.ops.iter().filter(|o| o.enabled) {
            let OpKind::Op { type_id, values } = &op.kind else {
                continue;
            };
            if type_id != MORPH_INFLUENCE_ID {
                continue;
            }
            if op.selection.is_some() || !op.falloffs.is_empty() || !op.selops.is_empty() {
                self.motion_notes.insert(format!(
                    "{}: a Morph Influence step's selection or falloff was left out of glTF",
                    owner.name
                ));
            }
            let name = values
                .get("mapName")
                .and_then(Value::as_str)
                .unwrap_or("Morph");
            let Some(map) = mesh.attributes.relative_morphs.get(name) else {
                continue;
            };
            let offsets: Vec<DVec3> = points
                .iter()
                .map(|p| map.get(p).copied().unwrap_or(DVec3::ZERO))
                .collect();
            let (lo, hi) = offsets.iter().fold(
                (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
                |(lo, hi), p| (lo.min(*p), hi.max(*p)),
            );
            let bounds = |v: DVec3| v.to_array().map(|c| c as f32).to_vec();
            let accessor = self.b.accessor(
                &floats(offsets.iter().flat_map(|p| p.to_array())),
                offsets.len(),
                "VEC3",
                FLOAT,
                ARRAY_BUFFER,
                json!({"min": bounds(lo), "max": bounds(hi)}),
            );
            targets.push(json!({"POSITION": accessor}));
            names.push(name.to_owned());
            weights.push(values.get("strength").and_then(Value::as_f64).unwrap_or(1.));
        }
        if targets.is_empty() {
            return;
        }
        if let Some(primitives) = out["primitives"].as_array_mut() {
            for p in primitives {
                p["targets"] = json!(targets);
            }
        }
        out["weights"] = json!(weights);
        out["extras"] = json!({"targetNames": names});
    }

    /// A glTF skin for every written mesh node whose Skin step it can
    /// carry.
    pub(super) fn skins(&mut self, _turn: DMat4) -> Result<()> {
        let placed = self.placed.clone();
        for (node, (id, _)) in placed.iter().enumerate() {
            let Some(item) = self.scene.item(*id) else {
                continue;
            };
            if item.instance_of.is_some() {
                continue;
            }
            let Some(&m) = self.mesh_of.get(id) else {
                continue;
            };
            let (Some(points), Some(base)) = (
                self.vertex_points.get(&m).cloned(),
                self.scene.animation.rig.export_bases.get(id),
            ) else {
                continue;
            };
            let skins: Vec<&Value> = item
                .mesh_stack
                .iter()
                .flat_map(|s| &s.ops)
                .filter(|o| o.enabled)
                .filter_map(|o| match &o.kind {
                    OpKind::Op { type_id, values } if type_id == SKIN_OP => Some(values),
                    _ => None,
                })
                .collect();
            let Some(values) = skins.first() else {
                continue;
            };
            if skins.len() > 1 {
                self.motion_notes
                    .insert(format!("{}: only its first skin went to glTF", item.name));
            }
            let Ok(v) = serde_json::from_value::<SkinValues>((*values).clone()) else {
                continue;
            };
            if v.interpolation == skin::DUAL_QUATERNION {
                self.motion_notes.insert(format!(
                    "{}: glTF skins blend linearly, not by Dual Quaternion",
                    item.name
                ));
            }
            let Some(joints) = v
                .joints
                .iter()
                .map(|j| self.node_of.get(j).copied())
                .collect::<Option<Vec<usize>>>()
            else {
                self.motion_notes.insert(format!(
                    "{}: skin left out of glTF (not all its joints were written)",
                    item.name
                ));
                continue;
            };
            let base: Mesh = (**base).clone();
            let influences = skin::influences(&base, &v, &v.enabled);
            let mesh_world = self.scene.world_matrix(*id)?;
            let mut inverse: Vec<DMat4> = v
                .joints
                .iter()
                .map(|&j| skin::setup_world(self.scene, j).map(|w| w.inverse() * mesh_world))
                .collect::<Result<_>>()?;
            let mut joint_nodes = joints;
            // Per vertex: up to MOST (joint slot, weight), summing to 1.
            let mut still = None;
            let mut cut = false;
            let per_vertex: Vec<Vec<(usize, f64)>> = points
                .iter()
                .map(|&p| {
                    let mut list: Vec<(usize, f64)> = influences
                        .get(p as usize)
                        .map(|l| l.iter().map(|&(i, w)| (i as usize, w)).collect())
                        .unwrap_or_default();
                    list.retain(|(_, w)| *w > 0.);
                    list.sort_by(|a, b| b.1.total_cmp(&a.1));
                    if list.len() > MOST {
                        cut = true;
                        list.truncate(MOST);
                    }
                    if list.is_empty() {
                        let slot = *still.get_or_insert(inverse.len());
                        list.push((slot, 1.));
                    }
                    let sum: f64 = list.iter().map(|(_, w)| w).sum();
                    list.iter().map(|&(i, w)| (i, w / sum)).collect()
                })
                .collect();
            if cut {
                self.motion_notes.insert(format!(
                    "{}: points with over {MOST} joints keep their {MOST} strongest in glTF",
                    item.name
                ));
            }
            if still.is_some() {
                // Unweighted points: a joint under the mesh node, which
                // places them where the mesh is.
                let rest = self.nodes.len();
                self.nodes
                    .push(json!({"name": format!("{} Rest", item.name)}));
                let children = self.nodes[node]
                    .as_object_mut()
                    .expect("a node object")
                    .entry("children")
                    .or_insert_with(|| json!([]));
                children.as_array_mut().expect("children").push(json!(rest));
                joint_nodes.push(rest);
                inverse.push(DMat4::IDENTITY);
            }
            let sets = per_vertex
                .iter()
                .map(Vec::len)
                .max()
                .unwrap_or(1)
                .div_ceil(4);
            let mut attributes = Vec::new();
            for set in 0..sets {
                let mut j: Vec<u8> = Vec::with_capacity(per_vertex.len() * 8);
                let mut w: Vec<f64> = Vec::with_capacity(per_vertex.len() * 4);
                for list in &per_vertex {
                    for k in 0..4 {
                        let (slot, weight) = list.get(set * 4 + k).copied().unwrap_or((0, 0.));
                        j.extend((slot as u16).to_le_bytes());
                        w.push(weight);
                    }
                }
                let joints = self.b.accessor(
                    &j,
                    per_vertex.len(),
                    "VEC4",
                    UNSIGNED_SHORT,
                    ARRAY_BUFFER,
                    json!({}),
                );
                let weights = self.b.accessor(
                    &floats(w),
                    per_vertex.len(),
                    "VEC4",
                    FLOAT,
                    ARRAY_BUFFER,
                    json!({}),
                );
                attributes.push((
                    format!("JOINTS_{set}"),
                    joints,
                    format!("WEIGHTS_{set}"),
                    weights,
                ));
            }
            if let Some(primitives) = self.meshes[m]["primitives"].as_array_mut() {
                for p in primitives {
                    for (jn, ja, wn, wa) in &attributes {
                        p["attributes"][jn] = json!(ja);
                        p["attributes"][wn] = json!(wa);
                    }
                }
            }
            let ibm = self.b.accessor(
                &floats(inverse.iter().flat_map(|m| m.to_cols_array())),
                inverse.len(),
                "MAT4",
                FLOAT,
                0,
                json!({}),
            );
            self.nodes[node]["skin"] = json!(self.skins.len());
            self.skins.push(json!({
                "name": item.name,
                "joints": joint_nodes,
                "inverseBindMatrices": ibm,
            }));
        }
        Ok(())
    }

    /// The scene's animation as glTF animations, sampled once a frame.
    pub(super) fn animations(&mut self, turn: DMat4) -> Result<()> {
        let animated = self.scene.animation.channels.iter().any(|(k, c)| {
            !c.curve.keys.is_empty()
                && k.transform_part().is_some()
                && self.node_of.contains_key(&k.item)
        });
        if !animated {
            return Ok(());
        }
        let rate = self.scene.time.rate;
        let fps = rate.as_f64();
        // Clips: the scene's range markers, else the scene range.
        let mut clips: Vec<(String, i64, i64)> = self
            .scene
            .animation
            .markers
            .iter()
            .filter(|m| m.owner.is_none() && m.length.0 > 0)
            .enumerate()
            .map(|(k, m)| {
                let name = if m.label.trim().is_empty() {
                    format!("Animation {}", k + 1)
                } else {
                    m.label.clone()
                };
                let start = rate.frame_at(m.time);
                (
                    name,
                    start,
                    rate.frame_at(crate::time_tick::Tick(m.time.0 + m.length.0)),
                )
            })
            .collect();
        clips.sort_by_key(|c| c.1);
        if clips.is_empty() {
            clips.push((
                "Animation".into(),
                rate.frame_at(self.scene.time.start),
                rate.frame_at(self.scene.time.end),
            ));
        }
        if !self.scene.animation.rig.pieces.is_empty() {
            self.motion_notes
                .insert("Rig pieces (constraints, IK) aren't baked into glTF animation yet".into());
        }
        // Each node's still pose, as written.
        let still: Vec<Option<(DVec3, DQuat, DVec3)>> = self
            .placed
            .iter()
            .enumerate()
            .map(|(n, _)| node_pose(&self.nodes[n]))
            .collect();
        let mut posed = self.scene.clone();
        for (k, (name, first, last)) in clips.into_iter().enumerate() {
            if last <= first {
                continue;
            }
            let frames: Vec<i64> = (first..=last).collect();
            // samples[node][frame]
            let mut samples: Vec<Vec<(DVec3, DQuat, DVec3)>> =
                vec![Vec::with_capacity(frames.len()); self.placed.len()];
            for &f in &frames {
                animation::pose(&mut posed, rate.tick_of(f));
                for (n, (id, parent)) in self.placed.iter().enumerate() {
                    let world = posed.world_matrix(*id)?;
                    let local = match parent {
                        Some(p) => posed.world_matrix(*p)?.inverse() * world,
                        None => turn * world,
                    };
                    let (s, mut r, t) = local.to_scale_rotation_translation();
                    if let Some(prev) = samples[n].last()
                        && prev.1.dot(r) < 0.
                    {
                        r = -r;
                    }
                    samples[n].push((t, r, s));
                }
            }
            // The first clip keeps the scene's times (from 0), so a file
            // whose animation starts late comes back the same; later ones
            // start at 0.
            let zero = if k == 0 { first.min(0) } else { first };
            let times: Vec<f64> = frames.iter().map(|f| (f - zero) as f64 / fps).collect();
            let mut input = None;
            let mut channels = Vec::new();
            let mut samplers = Vec::new();
            for (n, list) in samples.iter().enumerate() {
                let Some(rest) = still[n] else {
                    continue;
                };
                let tracks: [(&str, Vec<f64>, usize, bool); 3] = [
                    (
                        "translation",
                        list.iter().flat_map(|p| p.0.to_array()).collect(),
                        3,
                        list.iter()
                            .any(|p| !p.0.abs_diff_eq(rest.0, 1e-9 * rest.0.length().max(1.))),
                    ),
                    (
                        "rotation",
                        list.iter()
                            .flat_map(|p| p.1.normalize().to_array())
                            .collect(),
                        4,
                        list.iter().any(|p| p.1.dot(rest.1).abs() < 1. - 1e-12),
                    ),
                    (
                        "scale",
                        list.iter().flat_map(|p| p.2.to_array()).collect(),
                        3,
                        list.iter()
                            .any(|p| !p.2.abs_diff_eq(rest.2, 1e-9 * rest.2.length().max(1.))),
                    ),
                ];
                for (path, values, width, moves) in tracks {
                    if !moves {
                        continue;
                    }
                    let input = *input.get_or_insert_with(|| {
                        self.b.accessor(
                            &floats(times.iter().copied()),
                            times.len(),
                            "SCALAR",
                            FLOAT,
                            0,
                            json!({"min": [times[0] as f32], "max": [times[times.len() - 1] as f32]}),
                        )
                    });
                    let output = self.b.accessor(
                        &floats(values),
                        times.len(),
                        if width == 4 { "VEC4" } else { "VEC3" },
                        FLOAT,
                        0,
                        json!({}),
                    );
                    channels.push(json!({
                        "sampler": samplers.len(),
                        "target": {"node": n, "path": path},
                    }));
                    samplers
                        .push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
                }
            }
            if channels.is_empty() {
                continue;
            }
            self.animations.push(json!({
                "name": name,
                "channels": channels,
                "samplers": samplers,
            }));
        }
        if self.nodes.iter().any(|n| n.get("matrix").is_some()) {
            self.motion_notes
                .insert("Sheared glTF nodes aren't animated (glTF animates only TRS)".into());
        }
        Ok(())
    }
}

/// A node's written translation, rotation and scale; `None` for a node
/// written as a matrix (glTF can't animate those).
fn node_pose(node: &Value) -> Option<(DVec3, DQuat, DVec3)> {
    if node.get("matrix").is_some() {
        return None;
    }
    let read = |key: &str, default: &[f64]| -> Vec<f64> {
        node.get(key)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_f64).collect())
            .filter(|v: &Vec<f64>| v.len() == default.len())
            .unwrap_or_else(|| default.to_vec())
    };
    let t = read("translation", &[0., 0., 0.]);
    let r = read("rotation", &[0., 0., 0., 1.]);
    let s = read("scale", &[1., 1., 1.]);
    Some((
        DVec3::new(t[0], t[1], t[2]),
        DQuat::from_xyzw(r[0], r[1], r[2], r[3]),
        DVec3::new(s[0], s[1], s[2]),
    ))
}
