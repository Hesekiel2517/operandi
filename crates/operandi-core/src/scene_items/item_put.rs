//! Many items written as one edit (kit API 2): bridges such as the
//! Plasticity Link bring a whole file in at once. Each command records an
//! undo step and checks the scene, so creating, naming, parenting,
//! tagging and filling a few hundred meshes one command at a time costs
//! time that grows with the square of the scene; [`Editor::put_items`]
//! makes all of it one undo step and one check.
//!
//! Python's `operandi.put_items` comes here.
use crate::script_mesh::MeshData;
use crate::{Editor, Face, Mesh, MeshSlot, Result};
use glam::DVec3;

/// What [`ItemPut::kind`] makes when [`ItemPut::item`] is `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PutKind {
    #[default]
    Mesh,
    Group,
}

/// Where an item goes in the hierarchy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PutParent {
    /// At the top.
    Root,
    /// Under an item that exists.
    Item(u64),
    /// Under the item written by entry `n` of the same call.
    Entry(usize),
}

/// One item to create or change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemPut {
    /// The item to change; `None` makes a new one of `kind`.
    pub item: Option<u64>,
    pub kind: PutKind,
    pub name: Option<String>,
    /// `None` leaves it where it is (a new item: at the top).
    pub parent: Option<PutParent>,
    /// A mesh item's points and polygons (a new mesh: replaces it).
    pub mesh: Option<MeshData>,
    /// Per polygon corner, the shading normal: written as the mesh's
    /// vertex normal map (with `mesh`).
    pub normals: Option<Vec<Vec<[f64; 3]>>>,
    /// Hard edges (lower point first): the mesh's `HardEdges` edge set,
    /// which Harden, Soften and normal recalculation use (with `mesh`).
    pub hard_edges: Option<std::collections::BTreeSet<(u32, u32)>>,
    /// The material tag of every polygon, created when new.
    pub material: Option<String>,
    /// Tags set (an empty value removes the tag).
    pub tags: Vec<(String, String)>,
    pub visible: Option<bool>,
    /// The item's position (its translation), e.g. a welded mesh's centre.
    pub position: Option<[f64; 3]>,
}

fn built_mesh(
    data: MeshData,
    material: &str,
    normals: Option<Vec<Vec<[f64; 3]>>>,
    hard_edges: Option<std::collections::BTreeSet<(u32, u32)>>,
) -> Result<Mesh> {
    let faces = data
        .polygons
        .into_iter()
        .map(|vertices| Face {
            vertices,
            uv: None,
            material: material.to_owned(),
            smooth: true,
            part: None,
            material_label: None,
        })
        .collect::<Vec<_>>();
    if let Some(rows) = &normals
        && (rows.len() != faces.len()
            || rows
                .iter()
                .zip(&faces)
                .any(|(r, f)| r.len() != f.vertices.len()))
    {
        return Err("normals need one row per polygon, one normal per corner".into());
    }
    let mut attributes = crate::MeshAttributes::default();
    if let Some(rows) = normals {
        let name = crate::vertex_normals::DEFAULT_MAP.to_owned();
        let rows = rows
            .into_iter()
            .map(|r| r.into_iter().map(|n| Some(DVec3::from_array(n))).collect())
            .collect();
        attributes.corner_normals.insert(name.clone(), rows);
        attributes.normal_map_order.push(name);
    }
    if let Some(hard) = hard_edges
        && !hard.is_empty()
    {
        attributes
            .edge_sets
            .insert(crate::vertex_normals::HARD_EDGES.to_owned(), hard);
    }
    let mesh = Mesh {
        vertices: data.points.into_iter().map(DVec3::from_array).collect(),
        faces: crate::Shared::new(faces),
        attributes: crate::Shared::new(attributes),
        ..Default::default()
    };
    mesh.validate()?;
    Ok(mesh)
}

/// [`ItemPut`]s with their meshes built and checked: the slow part, done
/// without the editor (a script's own thread), so the edit itself is
/// quick.
#[derive(Debug)]
pub struct PreparedPuts {
    puts: Vec<ItemPut>,
    meshes: Vec<Option<Mesh>>,
}

impl PreparedPuts {
    /// Checks `puts` and builds their meshes.
    pub fn new(mut puts: Vec<ItemPut>) -> Result<Self> {
        let mut meshes = Vec::with_capacity(puts.len());
        let count = puts.len();
        for (n, p) in puts.iter_mut().enumerate() {
            if let Some(PutParent::Entry(k)) = p.parent
                && k >= count
            {
                return Err(format!("Entry {n}: parent entry {k} isn't in the list"));
            }
            meshes.push(match p.mesh.take() {
                Some(d) => {
                    let tag = p
                        .material
                        .as_deref()
                        .unwrap_or(crate::material::DEFAULT_MATERIAL);
                    Some(
                        built_mesh(d, tag, p.normals.take(), p.hard_edges.take())
                            .map_err(|e| format!("Entry {n}: {e}"))?,
                    )
                }
                None => None,
            });
        }
        Ok(Self { puts, meshes })
    }
}

impl Editor {
    /// Creates and changes `puts` as one undo step named `label`; returns
    /// each entry's item id, in order. Any problem (a missing item, a bad
    /// mesh, a parent loop) refuses the whole call and leaves the scene as
    /// it was.
    pub fn put_items(&mut self, label: &str, puts: Vec<ItemPut>) -> Result<Vec<u64>> {
        self.put_prepared(label, PreparedPuts::new(puts)?)
    }

    /// [`Editor::put_items`] with the meshes already built.
    pub fn put_prepared(&mut self, label: &str, prepared: PreparedPuts) -> Result<Vec<u64>> {
        let PreparedPuts { puts, meshes } = prepared;
        if puts.is_empty() {
            return Ok(Vec::new());
        }
        let mut ids = Vec::with_capacity(puts.len());
        self.anim_step(label, |e| {
            // Items first, so entries can name later entries as parents.
            for (n, p) in puts.iter().enumerate() {
                let id = match p.item {
                    Some(id) => {
                        e.scene.item(id).ok_or(format!("Entry {n}: no item {id}"))?;
                        id
                    }
                    None => {
                        e.scene.next_id = e.scene.next_id.max(e.next_item_id);
                        let name = Some(p.name.clone().unwrap_or_else(|| "Item".into()));
                        match p.kind {
                            PutKind::Mesh => e.scene.new_mesh_named(name)?,
                            PutKind::Group => {
                                e.scene.add_group_locator_named(name)?;
                            }
                        }
                        e.next_item_id = e.scene.next_id;
                        e.scene.items.last().expect("just added").id
                    }
                };
                ids.push(id);
            }
            let mut materials = Vec::new();
            for ((p, mesh), &id) in puts.iter().zip(meshes).zip(&ids) {
                let parent = match p.parent {
                    None => None,
                    Some(PutParent::Root) => Some(None),
                    Some(PutParent::Item(pid)) => {
                        e.scene.item(pid).ok_or(format!("No parent item {pid}"))?;
                        Some(Some(pid))
                    }
                    Some(PutParent::Entry(k)) => Some(Some(ids[k])),
                };
                let item = e.scene.item_mut(id).expect("checked");
                if let Some(name) = &p.name {
                    item.name = name.clone();
                }
                if let Some(parent) = parent {
                    if parent == Some(id) {
                        return Err(format!("{} can't be its own parent", item.name));
                    }
                    item.parent = parent;
                }
                if let Some(v) = p.visible {
                    item.visible = v;
                }
                if let Some(at) = p.position {
                    if !at.iter().all(|c| c.is_finite()) {
                        return Err(format!("{}: the position isn't finite", item.name));
                    }
                    item.transform.translation = DVec3::from_array(at);
                }
                if let Some(mesh) = mesh {
                    if !item.is_mesh() {
                        return Err(format!("{} isn't a mesh", item.name));
                    }
                    item.mesh = MeshSlot::from(mesh);
                    if let Some(m) = &p.material
                        && !materials.contains(m)
                    {
                        materials.push(m.clone());
                    }
                }
                for (kind, value) in &p.tags {
                    let tags = &mut item.common.extras.tags;
                    if value.is_empty() {
                        tags.retain(|t| t.kind != *kind);
                    } else if let Some(t) = tags.iter_mut().find(|t| t.kind == *kind) {
                        t.value = value.clone();
                    } else {
                        tags.push(crate::item_extras::ItemTag {
                            kind: kind.clone(),
                            value: value.clone(),
                        });
                    }
                }
            }
            // The shader tree shows each material tag (ST-1).
            if !materials.is_empty() {
                e.scene.map_materials_into_default_tree()?;
                for key in &materials {
                    let shown = e.scene.material_or_default(key);
                    e.scene.shader_tree.ensure_material(key, &shown)?;
                }
            }
            let selected = e.scene.selection.item;
            if selected.is_some_and(|s| ids.contains(&s)) {
                let s = &mut e.scene.selection;
                s.vertices.clear();
                s.edges.clear();
                s.faces.clear();
            }
            Ok(true)
        })?;
        Ok(ids)
    }
}
