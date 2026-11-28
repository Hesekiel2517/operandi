//! Cable Geometry as a Mesh Stack op (`cable.geometry`, Operandi's own id;
//! from Leonard Billeke's qkCableKit for Modo, ported with the author's
//! consent under MIT; notice in `docs/licenses/qkcablekit/LICENSE`).
//!
//! The op turns the curves and polylines of the mesh into cable meshes:
//! round or profiled tubes with bevelled caps, sheaths whose wires fan out
//! of a hollow mouth, stripped ends with a bare or stranded conductor. The
//! drawn curves go (Keep Curves keeps them). Every count depends only on
//! the input topology and the values, so an animated input (Cable Grow,
//! Cable Sim, a deformer) keeps the cable's point order.
//!
//! Inputs on the drawn curves (point maps): weight `cable_radius` (or Cable
//! Sim's `cable_sim_radius`) in millimetres, or as a factor of Radius;
//! colour `cable_normal`, Cable Sim's material frame. A face polygon with
//! the part `qk_profile` is the Custom profile (drawn in XY around the
//! origin) and is left out of the result. Curves with the part `strand`
//! (the op's own output) aren't read.
//!
//! What runs: `cable_build::build` with the kit's geometry core
//! (`cable_*` files). The kit's Modo glue (channels, mesh access, the
//! Check Geometry and Assign Slots commands) is rewritten here against
//! Operandi's mesh. Provisional: Bundles and ties are a later step, and
//! there is no Check Geometry report or Assign Slots button yet.
use crate::cable_build::{self, CablePath, Settings};
use crate::cable_inputs::{self, RadiusMode};
use crate::cable_materials::{self, Assign, PathTags};
use crate::cable_profiles::{self, ProfileKind};
use crate::cable_sections::OutputKind;
use crate::cable_strands::StripMode;
use crate::curves::{self, CurveKind};
use crate::mesh_stack_builtin::{check, choice, count, distance};
use crate::meshop_curve_common::{drop_faces, kind_of, points_of};
use crate::meshop_types::{Field, FieldKind, OpContext, OpDef, OpNote, Typed, TypedOp};
use crate::{Face, Mesh, PolygonRepresentation, Result};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

pub const ID: &str = "cable.geometry";
/// Radius maps tried when Radius Map is empty: Cable Sim's output first.
pub const RADIUS_AUTO: [&str; 2] = ["cable_sim_radius", "cable_radius"];
/// Radius Map value for "no map".
pub const NO_MAP: &str = "(none)";
/// Cable Sim's material frame (a colour map holding a direction).
pub const NORMAL_MAP: &str = "cable_normal";
/// The op's own strand output is never input again.
pub const STRAND_PART: &str = "strand";
/// The face polygon of a Custom profile.
pub const PROFILE_PART: &str = "qk_profile";
/// Samples per span when a drawn curve is measured before it is cut into
/// even pieces.
const DENSE_STEPS: usize = 32;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct CableGeometryOp {
    /// Empty = automatic (`cable_sim_radius`, else `cable_radius`), `(none)`.
    pub radius_map: String,
    /// 0 Millimetres, 1 Factor.
    pub radius_mode: u32,
    pub radius_scale: f64,
    pub radius: f64,
    /// Paths branching off another get this radius (no map); 0 = off.
    pub wire_radius: f64,
    /// 0 Round, 1 Flat Oval, 2 Rectangle, 3 Twin, 4 Ribbon, 5 Custom.
    pub profile: u32,
    pub profile_points: u32,
    pub profile_aspect: f64,
    pub profile_corner: f64,
    pub profile_conductors: u32,
    /// Radians.
    pub profile_rotation: f64,
    pub keep_curves: bool,
    /// 0 = Auto (at most ~12° per ring on drawn curves; polylines 1).
    pub subdivide: u32,
    pub curve_segments: u32,
    pub sides: u32,
    pub core_sides: u32,
    pub wall: f64,
    /// Multiples of the sheath radius.
    pub insert_depth: f64,
    /// Multiples of the sheath radius.
    pub fan_length: f64,
    pub open_ends: bool,
    /// 0 None, 1 Free Ends, 2 Start, 3 End, 4 Both.
    pub strip_ends: u32,
    pub strip_length: f64,
    pub conductor_ratio: f64,
    /// 0 Coarse, 1 Tubes, 2 Polylines.
    pub strand_detail: u32,
    pub strand_count: u32,
    /// Lay length in conductor diameters.
    pub strand_lay: f64,
    pub strand_rings: u32,
    pub strand_jitter: f64,
    pub strand_splay: f64,
    pub seed: u32,
    /// `"3,1,2@40; 7,6"`: wire order per mouth, start angle in degrees.
    pub slot_order: String,
    pub cable_materials: String,
    pub conductor_material: String,
    /// 0 Faces, 1 Subdivision, 2 Catmull-Clark.
    pub output: u32,
    pub edge_width: f64,
    pub up_vector_x: f64,
    pub up_vector_y: f64,
    pub up_vector_z: f64,
    /// Degrees per metre.
    pub twist: f64,
    /// Use Cable Sim's `cable_normal` frame when the polylines carry it.
    pub sim_frames: bool,
}
impl Default for CableGeometryOp {
    fn default() -> Self {
        Self {
            radius_map: String::new(),
            radius_mode: 0,
            radius_scale: 1.,
            radius: 0.003,
            wire_radius: 0.,
            profile: 0,
            profile_points: 32,
            profile_aspect: 3.,
            profile_corner: 0.3,
            profile_conductors: 3,
            profile_rotation: 0.,
            keep_curves: false,
            subdivide: 0,
            curve_segments: 8,
            sides: 12,
            core_sides: 8,
            wall: 0.2,
            insert_depth: 3.,
            fan_length: 4.,
            open_ends: false,
            strip_ends: 1,
            strip_length: 0.008,
            conductor_ratio: 0.55,
            strand_detail: 0,
            strand_count: 19,
            strand_lay: 12.,
            strand_rings: 8,
            strand_jitter: 0.15,
            strand_splay: 0.2,
            seed: 1,
            slot_order: String::new(),
            cable_materials: String::new(),
            conductor_material: String::new(),
            output: 0,
            edge_width: 0.06,
            up_vector_x: 0.,
            up_vector_y: 1.,
            up_vector_z: 0.,
            twist: 0.,
            sim_frames: true,
        }
    }
}

/// One drawn path as read from the mesh.
struct Entry {
    face: usize,
    tags: PathTags,
}

fn output_kind(i: u32) -> OutputKind {
    match i {
        1 => OutputKind::Subd,
        2 => OutputKind::CatmullClark,
        _ => OutputKind::Faces,
    }
}

/// `n` points evenly spaced by arc length along the polyline `dense`.
pub(crate) fn even_by_length(dense: &[DVec3], n: usize) -> Vec<DVec3> {
    let s = crate::cable_frames::arc_length(dense);
    let total = s.last().copied().unwrap_or(0.);
    if dense.len() < 2 || n < 2 || total <= 0. {
        return vec![dense.first().copied().unwrap_or_default(); n.max(1)];
    }
    (0..n)
        .map(|i| {
            let (a, f) = crate::cable_frames::interp_index(&s, total * i as f64 / (n - 1) as f64);
            dense[a] + (dense[a + 1] - dense[a]) * f
        })
        .collect()
}

impl CableGeometryOp {
    fn settings(&self) -> Settings {
        Settings {
            sides: self.sides as usize,
            core_sides: self.core_sides as usize,
            subdivide: self.subdivide.max(1) as usize,
            kind: output_kind(self.output),
            edge: self.edge_width,
            up: DVec3::new(self.up_vector_x, self.up_vector_y, self.up_vector_z),
            twist: self.twist,
            wall: self.wall,
            insert_depth: self.insert_depth,
            fan_length: self.fan_length,
            open_ends: self.open_ends,
            slot_order: self.slot_order.clone(),
            strip_ends: StripMode::from_index(self.strip_ends),
            strip_length: self.strip_length,
            conductor_ratio: self.conductor_ratio,
            strand_detail: self.strand_detail.min(2),
            strand_count: self.strand_count as usize,
            strand_lay: self.strand_lay,
            strand_rings: self.strand_rings as usize,
            strand_jitter: self.strand_jitter,
            strand_splay: self.strand_splay,
            seed: i64::from(self.seed),
            ..Default::default()
        }
        .checked()
    }

    fn check_values(&self) -> Result<()> {
        crate::mesh_stack_builtin::finite(
            &[
                self.radius,
                self.radius_scale,
                self.wire_radius,
                self.profile_aspect,
                self.profile_corner,
                self.profile_rotation,
                self.wall,
                self.insert_depth,
                self.fan_length,
                self.strip_length,
                self.conductor_ratio,
                self.strand_lay,
                self.strand_jitter,
                self.strand_splay,
                self.edge_width,
                self.up_vector_x,
                self.up_vector_y,
                self.up_vector_z,
                self.twist,
            ],
            "Cable Geometry",
        )?;
        if self.radius <= 0. {
            return Err("Radius must be more than 0".into());
        }
        Ok(())
    }
}

fn say(ctx: &OpContext, seen: &mut BTreeSet<String>, text: String) {
    if seen.insert(text.clone()) {
        ctx.note(OpNote {
            item: 0,
            text,
            problem: false,
        });
    }
}

impl TypedOp for CableGeometryOp {
    fn run(&self, ctx: &OpContext) -> Result<Mesh> {
        self.check_values()?;
        let input = ctx.input;
        let mut seen = BTreeSet::new();

        // The drawn paths, in element order (with no Selection, every one).
        let chosen: BTreeSet<u32> = ctx.chosen_or_all()?.into_iter().collect();
        let mut entries = Vec::new();
        let mut profile_faces = Vec::new();
        for (f, face) in input.faces.iter().enumerate() {
            if face.part.as_deref() == Some(PROFILE_PART) && !input.is_polyline(f) {
                profile_faces.push(f);
                continue;
            }
            if !input.is_polyline(f) || !chosen.contains(&(f as u32)) {
                continue;
            }
            if face.part.as_deref() == Some(STRAND_PART) || face.vertices.len() < 2 {
                continue;
            }
            entries.push(Entry {
                face: f,
                tags: PathTags {
                    material: face.material.clone(),
                    part: face.part.clone(),
                },
            });
        }
        if entries.is_empty() {
            return Ok(input.clone());
        }

        // Radius map: empty = automatic, "(none)" = none.
        let chosen_map = self.radius_map.trim();
        let weights = &input.attributes.point_weights;
        let map = if chosen_map == NO_MAP {
            None
        } else if chosen_map.is_empty() {
            RADIUS_AUTO.iter().find_map(|n| weights.get(*n))
        } else {
            let m = weights.get(chosen_map);
            if m.is_none() {
                say(
                    ctx,
                    &mut seen,
                    format!(
                        "Radius map '{chosen_map}' is missing in the mesh: the Radius value applies"
                    ),
                );
            }
            m
        };
        let normals = if self.sim_frames {
            input.attributes.point_colors.get(NORMAL_MAP)
        } else {
            None
        };
        let mode = if self.radius_mode == 1 {
            RadiusMode::Factor
        } else {
            RadiusMode::Millimetres
        };
        let scale = self.radius_scale.max(1e-6);
        let segments = self.curve_segments.clamp(1, 32) as usize;
        let auto_sub = self.subdivide == 0;

        let mut paths = Vec::with_capacity(entries.len());
        for e in &entries {
            let ids = &input.faces[e.face].vertices;
            let (kind, closed) = kind_of(input, e.face);
            let mut ctrl = points_of(input, e.face);
            let mut ids: Vec<u32> = ids.clone();
            if closed && kind == CurveKind::Line {
                ctrl.push(ctrl[0]);
                ids.push(ids[0]);
            }
            let raw: Vec<Option<f64>> = ids
                .iter()
                .map(|v| map.and_then(|m| m.get(v).copied()))
                .collect();
            let rad: Vec<f64> = cable_inputs::radii(&raw, mode, self.radius)
                .into_iter()
                .map(|r| r * scale)
                .collect();
            let mut path = CablePath {
                points: ctrl.clone(),
                radius: rad.clone(),
                normals: None,
                subdivide: None,
            };
            if kind == CurveKind::Line {
                // Polylines (Cable Sim, Cable Grow) keep Auto at 1: a shape
                // dependent factor would change the ring count over time.
                if let Some(nm) = normals {
                    let n: Option<Vec<DVec3>> = ids
                        .iter()
                        .map(|v| nm.get(v).map(|c| c.truncate()))
                        .collect();
                    path.normals = n;
                }
            } else {
                // Even pieces along the drawn curve, a fixed count per
                // control point; the ends pinned to the end control points so
                // snapped junctions are found.
                let mut dense = curves::sample(&ctrl, kind, closed, DENSE_STEPS);
                if closed && let Some(&first) = dense.first() {
                    dense.push(first);
                }
                let n = (ctrl.len() - 1) * segments + 1;
                let samples = even_by_length(&dense, n);
                let (first, last) = if closed {
                    (dense[0], dense[0])
                } else {
                    (ctrl[0], ctrl[ctrl.len() - 1])
                };
                path.points = cable_inputs::pin_ends(&samples, first, last, segments);
                path.radius = cable_inputs::chord_interp(&ctrl, &rad, n);
                path.subdivide = Some(if auto_sub {
                    cable_inputs::auto_subdivide(&path.points, 12., 8)
                } else {
                    self.subdivide as usize
                });
            }
            paths.push(path);
        }

        // Slivers (pieces of Cable Grow not grown yet) and duplicate points.
        let (kept, dropped, merged) = cable_inputs::condition(paths, 0.75);
        if dropped > 0 || merged > 0 {
            say(
                ctx,
                &mut seen,
                format!(
                    "{dropped} path(s) shorter than 3/4 diameter skipped, {merged} duplicate \
                     point(s) merged"
                ),
            );
        }
        if kept.is_empty() {
            return Ok(input.clone());
        }
        let entries: Vec<&Entry> = kept.iter().map(|(i, _)| &entries[*i]).collect();
        let mut paths: Vec<CablePath> = kept.into_iter().map(|(_, p)| p).collect();
        if self.wire_radius > 0. && map.is_none() {
            cable_inputs::assign_wire_radius(&mut paths, self.wire_radius * scale);
        }
        cable_inputs::junction_radius(&mut paths);

        let mut settings = self.settings();
        let prof_kind = ProfileKind::from_index(self.profile);
        if prof_kind != ProfileKind::Round {
            let custom: Option<Vec<[f64; 2]>> = if prof_kind == ProfileKind::Custom {
                if profile_faces.len() > 1 {
                    say(
                        ctx,
                        &mut seen,
                        format!(
                            "Profile: {} polygons carry the part '{PROFILE_PART}'; the one with \
                             the most points is used",
                            profile_faces.len()
                        ),
                    );
                }
                profile_faces
                    .iter()
                    .max_by_key(|&&f| input.faces[f].vertices.len())
                    .map(|&f| points_of(input, f).iter().map(|p| [p.x, p.y]).collect())
            } else {
                None
            };
            match cable_profiles::get(
                prof_kind,
                self.profile_points as usize,
                self.profile_aspect,
                self.profile_corner,
                self.profile_conductors as usize,
                self.profile_rotation.to_degrees(),
                custom.as_deref(),
            ) {
                Ok(p) => settings.profile = Some(p),
                Err(e) => say(
                    ctx,
                    &mut seen,
                    format!("Profile: {e}; the cables stay round"),
                ),
            }
        }

        let geo = cable_build::build(&paths, &settings);

        let path_tags: Vec<PathTags> = entries.iter().map(|e| e.tags.clone()).collect();
        let (tags, poly_path) = cable_materials::assign(
            &path_tags,
            &geo.poly_path,
            &geo.poly_elem,
            &Assign {
                cores: Some(&geo.cores),
                cable_names: cable_materials::names(&self.cable_materials),
                conductor: self.conductor_material.clone(),
                ..Default::default()
            },
        );
        if let Some(prof) = &settings.profile {
            let round: Vec<String> = (0..paths.len())
                .filter(|k| !geo.profiled.contains(k))
                .take(8)
                .map(|k| k.to_string())
                .collect();
            if !round.is_empty() {
                say(
                    ctx,
                    &mut seen,
                    format!(
                        "Profile {} applies to single cables: sheaths and wires stay round \
                         (path(s) {})",
                        prof.name(),
                        round.join(", ")
                    ),
                );
            }
        }
        for note in &geo.notes {
            say(ctx, &mut seen, note.clone());
        }

        // The result: the input without the drawn paths (unless kept) and
        // the profile template, plus the cables.
        let rep = match settings.kind {
            OutputKind::Faces => PolygonRepresentation::Face,
            OutputKind::Subd => PolygonRepresentation::Subdivs,
            OutputKind::CatmullClark => PolygonRepresentation::CatmullClark,
        };
        let faces: Vec<Face> = geo
            .polys
            .iter()
            .zip(&poly_path)
            .map(|(p, &path)| {
                let t = tags.get(path).cloned().unwrap_or_default();
                Face {
                    vertices: p.clone(),
                    uv: None,
                    material: if t.material.is_empty() {
                        crate::material::DEFAULT_MATERIAL.to_owned()
                    } else {
                        t.material
                    },
                    smooth: true,
                    part: t.part,
                    material_label: None,
                }
            })
            .collect();
        let n_faces = faces.len();
        let mut cables = Mesh {
            vertices: geo.points,
            faces: faces.into(),
            ..Default::default()
        };
        if rep != PolygonRepresentation::Face {
            cables.attributes.representations = vec![rep; n_faces];
        }
        let mut gone: BTreeSet<usize> = profile_faces.into_iter().collect();
        if !self.keep_curves {
            gone.extend(entries.iter().map(|e| e.face));
        }
        let mut out = drop_faces(input, &gone)?;
        let first = out.faces.len() as u32;
        crate::append_mesh(&mut out, cables)?;
        let n = out.faces.len() as u32;
        ctx.tag(&mut out, "cable", first..n);
        Ok(out)
    }
}

pub(crate) fn entries() -> Vec<Arc<dyn OpDef>> {
    vec![Arc::new(
        Typed::<CableGeometryOp>::new(
            ID,
            "Cable Geometry",
            "Curves",
            true,
            vec![
                Field::new("radiusMap", "Radius Map", FieldKind::Text),
                choice("radiusMode", "Radius Map Units", &["Millimetres", "Factor"]),
                Field::new("radiusScale", "Radius Scale", FieldKind::Percent),
                distance("radius", "Radius"),
                distance("wireRadius", "Wire Radius"),
                choice(
                    "profile",
                    "Profile",
                    &[
                        "Round",
                        "Flat Oval",
                        "Rectangle",
                        "Twin",
                        "Ribbon",
                        "Custom",
                    ],
                ),
                count("profilePoints", "Profile Points", 8, 256),
                Field::new("profileAspect", "Profile Aspect", FieldKind::Number),
                Field::new("profileCorner", "Profile Corner", FieldKind::Percent),
                count("profileConductors", "Profile Conductors", 1, 32),
                Field::new("profileRotation", "Profile Rotation", FieldKind::Angle),
                check("keepCurves", "Keep Curves"),
                count("subdivide", "Subdivide (0 = Auto)", 0, 8),
                count("curveSegments", "Curve Segments", 1, 32),
                count("sides", "Sides", 4, 32),
                count("coreSides", "Wire Sides", 4, 32),
                Field::new("wall", "Sheath Wall", FieldKind::Percent),
                Field::new("insertDepth", "Insert Depth", FieldKind::Number),
                Field::new("fanLength", "Fan Length", FieldKind::Number),
                check("openEnds", "Open Ends"),
                choice(
                    "stripEnds",
                    "Strip Ends",
                    &["None", "Free Ends", "Start", "End", "Both"],
                ),
                distance("stripLength", "Strip Length"),
                Field::new("conductorRatio", "Conductor Ratio", FieldKind::Percent),
                choice(
                    "strandDetail",
                    "Strand Detail",
                    &["Coarse", "Tubes", "Polylines"],
                ),
                count("strandCount", "Strand Count", 7, 37),
                Field::new("strandLay", "Strand Lay", FieldKind::Number),
                count("strandRings", "Strand Rings", 3, 32),
                Field::new("strandJitter", "Strand Jitter", FieldKind::Percent),
                Field::new("strandSplay", "Strand Splay", FieldKind::Percent),
                count("seed", "Seed", 0, 99_999),
                Field::new("slotOrder", "Slot Order", FieldKind::Text),
                Field::new("cableMaterials", "Cable Materials", FieldKind::Text),
                Field::new("conductorMaterial", "Conductor Material", FieldKind::Text),
                choice(
                    "output",
                    "Output",
                    &["Faces", "Subdivision", "Catmull-Clark"],
                ),
                Field::new("edgeWidth", "Edge Width", FieldKind::Percent),
                Field::new("upVectorX", "Up Vector X", FieldKind::Number),
                Field::new("upVectorY", "Up Vector Y", FieldKind::Number),
                Field::new("upVectorZ", "Up Vector Z", FieldKind::Number),
                Field::new("twist", "Twist (°/m)", FieldKind::Number),
                check("simFrames", "Use Sim Frames"),
            ],
        )
        .with_groups(&[("cable", "Cables")]),
    )]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_pieces_by_length() {
        let p = even_by_length(&[DVec3::ZERO, DVec3::X, DVec3::new(3., 0., 0.)], 4);
        assert_eq!(p.len(), 4);
        assert!((p[1].x - 1.).abs() < 1e-12 && (p[2].x - 2.).abs() < 1e-12);
    }
}
