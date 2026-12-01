//! Reference items (USD roadmap step 4, #228): a file brought into the
//! scene as a link, not a copy.
//!
//! A Reference item is a Group Locator whose `Item::reference` names a
//! file. The scene file stores that path, never the file's contents, so a
//! referenced set or prop stays one copy on disk and shows its latest
//! version once reloaded. Paths are saved project-relative like every
//! other file path (project_paths.rs).
//!
//! The file's items are not document items. The evaluated scene
//! (`evaluate.rs`) adds them as children of the Reference item, with ids
//! from [`member_id`], for the viewport, renders and exports. They can't
//! be edited, picked one by one, or listed: a click on one selects the
//! Reference item (the app's `pick_reference_member`). Make Local turns
//! them into ordinary items, one undo step.
//!
//! Each file is read once and kept ([`content`]) until Reload drops it
//! ([`reload`]); [`changed_on_disk`] tells the app when the file on disk
//! is newer than what shows. A missing or unreadable file leaves the item
//! in place, showing nothing, and the scene still opens and saves.
//!
//! Provisional (#228): the referenced file's materials aren't merged into
//! the scene's shader tree, so its polygons use this scene's material of
//! the same name, else the default. Environments in the file are left
//! out (a scene has its own). Make Local brings the materials in.
use crate::preset::{Preset, PresetHeader, PresetKind};
use crate::{Item, Result, Scene};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

/// The undo step and menu entry for adding one.
pub const ADD_REFERENCE: &str = "Add Reference";
/// The undo step and button for Make Local.
pub const MAKE_LOCAL: &str = "Make Local";

/// What a Reference item links to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    /// The referenced file. Saved project-relative like other file paths.
    pub file: String,
}

/// Reference edits (`Command::Reference`), each one undo step.
#[derive(Clone, Debug, PartialEq)]
pub enum ReferenceEdit {
    /// Add a Reference item linking `file`, selected.
    Add { file: String },
    /// Turn `item`'s referenced contents into ordinary items under it; it
    /// stays as a plain Group Locator.
    MakeLocal { item: u64 },
}

// ------------------------------------------------------------ member ids

/// Evaluated members get ids from here up (below the Replicators' copies,
/// `replicator::copy_id`), out of the document's reach.
const MEMBER_BASE: u64 = 1 << 61;
/// Members per Reference item in the id space.
const MEMBER_BITS: u32 = 24;

/// The evaluated scene's id of item number `k` of `reference`'s file.
pub fn member_id(reference: u64, k: usize) -> u64 {
    MEMBER_BASE | (reference << MEMBER_BITS) | (k as u64 & ((1 << MEMBER_BITS) - 1))
}

/// The Reference item an evaluated member belongs to; `None` for a
/// document item (or a Replicator copy).
pub fn member_reference(id: u64) -> Option<u64> {
    (MEMBER_BASE..1 << 62)
        .contains(&id)
        .then_some((id & !MEMBER_BASE) >> MEMBER_BITS)
}

// ------------------------------------------------------------ file cache

struct Entry {
    /// The file's modification time when it was read.
    stamp: Option<SystemTime>,
    content: std::result::Result<Arc<Scene>, String>,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, Entry>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Entry>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Read `path` as a scene: an Operandi scene, or any file Import reads
/// (USD through the importer the app registers).
fn read(path: &Path) -> std::result::Result<Scene, String> {
    if !path.is_file() {
        return Err(format!("{} is missing", path.display()));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "opscene" {
        return crate::persistence::load(path).map_err(|e| e.to_string());
    }
    if crate::interchange::is_importable(path) {
        return crate::interchange::import(path)
            .map(|i| i.scene)
            .map_err(|e| e.to_string());
    }
    Err(format!(
        "{} isn't a file a Reference can link",
        path.display()
    ))
}

/// `file`'s contents, read the first time they're asked for and kept
/// until [`reload`]. An error (missing or unreadable file) is kept too,
/// so a missing file isn't looked for every frame.
pub fn content(file: &str) -> std::result::Result<Arc<Scene>, String> {
    let path = PathBuf::from(file);
    let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(entry) = cache.get(&path) {
        return entry.content.clone();
    }
    let stamp = modified(&path);
    let content = read(&path).map(Arc::new);
    cache.insert(
        path,
        Entry {
            stamp,
            content: content.clone(),
        },
    );
    content
}

/// Forget `file`'s contents, so the next [`content`] reads it again.
pub fn reload(file: &str) {
    cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(Path::new(file));
}

/// Whether `file` changed on disk (or appeared, or went) since it was
/// read. False for a file not read yet.
pub fn changed_on_disk(file: &str) -> bool {
    let path = Path::new(file);
    let cache = cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.get(path).is_some_and(|e| {
        let now = modified(path);
        now != e.stamp || (now.is_some() && e.content.is_err())
    })
}

/// The items of `content` a Reference shows: everything but environments
/// (a scene has its own) and texture items (shading, not shown).
fn shown(item: &Item) -> bool {
    item.environment.is_none() && !item.is_texture_item()
}

/// `scene` with each shown Reference item's file contents added under it
/// (ids from [`member_id`]); `None` when it has no Reference item.
/// References inside a referenced Operandi scene are followed a few
/// levels deep.
pub fn expand(scene: &Scene) -> Option<Scene> {
    expand_within(scene, 4)
}

fn expand_within(scene: &Scene, depth: u32) -> Option<Scene> {
    if depth == 0 || !scene.items.iter().any(|i| i.reference.is_some()) {
        return None;
    }
    let mut out = scene.clone();
    for item in scene.items.iter().filter(|i| i.reference.is_some()) {
        if !scene.shows(item) {
            continue;
        }
        let Some(Ok(content)) = item.reference.as_ref().map(|r| content(&r.file)) else {
            continue;
        };
        let nested = expand_within(&content, depth - 1);
        let content = nested.as_ref().unwrap_or(&content);
        let kept: Vec<&Item> = content.items.iter().filter(|i| shown(i)).collect();
        let ids: HashMap<u64, u64> = kept
            .iter()
            .enumerate()
            .map(|(k, i)| (i.id, member_id(item.id, k)))
            .collect();
        for member in kept {
            let mut m = member.clone();
            m.id = ids[&member.id];
            m.parent = Some(
                member
                    .parent
                    .and_then(|p| ids.get(&p).copied())
                    .unwrap_or(item.id),
            );
            m.instance_of = member.instance_of.and_then(|p| ids.get(&p).copied());
            m.reference = None;
            out.items.push(m);
        }
    }
    Some(out)
}

impl crate::Editor {
    /// `Command::Reference`.
    pub(crate) fn reference_edit(&mut self, edit: ReferenceEdit) -> Result<()> {
        self.require_idle()?;
        match edit {
            ReferenceEdit::Add { file } => self.add_reference(file),
            ReferenceEdit::MakeLocal { item } => self.make_reference_local(item),
        }
    }

    fn add_reference(&mut self, file: String) -> Result<()> {
        if file.trim().is_empty() {
            return Err("Choose a file to reference".into());
        }
        // A file that can't be read is refused now, not added as missing.
        reload(&file);
        content(&file)?;
        let name = Path::new(&file)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty());
        let before = self.scene.clone();
        let anchor = self.scene.selection.item;
        let render_camera = self.scene.render_camera();
        let name = name.map(|n| self.scene.free_name(&n));
        let id = self.scene.add_group_locator_named(name)?;
        if let Some(item) = self.scene.item_mut(id) {
            item.reference = Some(Box::new(Reference { file }));
        }
        self.scene.place_new_item(anchor, render_camera);
        self.scene.select_item(Some(id));
        self.next_item_id = self.next_item_id.max(self.scene.next_id);
        self.record(ADD_REFERENCE.into(), before);
        Ok(())
    }

    fn make_reference_local(&mut self, id: u64) -> Result<()> {
        let file = self
            .scene
            .item(id)
            .and_then(|i| i.reference.as_ref())
            .map(|r| r.file.clone())
            .ok_or("Select a Reference item to make local")?;
        let mut source = (*content(&file)?).clone();
        // Environments stay out, as when the file is referenced; their
        // children move up.
        let gone: HashMap<u64, Option<u64>> = source
            .items
            .iter()
            .filter(|i| i.environment.is_some())
            .map(|i| (i.id, i.parent))
            .collect();
        source.items.retain(|i| !gone.contains_key(&i.id));
        for i in &mut source.items {
            while let Some(p) = i.parent
                && let Some(&up) = gone.get(&p)
            {
                i.parent = up;
            }
        }
        let preset = Preset {
            header: PresetHeader {
                kind: PresetKind::Assembly,
                thumbnail: None,
                source: None,
            },
            scene: source,
        };
        let known: std::collections::HashSet<u64> = self.scene.items.iter().map(|i| i.id).collect();
        let mut candidate = self.preset_candidate(self.scene.clone(), preset, None)?;
        // What arrived at the top goes under the Reference item, keeping
        // where it showed (its transform was already relative to it).
        for item in candidate.items.iter_mut() {
            if !known.contains(&item.id) && item.parent.is_none() && !item.is_texture_item() {
                item.parent = Some(id);
            }
        }
        if let Some(item) = candidate.item_mut(id) {
            item.reference = None;
        }
        self.next_item_id = self.next_item_id.max(candidate.next_id);
        let before = std::mem::replace(&mut self.scene, candidate);
        self.record(MAKE_LOCAL.into(), before);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_ids_name_their_reference_and_stay_clear_of_copies() {
        let id = member_id(7, 3);
        assert_eq!(member_reference(id), Some(7));
        assert_eq!(member_reference(7), None);
        let copy = crate::replicator::copy_id(7, 3);
        assert_eq!(member_reference(copy), None);
        assert_eq!(crate::replicator::copy_replicator(id), None);
    }
}
