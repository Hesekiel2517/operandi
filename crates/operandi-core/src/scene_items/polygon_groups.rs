//! Polygon groups kept in an item tag (kit API 2): a bridge from a CAD
//! program writes which CAD face each polygon came from, and these
//! commands work with whole faces:
//!
//! - `operandi.groups.select tag:<T>`: the polygon selection grows to the
//!   whole groups it touches;
//! - `operandi.groups.borders tag:<T>`: the edges between groups are
//!   selected (the CAD borders);
//! - `operandi.groups.parts tag:<T> [prefix:]`: each group becomes a Part
//!   tag (`Face 12`);
//! - `operandi.groups.sets tag:<T> [prefix:]`: each group becomes a
//!   polygon selection set.
//!
//! The tag holds runs in polygon order, `group:count` separated by spaces
//! (`0:6 1:2 0:1`), as [`encode`] writes them. It is only right while the
//! polygons are the ones it was written for: a mesh with another polygon
//! count is refused.
use crate::{Command, Editor, Mode};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

type Args = Map<String, Value>;
type Out = Result<Option<Command>, String>;

/// The most polygon selection sets a mesh may have (mesh_attributes.rs).
const MAX_SETS: usize = 1024;

/// `groups` (one per polygon) as tag text.
pub fn encode(groups: &[u32]) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < groups.len() {
        let g = groups[at];
        let run = groups[at..].iter().take_while(|&&x| x == g).count();
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&format!("{g}:{run}"));
        at += run;
    }
    out
}

/// Tag text back as one group per polygon.
pub fn decode(text: &str) -> Result<Vec<u32>, String> {
    let mut groups = Vec::new();
    for run in text.split_whitespace() {
        let (g, n) = run
            .split_once(':')
            .ok_or(format!("\"{run}\" isn't group:count"))?;
        let g: u32 = g
            .parse()
            .map_err(|_| format!("\"{run}\" isn't group:count"))?;
        let n: usize = n
            .parse()
            .map_err(|_| format!("\"{run}\" isn't group:count"))?;
        if groups.len() + n > 50_000_000 {
            return Err("Too many polygons in the group tag".into());
        }
        groups.extend(std::iter::repeat_n(g, n));
    }
    Ok(groups)
}

/// The mesh item the command works on (`item:`, else the active item)
/// and its polygon groups, checked against its polygons.
fn target(e: &Editor, a: &Args) -> Result<(u64, Vec<u32>), String> {
    let tag = a
        .get("tag")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or("Give tag: the item tag that holds the polygon groups")?;
    let id = match a.get("item") {
        Some(v) => v
            .as_u64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
            .ok_or("item: is an item id")?,
        None => e.scene.selection.item.ok_or("Select a mesh item")?,
    };
    let item = e.scene.item(id).ok_or(format!("No item {id}"))?;
    if !item.is_mesh() {
        return Err(format!("{} isn't a mesh", item.name));
    }
    let text = item
        .common
        .extras
        .tags
        .iter()
        .find(|t| t.kind == tag)
        .map(|t| t.value.as_str())
        .ok_or(format!("{} has no {tag} tag (no face groups)", item.name))?;
    let groups = decode(text)?;
    if groups.len() != item.mesh.faces.len() {
        return Err(format!(
            "{} has changed since its face groups were written ({} polygons, the tag says {}): refresh it",
            item.name,
            item.mesh.faces.len(),
            groups.len()
        ));
    }
    Ok((id, groups))
}

fn prefix(a: &Args) -> String {
    a.get("prefix")
        .and_then(Value::as_str)
        .unwrap_or("Face ")
        .to_owned()
}

/// The handler behind the `operandi.groups.*` entries.
pub fn run(e: &mut Editor, name: &str, a: &Args) -> Out {
    let (id, groups) = target(e, a)?;
    match name {
        "operandi.groups.select" => {
            let selected: Vec<u32> = if e.scene.selection.item == Some(id) {
                e.scene.selection.faces.clone()
            } else {
                Vec::new()
            };
            if selected.is_empty() {
                return Err("Select a polygon of each CAD face to select".into());
            }
            let wanted: BTreeSet<u32> = selected
                .iter()
                .filter_map(|&f| groups.get(f as usize).copied())
                .collect();
            let faces: Vec<u32> = (0..groups.len() as u32)
                .filter(|&f| wanted.contains(&groups[f as usize]))
                .collect();
            e.anim_step("Select Faces", |e| {
                let s = &mut e.scene.selection;
                s.item = Some(id);
                s.mode = Mode::Polygon;
                s.faces = faces;
                Ok(true)
            })?;
        }
        "operandi.groups.borders" => {
            let mesh = &e.scene.item(id).expect("checked").mesh;
            // Each edge's polygons' groups: a border has two.
            let mut sides: BTreeMap<(u32, u32), BTreeSet<u32>> = BTreeMap::new();
            for (f, face) in mesh.faces.iter().enumerate() {
                let n = face.vertices.len();
                for k in 0..n {
                    let (p, q) = (face.vertices[k], face.vertices[(k + 1) % n]);
                    sides
                        .entry((p.min(q), p.max(q)))
                        .or_default()
                        .insert(groups[f]);
                }
            }
            let edges: Vec<(u32, u32)> = sides
                .into_iter()
                .filter(|(_, g)| g.len() > 1)
                .map(|(edge, _)| edge)
                .collect();
            if edges.is_empty() {
                return Err("The mesh is one CAD face: it has no borders".into());
            }
            e.anim_step("Select CAD Borders", |e| {
                let s = &mut e.scene.selection;
                s.item = Some(id);
                s.mode = Mode::Edge;
                s.edges = edges;
                Ok(true)
            })?;
        }
        "operandi.groups.parts" => {
            let prefix = prefix(a);
            e.anim_step("Tag Parts", |e| {
                let item = e.scene.item_mut(id).expect("checked");
                let mut mesh = item.mesh.to_owned_value();
                let mut faces = mesh.faces.to_owned_value();
                for (face, g) in faces.iter_mut().zip(&groups) {
                    face.part = Some(format!("{prefix}{g}"));
                }
                mesh.faces = crate::Shared::new(faces);
                item.mesh = crate::MeshSlot::from(mesh);
                Ok(true)
            })?;
        }
        "operandi.groups.sets" => {
            let prefix = prefix(a);
            let mut sets: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
            for (f, &g) in groups.iter().enumerate() {
                sets.entry(g).or_default().insert(f as u32);
            }
            e.anim_step("Make Selection Sets", |e| {
                let item = e.scene.item_mut(id).expect("checked");
                let mut mesh = item.mesh.to_owned_value();
                let mut attributes = mesh.attributes.to_owned_value();
                let others = attributes
                    .polygon_sets
                    .keys()
                    .filter(|k| !k.starts_with(&prefix))
                    .count();
                if others + sets.len() > MAX_SETS {
                    return Err(format!(
                        "{} CAD faces are more selection sets than a mesh can hold ({MAX_SETS})",
                        sets.len()
                    ));
                }
                attributes
                    .polygon_sets
                    .retain(|k, _| !k.starts_with(&prefix));
                for (g, faces) in sets {
                    attributes
                        .polygon_sets
                        .insert(format!("{prefix}{g}"), faces);
                }
                mesh.attributes = crate::Shared::new(attributes);
                item.mesh = crate::MeshSlot::from(mesh);
                Ok(true)
            })?;
        }
        other => return Err(format!("{other} isn't a groups command")),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_survive_their_tag_text() {
        let groups = [0, 0, 0, 1, 1, 0, 7];
        assert_eq!(encode(&groups), "0:3 1:2 0:1 7:1");
        assert_eq!(decode(&encode(&groups)).unwrap(), groups);
        assert_eq!(decode("").unwrap(), Vec::<u32>::new());
        assert!(decode("3").is_err());
    }
}
