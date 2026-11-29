//! Auto Rig animation controllers, ACS3 port phase 2 step 1: the FK
//! controllers of the ACS3 Biped. Build Skeleton makes one controller for
//! each limb, spine, neck, head, jaw, eyeball and finger joint, in a
//! hierarchy that follows the joints; each joint follows its controller
//! (a Transform constraint holding the rest offset). The Animate context
//! shows the controllers in place of the joints.
//!
//! Adapted from Auto Character System 3 by Lukasz Pazera
//! (github.com/lukpazera/AutoCharacterSystem at 6805cdf6), Copyright (c)
//! 2024 Lukasz Pazera, MIT licence: LICENSES/MIT-AutoCharacterSystem.txt
//! (also in NOTICE). What comes from where:
//!
//! - Which joints have an FK controller, the controllers' names, their
//!   parent chain and their shapes (`isShape`: circle, box, sphere ...):
//!   the `(Ctrl)` items of the Biped preset (`Presets/Rigs/Biped.lxp`),
//!   named in ACS's Standard scheme (`rs/naming_schemes/standard.py`).
//! - The Root controller sits on the ground under the character, as the
//!   preset's `Root_Main (Ctrl)` does.
//!
//! PROVISIONAL (ACSF-Q08 in docs/SPECIFICATION_QUESTIONS.md): shape sizes
//! are ours (fractions of the reference size); ACS3's spine is driven by
//! Upper and Lower controllers through a spline, not an FK chain, and its
//! shoulders aim at a target; here both are plain FK until the IK and
//! spline steps. IK, stretch, panel and switcher controllers come later.
use crate::character_rig::{CharacterRig, Part, Side, add_locator, world_pos};
use crate::locator::LocatorKind;
use crate::rig::{Piece, clean};
use crate::scene::Scene;
use crate::{Result, acs3_biped};
use glam::{DMat4, DVec3};

/// The Controllers group under the rig root.
pub const CONTROLLERS_GROUP: &str = "Controllers";

/// A controller's drawn shape (ACS `isShape`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A ring around the bone (its local Z), `size.x` the radius.
    Circle,
    /// A box `size` across, centred `offset` along the bone.
    Box,
    /// A wire sphere, `size.x` the radius.
    Sphere,
}

/// How one controller is drawn: shape, size and offset in the
/// controller's own axes, as fractions of the rig's reference size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub shape: Shape,
    pub size: DVec3,
    pub offset: DVec3,
}

const fn circle(r: f64) -> Look {
    Look {
        shape: Shape::Circle,
        size: DVec3::new(r, r, r),
        offset: DVec3::ZERO,
    }
}

const fn cube(x: f64, y: f64, z: f64, along: f64) -> Look {
    Look {
        shape: Shape::Box,
        size: DVec3::new(x, y, z),
        offset: DVec3::new(0., 0., along),
    }
}

const fn sphere(r: f64) -> Look {
    Look {
        shape: Shape::Sphere,
        size: DVec3::new(r, r, r),
        offset: DVec3::ZERO,
    }
}

/// One planned controller: the joint role it drives (also its own role),
/// its name, its parent controller and its look.
#[derive(Clone, Debug, PartialEq)]
pub struct ControllerPlan {
    pub role: String,
    pub name: String,
    pub parent: Option<String>,
    pub look: Look,
    /// On the ground under the rig root, square to the root (the Root
    /// controller); otherwise at its joint, turned like it.
    pub ground: bool,
}

fn role(module: &str, side: Side, piece: &str) -> String {
    format!("{module}.{}.{piece}", side.token())
}

/// `Left.Arm_Forearm (Ctrl)`: ACS's Standard name for a controller.
fn ctrl_name(side: Side, module: &str, piece: &str) -> String {
    let side = match side {
        Side::Left => "Left.",
        Side::Right => "Right.",
        Side::Centre => "",
    };
    format!("{side}{module}_{piece} (Ctrl)")
}

/// The rig's FK controllers for its options, parents first; only joints
/// the rig has get one.
pub fn plan(rig: &CharacterRig) -> Vec<ControllerPlan> {
    let o = &rig.options;
    let mut out = Vec::new();
    let mut push = |role: String, name: String, parent: Option<&str>, look: Look| -> String {
        out.push(ControllerPlan {
            role: role.clone(),
            name,
            parent: parent.map(str::to_string),
            look,
            ground: false,
        });
        role
    };
    let c = Side::Centre;
    let root = push(
        role("root", c, "main"),
        ctrl_name(c, "Root", "Main"),
        None,
        cube(0.2, 0.008, 0.165, 0.),
    );
    let hips = push(
        role("spine", c, "root"),
        ctrl_name(c, "Spine", "Hips"),
        Some(&root),
        circle(0.09),
    );
    let mut last = hips.clone();
    for i in 1..=o.spine {
        last = push(
            acs3_biped::vertebra_role(i),
            ctrl_name(c, "Spine", &format!("Vertebra{i}_Tweak")),
            Some(&last),
            circle(0.08),
        );
    }
    let chest = push(
        role("spine", c, "chest"),
        ctrl_name(c, "Spine", "Upper"),
        Some(&last),
        cube(0.19, 0.06, 0.14, 0.),
    );
    let mut last = chest.clone();
    for i in 1..=o.neck {
        last = push(
            role("neck", c, &format!("seg{i}")),
            ctrl_name(c, "Neck", &format!("Seg{i}")),
            Some(&last),
            circle(0.04),
        );
    }
    let head = push(
        role("head", c, "base"),
        ctrl_name(c, "Head", "FKMain"),
        Some(&last),
        cube(0.075, 0.075, 0.075, 0.03),
    );
    push(
        role("jaw", c, "main"),
        ctrl_name(c, "Jaw", "Main"),
        Some(&head),
        cube(0.03, 0.015, 0.015, 0.055),
    );
    for side in [Side::Left, Side::Right] {
        push(
            role("eyeball", side, "main"),
            ctrl_name(side, "Eyeball", "Main"),
            Some(&head),
            sphere(0.012),
        );
    }
    for side in [Side::Left, Side::Right] {
        let shoulder = push(
            role("shoulder", side, "base"),
            ctrl_name(side, "Shoulder", "Base"),
            Some(&chest),
            circle(0.035),
        );
        let arm = push(
            role("arm", side, "arm"),
            ctrl_name(side, "Arm", "Arm"),
            Some(&shoulder),
            circle(0.06),
        );
        let forearm = push(
            role("arm", side, "forearm"),
            ctrl_name(side, "Arm", "Forearm"),
            Some(&arm),
            circle(0.045),
        );
        let hand = push(
            role("arm", side, "hand"),
            ctrl_name(side, "Arm", "Hand"),
            Some(&forearm),
            cube(0.05, 0.015, 0.05, 0.025),
        );
        for (finger, title) in [
            ("thumb", "Thumb"),
            ("index", "Index"),
            ("middle", "Middle"),
            ("ring", "Ring"),
            ("pinky", "Pinky"),
        ] {
            let mut last = hand.clone();
            for (piece, seg) in [("seg1", "Seg1"), ("seg2", "Seg2"), ("seg3", "Seg3")] {
                last = push(
                    role(finger, side, piece),
                    ctrl_name(side, title, seg),
                    Some(&last),
                    circle(0.01),
                );
            }
        }
    }
    for side in [Side::Left, Side::Right] {
        let thigh = push(
            role("leg", side, "thigh"),
            ctrl_name(side, "Leg", "Thigh"),
            Some(&hips),
            circle(0.07),
        );
        let shin = push(
            role("leg", side, "shin"),
            ctrl_name(side, "Leg", "Shin"),
            Some(&thigh),
            circle(0.055),
        );
        let foot = push(
            role("leg", side, "foot"),
            ctrl_name(side, "Leg", "Foot"),
            Some(&shin),
            circle(0.045),
        );
        push(
            role("leg", side, "footToes"),
            ctrl_name(side, "Leg", "FootToes"),
            Some(&foot),
            circle(0.035),
        );
    }
    out[0].ground = true;
    out.retain(|p| rig.joint(&p.role).is_some());
    out
}

/// The look of the controller with `role` (None if the template has no
/// such controller).
pub fn look(rig: &CharacterRig, role: &str) -> Option<Look> {
    plan(rig)
        .into_iter()
        .find(|p| p.role == role)
        .map(|p| p.look)
}

/// Makes the rig's controllers, or moves the existing ones onto the
/// joints (keeping their ids and keys): each at its joint (the Root on
/// the ground), and each joint following its controller by a Transform
/// constraint that holds the rest offset. Controllers no longer planned
/// are deleted. Run at the end of Build Skeleton, in Setup.
pub fn build(scene: &mut Scene, root: u64) -> Result<()> {
    let rig = scene.character_rig(root).ok_or("No such rig")?.clone();
    let plan = plan(&rig);
    let group = match rig.controllers_group.filter(|g| scene.item(*g).is_some()) {
        Some(g) => g,
        None => {
            let p = world_pos(scene, root);
            add_locator(scene, LocatorKind::Group, CONTROLLERS_GROUP, Some(root), p)?
        }
    };
    let root_world = scene.world_matrix(root)?;
    // Every joint's rest matrix before any controller moves.
    let rest: Vec<(String, u64, DMat4)> = plan
        .iter()
        .filter_map(|p| {
            let j = rig.joint(&p.role)?;
            Some((p.role.clone(), j, scene.world_matrix(j).ok()?))
        })
        .collect();
    let rest_of = |role: &str| rest.iter().find(|r| r.0 == role).map(|r| (r.1, r.2));
    let mut made: Vec<Part> = Vec::new();
    for p in &plan {
        let Some((joint, jw)) = rest_of(&p.role) else {
            continue;
        };
        let parent = match &p.parent {
            Some(r) => made.iter().find(|q| &q.role == r).map(|q| q.item),
            None => Some(group),
        };
        let world = if p.ground {
            let (_, q, t) = root_world.to_scale_rotation_translation();
            DMat4::from_rotation_translation(q, t)
        } else {
            let (_, q, t) = jw.to_scale_rotation_translation();
            DMat4::from_rotation_translation(q, t)
        };
        let id = match rig
            .controller(&p.role)
            .filter(|id| scene.item(*id).is_some())
        {
            Some(id) => {
                if scene.item(id).and_then(|i| i.parent) != parent {
                    scene.set_parent(id, parent, true)?;
                }
                id
            }
            None => add_locator(
                scene,
                LocatorKind::Controller,
                &p.name,
                parent,
                world.w_axis.truncate(),
            )?,
        };
        set_world(scene, id, world)?;
        if let Some(item) = scene.item_mut(id)
            && item.name != p.name
        {
            item.name = p.name.clone();
        }
        made.push(Part {
            role: p.role.clone(),
            item: id,
        });
        follow(scene, joint, id, world.inverse() * jw)?;
    }
    // Controllers the plan no longer has (fewer vertebrae, say).
    let stale: Vec<u64> = rig
        .controllers
        .iter()
        .filter(|p| !made.iter().any(|m| m.role == p.role))
        .map(|p| p.item)
        .filter(|id| scene.item(*id).is_some())
        .collect();
    if !stale.is_empty() {
        scene.delete_items(&stale, crate::item_delete::ChildrenOnDelete::MoveToRoot)?;
    }
    let c = scene.character_rig_mut(root).expect("checked");
    c.controllers = made;
    c.controllers_group = Some(group);
    Ok(())
}

/// Gives item `id` world matrix `world` (rotation and place; unit scale).
fn set_world(scene: &mut Scene, id: u64, world: DMat4) -> Result<()> {
    let parent = scene
        .item(id)
        .and_then(|i| i.parent)
        .and_then(|p| scene.world_matrix(p).ok())
        .unwrap_or(DMat4::IDENTITY);
    let (_, q, t) = (parent.inverse() * world).to_scale_rotation_translation();
    let item = scene.item_mut(id).ok_or_else(|| format!("No item {id}"))?;
    item.transform.translation = t.map(clean);
    item.transform.rotation = item.transform.angles_for(q.normalize()).map(clean);
    item.transform.scale = DVec3::ONE;
    Ok(())
}

/// Makes joint `joint` follow controller `ctrl` with rest offset `offset`
/// (the joint's matrix in the controller's space): its Transform
/// constraint is made, or retargeted and given the new offset.
fn follow(scene: &mut Scene, joint: u64, ctrl: u64, offset: DMat4) -> Result<()> {
    let pieces = &mut scene.animation.rig.pieces;
    if let Some(p) = pieces
        .iter_mut()
        .find(|p| p.item == joint && p.kind == "transform" && p.targets == [ctrl])
    {
        p.set_offset_matrix(offset);
        return Ok(());
    }
    if scene.next_id >= u64::MAX - 1 {
        return Err("Scene item/identity budget exhausted".into());
    }
    let id = scene.next_id;
    scene.next_id += 1;
    let mut piece = Piece::new(id, "transform", joint, vec![ctrl]);
    piece.set_offset_matrix(offset);
    scene.animation.rig.pieces.push(piece);
    Ok(())
}

/// The drawn lines of controller `id`'s shape (world space), or empty if
/// it isn't one of a rig's controllers.
pub fn shape_lines(scene: &Scene, id: u64) -> Vec<[DVec3; 2]> {
    let Some(rig) = scene.character_rig_of(id) else {
        return Vec::new();
    };
    let Some(role) = rig
        .controllers
        .iter()
        .find(|p| p.item == id)
        .map(|p| p.role.clone())
    else {
        return Vec::new();
    };
    let (Some(look), Ok(world)) = (look(rig, &role), scene.world_matrix(id)) else {
        return Vec::new();
    };
    lines(world, look, rig.reference_size)
}

/// `look` drawn at `world`, sized for reference size `size`.
pub fn lines(world: DMat4, look: Look, size: f64) -> Vec<[DVec3; 2]> {
    let s = look.size * size;
    let o = look.offset * size;
    let p = |v: DVec3| world.transform_point3(o + v);
    let ring = |a: DVec3, b: DVec3, r: f64| -> Vec<[DVec3; 2]> {
        const N: usize = 24;
        (0..N)
            .map(|i| {
                let t = |k: usize| std::f64::consts::TAU * k as f64 / N as f64;
                let at = |k: usize| (a * t(k).cos() + b * t(k).sin()) * r;
                [p(at(i)), p(at(i + 1))]
            })
            .collect()
    };
    match look.shape {
        Shape::Circle => ring(DVec3::X, DVec3::Y, s.x),
        Shape::Sphere => {
            let mut out = ring(DVec3::X, DVec3::Y, s.x);
            out.extend(ring(DVec3::Y, DVec3::Z, s.x));
            out.extend(ring(DVec3::Z, DVec3::X, s.x));
            out
        }
        Shape::Box => {
            let h = s / 2.;
            let corner = |i: usize| {
                DVec3::new(
                    if i & 1 == 0 { -h.x } else { h.x },
                    if i & 2 == 0 { -h.y } else { h.y },
                    if i & 4 == 0 { -h.z } else { h.z },
                )
            };
            let mut out = Vec::new();
            for a in 0..8usize {
                for bit in [1, 2, 4] {
                    if a & bit == 0 {
                        out.push([p(corner(a)), p(corner(a | bit))]);
                    }
                }
            }
            out
        }
    }
}
