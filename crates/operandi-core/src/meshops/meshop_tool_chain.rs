//! Falloffs on Mesh Stack operations (BEHAVIOR-MESHOP-FALLOFFS MSF-01..23,
//! GitHub #43). A falloff is a scene item of its own (MSF-03): a place
//! (the item's transform) and its layers. Each operation that takes one
//! has a **Tool Chain** input, an ordered list of falloff item ids
//! (`MeshOp::falloffs`, MSF-02/05): links from the falloff items into
//! the op, so one falloff can feed several ops (MSF-21) and an op can take
//! several later (MSF-22). A falloff shapes only the ops it is linked to
//! (MSF-01); the old stack-wide Falloff step (MOQ-67) is retired, and a
//! scene that has one opens with it turned into a falloff item linked to
//! each step it used to shape ([`retire_falloff_steps`]).
//!
//! What a linked falloff does: ops that move points (and keep the point
//! count) move each point only by the weight at its old place (MSF-10);
//! Polygon Bevel and Smooth Shift weigh their shift and inset by it, as
//! their tools do; Operandi's primitives build their shape with it through
//! their Falloff Scale, Offset and Twist rows (MSF-11, kept as Operandi's
//! own, MSF-Q1). Other ops that add or remove points aren't shaped and
//! say so on their row.
//!
//! One falloff per op for now (MSF-22, as Modo): adding or linking one
//! replaces the op's falloff. The chain is still saved as a list whose
//! links carry a Blend (Add, Subtract, Multiply, Min, Max, clamped to
//! 0..1, Operandi's own), so stacking several comes without a format
//! change; evaluation already combines them that way. Provisional: a new
//! falloff is fitted to its op's shape
//! (MSF-20, Operandi's own, MSF-Q2); deleting a falloff item drops its
//! links (MSF-23). Only the falloffs that weigh positions are offered
//! (Linear, Radial, Cylinder, Noise), as before.
use crate::mesh_stack::{MeshOp, OpKind};
use crate::mesh_stack_editor::OpRef;
use crate::meshop_tool_pipe::FALLOFF_ID;
use crate::{
    CylinderFalloff, Editor, Falloff, Item, LinearFalloff, Mesh, RadialFalloff, Result, Scene,
    ShapeWeights,
};
use glam::{DMat4, DVec3};
use serde::{Deserialize, Serialize};

/// A falloff item's own settings (`Item::falloff`, native version 69):
/// its layers, read in the item's own space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FalloffItem {
    pub layers: ShapeWeights,
}

/// The kinds of falloff an op's Tool Chain offers (Add Tool Chain).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FalloffKind {
    Linear,
    Radial,
    Cylinder,
    Noise,
}
impl FalloffKind {
    pub const ALL: [Self; 4] = [Self::Linear, Self::Radial, Self::Cylinder, Self::Noise];
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Radial => "Radial",
            Self::Cylinder => "Cylinder",
            Self::Noise => "Noise",
        }
    }
    /// The script word: `linear`, `radial`, `cylinder`, `noise`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Radial => "radial",
            Self::Cylinder => "cylinder",
            Self::Noise => "noise",
        }
    }
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.word().eq_ignore_ascii_case(word.trim()))
    }
    /// The kind of `f`, if it's one of these.
    pub fn of(f: &Falloff) -> Option<Self> {
        Some(match f {
            Falloff::Linear(_) => Self::Linear,
            Falloff::Radial(_) => Self::Radial,
            Falloff::Cylinder(_) => Self::Cylinder,
            Falloff::Noise(_) => Self::Noise,
            _ => return None,
        })
    }
    /// A new falloff of this kind fitted to an op's shape (MSF-20, kept as
    /// Operandi's own): along its axis, full at the top and none at the
    /// base, read from the op's Center, Size and Axis values (a box of
    /// half a metre when it has none).
    pub fn fitted(self, values: &serde_json::Value) -> Falloff {
        let f64_of = |k: &str| values.get(k).and_then(|v| v.as_f64()).unwrap_or(0.);
        let centre = DVec3::new(f64_of("cenX"), f64_of("cenY"), f64_of("cenZ"));
        // A box's Size is its full width; the round shapes' are radii.
        let full = values.get("segmentsX").is_some();
        let size = DVec3::new(f64_of("sizeX"), f64_of("sizeY"), f64_of("sizeZ"))
            * if full { 0.5 } else { 1. };
        let size = if size.cmpeq(DVec3::ZERO).any() || !size.is_finite() {
            DVec3::splat(0.5)
        } else {
            size.abs()
        };
        let axis = values
            .get("axis")
            .and_then(|v| v.as_u64())
            .unwrap_or(1)
            .min(2) as usize;
        let mut up = DVec3::ZERO;
        up[axis] = size[axis];
        match self {
            Self::Linear => Falloff::Linear(LinearFalloff {
                start: centre + up,
                end: centre - up,
                ..Default::default()
            }),
            Self::Radial => Falloff::Radial(RadialFalloff {
                center: centre,
                size,
                ..Default::default()
            }),
            Self::Cylinder => Falloff::Cylinder(CylinderFalloff {
                center: centre,
                size,
                axis,
                ..Default::default()
            }),
            Self::Noise => Falloff::Noise(Default::default()),
        }
    }
}

/// The built-in ops with a Falloffs slot (MSF-07's 50 ops and MSF-08's
/// deformers), sorted. A deformer's falloff weights each point's move on
/// top of its Strength. The
/// Symmetry and Set Work Plane steps take none (Operandi's own), nor does
/// any op not listed (Booleans, drills, Merge Meshes, curve ops, ...).
pub const FALLOFF_OPS: &[&str] = &[
    "chamfer.edit.item",
    "curve.circle.item",
    "curve.diamond.item",
    "curve.ellipse.item",
    "curve.nsided.item",
    "curve.rectangle.item",
    "curve.star.item",
    // MSF-08: every deformer step (provisional until Jason's OK).
    "deform.bend.item",
    "deform.bezier.item",
    "deform.curveConstraint.item",
    "deform.lattice.item",
    "deform.magnet.item",
    "deform.morphInfluence.item",
    "deform.pushInfluence.item",
    "deform.rotate.item",
    "deform.spline.item",
    "deform.transform.item",
    "deform.twist.item",
    "deform.vortex.item",
    "deform.weightInfluence.item",
    "deform.wrap.item",
    "detriangulate.meshop.item",
    "edge.bevel.item",
    "edge.bridge.item",
    "edge.chamfer.item",
    "edge.extrude.item",
    "edge.relax.item",
    "edge.slide.item",
    "meshcleanup.tool.item",
    "pmodel.edge.subdivide",
    "poly.bevel.item",
    "poly.extrude.item",
    "poly.julienne.item",
    "poly.knife.item",
    "poly.loopSlice.item",
    "poly.reduct.item",
    "poly.smshift.item",
    "poly.spikey.item",
    "poly.unsubdiv.item",
    "prim.capsule.item",
    "prim.cone.item",
    "prim.cube.item",
    "prim.cylinder.item",
    "prim.ellipsoid.item",
    "prim.sphere.item",
    "prim.text.item",
    "prim.toroid.item",
    "setvmap.rgb.item",
    "setvmap.seam.item",
    "setvmap.subd.item",
    "setvmap.vnorm.item",
    "setvmap.weight.item",
    "subdivide.tool.item",
    "symmetrize.meshop.item",
    // TypeOp: the effector and Text Modifier take the falloff as their
    // activation, letter by letter.
    "typeop.modifier.item",
    "typeop.richtext.item",
    "uv.create.item",
    "uv.pelt.item",
    "uv.relax.item",
    "uv.unwrap.item",
    "vert.bevel.item",
    "vert.extrude.item",
    "vert.merge.item",
    "vert.split.meshop.item",
    "xfrm.jitter.item",
    "xfrm.push.item",
];

/// The kinds of input slot an op type can declare (MSF-06), each taking
/// one kind of item. Selection and Sources are the inputs ops already
/// have; Falloffs is this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    Falloffs,
}
impl SlotKind {
    /// The slot's row label in the Mesh Stack list.
    pub fn label(self) -> &'static str {
        match self {
            Self::Falloffs => "Falloffs",
        }
    }
    /// Whether `item` may go in this slot: the one check per slot kind.
    pub fn accepts(self, item: &Item) -> bool {
        match self {
            Self::Falloffs => item.is_falloff(),
        }
    }
}

/// Does an op of `type_id` have a Falloffs slot (its type's
/// [`crate::meshop_types::OpDef::takes_falloffs`])?
pub fn takes_falloff(type_id: &str) -> bool {
    crate::meshop_types::op_def(type_id).is_some_and(|d| d.takes_falloffs())
}

/// The primitives that build their shape with the falloff (their Falloff
/// Scale, Offset and Twist rows), and the ops whose kernels weigh their
/// own moves (`OpContext::point_weights`): these aren't weighed after
/// they run.
const SHAPED: &[&str] = &[
    "poly.bevel.item",
    "poly.smshift.item",
    "prim.capsule.item",
    "prim.cone.item",
    "prim.cube.item",
    "prim.cylinder.item",
    "prim.ellipsoid.item",
    "prim.sphere.item",
    "prim.toroid.item",
    "typeop.modifier.item",
    "typeop.richtext.item",
];

/// How a falloff in a Tool Chain combines with the weight of those before
/// it (MSF-22, Operandi's own). The first falloff's Blend is unused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FalloffBlend {
    #[default]
    Add,
    Subtract,
    Multiply,
    Min,
    Max,
}
impl FalloffBlend {
    pub fn is_add(&self) -> bool {
        *self == Self::Add
    }
    /// `so_far` combined with `w`, clamped to 0..1.
    pub fn apply(self, so_far: f64, w: f64) -> f64 {
        match self {
            Self::Add => so_far + w,
            Self::Subtract => so_far - w,
            Self::Multiply => so_far * w,
            Self::Min => so_far.min(w),
            Self::Max => so_far.max(w),
        }
        .clamp(0., 1.)
    }
}

/// One link in an op's Tool Chain (`MeshOp::falloffs`): a falloff
/// item, and how it blends with the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainLink {
    pub falloff: u64,
    #[serde(default, skip_serializing_if = "FalloffBlend::is_add")]
    pub blend: FalloffBlend,
}
impl ChainLink {
    pub fn new(falloff: u64) -> Self {
        Self {
            falloff,
            blend: FalloffBlend::Add,
        }
    }
}

/// One falloff's weight function.
type Weight<'a> = Box<dyn Fn(DVec3) -> f64 + 'a>;

/// One linked falloff as an op reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainFalloff {
    pub item: u64,
    pub blend: FalloffBlend,
    pub layers: ShapeWeights,
    /// The reading mesh's own space → the falloff item's own space.
    pub to_falloff: DMat4,
}

/// An op's Tool Chain, resolved: the falloffs that shape it, in order.
/// Equal chains let a cached result stand (MO-03).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolChain {
    pub falloffs: Vec<ChainFalloff>,
    /// Linked ids that name no falloff item (a file or script can leave
    /// them; deleting a falloff drops its links).
    pub missing: usize,
}
impl ToolChain {
    pub fn is_empty(&self) -> bool {
        self.falloffs.is_empty()
    }
    /// The chain's weight at a point of the mesh's own space: the first
    /// falloff's weight, then each later one blended in (MSF-22), clamped
    /// to 0..1. 0 everywhere with no falloff.
    pub fn weigher(&self) -> impl Fn(DVec3) -> f64 + '_ {
        let each: Vec<(DMat4, FalloffBlend, Weight<'_>)> = self
            .falloffs
            .iter()
            .map(|f| {
                let w: Weight<'_> = Box::new(f.layers.weigher(DMat4::IDENTITY));
                (f.to_falloff, f.blend, w)
            })
            .collect();
        move |p| {
            each.iter()
                .enumerate()
                .fold(0., |so_far, (i, (m, blend, w))| {
                    let here = w(m.transform_point3(p));
                    if i == 0 {
                        here.clamp(0., 1.)
                    } else {
                        blend.apply(so_far, here)
                    }
                })
        }
    }
    /// Checks every falloff's layers.
    pub fn validate(&self) -> Result<()> {
        self.falloffs.iter().try_for_each(|f| f.layers.validate())
    }
    /// Weighs an op's result: each point of `out` that `input` had moves
    /// only by the weight at its old place. `None` when it applied (or
    /// the op shapes itself), else why the op's result isn't shaped.
    pub fn weigh(&self, type_id: &str, input: &Mesh, out: &mut Mesh) -> Option<&'static str> {
        if self.is_empty() || SHAPED.contains(&type_id) || !takes_falloff(type_id) {
            return None;
        }
        // MSF-07: UV and vertex map steps have the slot, but what they
        // write isn't weighed yet.
        if type_id.starts_with("uv.") || type_id.starts_with("setvmap.") {
            return Some("Not shaped by falloffs yet: its Falloffs don't weigh UVs or vertex maps");
        }
        if out.vertices.len() != input.vertices.len() {
            return Some(
                "Not shaped by falloffs yet: its Falloffs shape operations that move points, \
                 and this one adds or removes points",
            );
        }
        let weight = self.weigher();
        for (p, &was) in out.vertices.iter_mut().zip(input.vertices.iter()) {
            if *p != was {
                *p = was + (*p - was) * weight(was);
            }
        }
        None
    }
}

/// `links` resolved for the mesh item `reading` in `scene`: the falloff
/// items they name, each with the map from the mesh's space to its own.
pub fn resolve(scene: &Scene, reading: u64, links: &[ChainLink]) -> ToolChain {
    let mut out = ToolChain::default();
    if links.is_empty() {
        return out;
    }
    let mesh_world = scene.world_matrix(reading).unwrap_or(DMat4::IDENTITY);
    for link in links {
        let id = link.falloff;
        let Some(f) = scene.item(id).and_then(|i| i.falloff.as_deref()) else {
            out.missing += 1;
            continue;
        };
        let Ok(world) = scene.world_matrix(id) else {
            out.missing += 1;
            continue;
        };
        if world.determinant().abs() < 1e-18 {
            // A falloff scaled to nothing weighs nothing.
            continue;
        }
        out.falloffs.push(ChainFalloff {
            item: id,
            blend: link.blend,
            layers: f.layers.clone(),
            to_falloff: world.inverse() * mesh_world,
        });
    }
    out
}

impl Item {
    /// A falloff item (`Item::falloff`).
    pub fn is_falloff(&self) -> bool {
        self.falloff.is_some()
    }
}

impl Scene {
    /// Adds a falloff item named after its kind ("Linear Falloff"), placed
    /// where mesh item `mesh` is (same parent and transform), so `layers`
    /// read in that mesh's own space. Returns its id.
    pub fn add_falloff_item(&mut self, mesh: Option<u64>, layers: ShapeWeights) -> Result<u64> {
        layers.validate()?;
        if self.next_id >= u64::MAX - 1 || self.items.len() >= crate::MAX_SCENE_ITEMS {
            return Err("Scene item/identity budget exhausted".into());
        }
        let (transform, parent) = mesh
            .and_then(|m| self.item(m))
            .map(|m| (m.transform.clone(), m.parent))
            .unwrap_or_default();
        let name = self.free_name(&format!("{} Falloff", layers.first.label()));
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Item {
            id,
            name,
            visible: true,
            transform,
            mesh: Mesh::default().into(),
            parent,
            source_id: None,
            source_display_name: None,
            subdivision: None,
            backdrop: None,
            camera: None,
            light: None,
            texture: None,
            locator: None,
            splats: None,
            volume: None,
            environment: None,
            common: Default::default(),
            elements: Default::default(),
            hides_children: false,
            mesh_stack: None,
            kit: None,
            instance_of: None,
            replicator: None,
            falloff: Some(Box::new(FalloffItem { layers })),
            multires: None,
        });
        Ok(id)
    }

    /// MSF-23: the Tool Chain links to items that are gone are dropped.
    pub(crate) fn drop_falloff_links(&mut self) {
        let falloffs: std::collections::BTreeSet<u64> = self
            .items
            .iter()
            .filter(|i| i.is_falloff())
            .map(|i| i.id)
            .collect();
        for item in &mut self.items {
            for op in item.mesh_stack.iter_mut().flat_map(|s| &mut s.ops) {
                op.falloffs.retain(|l| falloffs.contains(&l.falloff));
            }
        }
    }

    /// The ops (as mesh item, op) whose Tool Chain links falloff `id`.
    pub fn falloff_users(&self, id: u64) -> Vec<OpRef> {
        self.items
            .iter()
            .flat_map(|i| {
                i.mesh_stack
                    .iter()
                    .flat_map(|s| &s.ops)
                    .filter(|op| op.falloffs.iter().any(|l| l.falloff == id))
                    .map(move |op| OpRef {
                        item: i.id,
                        op: op.id,
                    })
            })
            .collect()
    }
}

/// Opening a scene saved with Falloff steps (MOQ-67, retired): each
/// enabled step with layers becomes a falloff item, linked into the Tool
/// Chain of every step above it that takes one, up to the next Falloff
/// step (a step with no layers ended the one below). Then the steps go.
pub(crate) fn retire_falloff_steps(scene: &mut Scene) -> Result<()> {
    let holders: Vec<u64> = scene
        .items
        .iter()
        .filter(|i| {
            i.mesh_stack
                .as_ref()
                .is_some_and(|s| s.ops.iter().any(|o| o.kind.type_id() == FALLOFF_ID))
        })
        .map(|i| i.id)
        .collect();
    for id in holders {
        let ops = scene
            .item(id)
            .and_then(|i| i.mesh_stack.clone())
            .expect("listed")
            .ops;
        let mut current: Option<u64> = None;
        let mut kept: Vec<MeshOp> = Vec::with_capacity(ops.len());
        for mut op in ops {
            if op.kind.type_id() == FALLOFF_ID {
                if !op.enabled {
                    continue;
                }
                let layers = match &op.kind {
                    OpKind::Op { values, .. } => {
                        serde_json::from_value::<crate::meshop_tool_pipe::FalloffOp>(values.clone())
                            .ok()
                            .and_then(|f| f.falloff)
                            .filter(|w| w.validate().is_ok())
                    }
                    OpKind::Placeholder { .. } => None,
                };
                current = match layers {
                    Some(l) => Some(scene.add_falloff_item(Some(id), l)?),
                    None => None,
                };
                continue;
            }
            if let Some(f) = current
                && takes_falloff(op.kind.type_id())
            {
                // One falloff per op (MSF-22): the step below wins.
                op.falloffs = vec![ChainLink::new(f)];
            }
            kept.push(op);
        }
        if let Some(stack) = scene.item_mut(id).and_then(|i| i.mesh_stack.as_mut()) {
            stack.ops = kept;
        }
    }
    Ok(())
}

/// One change to the falloffs (Mesh Stack Tool Chain rows, scripts).
#[derive(Clone, Debug, PartialEq)]
pub enum FalloffEdit {
    /// A new falloff item of `kind`, fitted to the op, as its falloff
    /// (one per op for now, MSF-22: it replaces the one there).
    Add { op: OpRef, kind: FalloffKind },
    /// An existing falloff item as the op's falloff (replacing the one
    /// there; one falloff can feed several ops, MSF-21).
    Link { op: OpRef, falloff: u64 },
    /// Out of the op's Tool Chain; the falloff item stays (MSF-23).
    Unlink { op: OpRef, falloff: u64 },
    /// A falloff item's layers.
    Set { falloff: u64, layers: ShapeWeights },
}

impl Editor {
    /// The Tool Chain of `r`, for editing; refuses ops without one.
    fn chain_mut(&mut self, r: OpRef) -> Result<&mut Vec<ChainLink>> {
        let op = self
            .scene
            .item_mut(r.item)
            // Meshes and Gaussian Splats items (splat_stack.rs) have stacks.
            .filter(|i| i.takes_mesh_stack())
            .and_then(|i| i.mesh_stack.as_mut())
            .and_then(|s| s.ops.iter_mut().find(|o| o.id == r.op))
            .ok_or("That mesh operation doesn't exist")?;
        if !takes_falloff(op.kind.type_id()) {
            return Err(format!("{} has no Falloffs input", op.kind.label()));
        }
        Ok(&mut op.falloffs)
    }

    pub(crate) fn meshop_falloff(&mut self, edit: FalloffEdit) -> Result<()> {
        self.require_idle()?;
        let before = self.scene.clone();
        let label = match edit {
            FalloffEdit::Add { op, kind } => {
                // Checked before the item is made.
                self.chain_mut(op)?;
                let values = self
                    .scene
                    .item(op.item)
                    .and_then(|i| i.mesh_stack.as_ref())
                    .and_then(|s| s.index_of(op.op).map(|n| s.ops[n].kind.values()))
                    .unwrap_or_default();
                let layers = ShapeWeights::new(kind.fitted(&values), Vec::new())?;
                let id = self.scene.add_falloff_item(Some(op.item), layers)?;
                *self.chain_mut(op)? = vec![ChainLink::new(id)];
                format!("Add {} Falloff", kind.label())
            }
            FalloffEdit::Link { op, falloff } => {
                if !self
                    .scene
                    .item(falloff)
                    .is_some_and(|i| SlotKind::Falloffs.accepts(i))
                {
                    return Err(
                        "That item isn't a falloff: the Falloffs slot takes falloffs only".into(),
                    );
                }
                let chain = self.chain_mut(op)?;
                let next = vec![ChainLink::new(falloff)];
                if *chain == next {
                    return Ok(());
                }
                *chain = next;
                "Link Falloff".into()
            }
            FalloffEdit::Unlink { op, falloff } => {
                let chain = self.chain_mut(op)?;
                if !chain.iter().any(|l| l.falloff == falloff) {
                    return Err("That falloff isn't in this operation's Falloffs".into());
                }
                chain.retain(|l| l.falloff != falloff);
                "Remove Falloff".into()
            }
            FalloffEdit::Set { falloff, layers } => {
                layers.validate()?;
                let item = self
                    .scene
                    .item_mut(falloff)
                    .filter(|i| i.is_falloff())
                    .ok_or("That item isn't a falloff")?;
                let f = item.falloff.as_mut().expect("checked");
                if f.layers == layers {
                    return Ok(());
                }
                f.layers = layers;
                format!("{} Values", item.name)
            }
        };
        self.record(label, before);
        Ok(())
    }
}
