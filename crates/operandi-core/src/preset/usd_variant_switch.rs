//! Switching a USD variant (USD roadmap step 6, #230): the items standing
//! for a prim that has variant sets, and everything below it, are swapped
//! for what the file composes with another selection. One undo step.
//!
//! The app reads the file again with the new selections
//! (`operandi_usd::variants_live`) and hands the scene it imported to
//! [`Command::UsdVariant`](crate::Command::UsdVariant); this keeps only
//! the part at or below the prim, brings in the materials it needs the
//! way an Assembly preset does, and hangs it where the old items hung.
//!
//! - The item standing for the prim itself (when it has one) keeps its
//!   name, transform and visibility: the switch changes what is under it,
//!   not where it is.
//! - Items made in Operandi under the old items stay, moved to the top in
//!   place (Delete's "move children to the root").
//! - Every item from the file then holds the new selections
//!   (`UsdOrigin::selections`), saved with the scene (native v85).
use crate::Result;
use crate::Scene;
use crate::preset::{Preset, PresetHeader, PresetKind};
use crate::scene_items::item_delete::ChildrenOnDelete;
use crate::usd_origin::VariantSelections;
use std::collections::{BTreeSet, HashMap};

/// The undo step.
pub const SWITCH_VARIANT: &str = "Switch Variant";

/// A variant switch (`Command::UsdVariant`).
#[derive(Clone, Debug)]
pub struct VariantSwitch {
    /// The USD file (as items' origins name it).
    pub file: String,
    /// The prim whose variant set changed.
    pub prim: String,
    /// Every selection now made for the file.
    pub selections: VariantSelections,
    /// The file imported with `selections`.
    pub imported: Scene,
}

impl crate::Editor {
    /// `Command::UsdVariant`.
    pub(crate) fn switch_variant(&mut self, switch: VariantSwitch) -> Result<()> {
        self.require_idle()?;
        let VariantSwitch {
            file,
            prim,
            selections,
            imported,
        } = switch;
        let from_file = |i: &crate::Item| i.usd_origin.as_deref().is_some_and(|o| o.file == file);
        let under = |i: &crate::Item| {
            from_file(i)
                && i.usd_origin
                    .as_deref()
                    .is_some_and(|o| o.at_or_below(&prim))
        };
        let old: Vec<u64> = self
            .scene
            .items
            .iter()
            .filter(|i| under(i))
            .map(|i| i.id)
            .collect();
        if old.is_empty() {
            return Err(format!("Nothing in the scene came from {prim}"));
        }
        // The old prim item's own place carries over to its new one.
        let kept = self
            .scene
            .items
            .iter()
            .find(|i| from_file(i) && i.usd_origin.as_deref().is_some_and(|o| o.prim == prim))
            .map(|i| {
                (
                    i.name.clone(),
                    i.transform.clone(),
                    i.visible,
                    i.hides_children,
                )
            });
        // Where the old top items hung: the item for each one's parent
        // prim.
        let mut source = imported;
        let new_ids: BTreeSet<u64> = source
            .items
            .iter()
            .filter(|i| under_prim(i, &prim))
            .map(|i| i.id)
            .collect();
        if new_ids.is_empty() {
            return Err(format!(
                "The file shows nothing at {prim} with that variant"
            ));
        }
        let hang: HashMap<String, String> = source
            .items
            .iter()
            .filter(|i| new_ids.contains(&i.id))
            .filter_map(|i| {
                let parent = i.parent?;
                if new_ids.contains(&parent) {
                    return None;
                }
                let parent_prim = source.item(parent)?.usd_origin.as_deref()?.prim.clone();
                Some((i.usd_origin.as_deref()?.prim.clone(), parent_prim))
            })
            .collect();
        let tags: BTreeSet<String> = source
            .items
            .iter()
            .filter(|i| new_ids.contains(&i.id))
            .flat_map(|i| i.mesh.faces.iter().map(|f| f.material.clone()))
            .collect();
        let missing_material = tags.iter().any(|t| {
            self.scene
                .render_shader_tree()
                .material_for_tag(t)
                .is_none()
        });
        // Texture items only come along with materials that do.
        source
            .items
            .retain(|i| new_ids.contains(&i.id) || (missing_material && i.is_texture_item()));
        for item in &mut source.items {
            if item.parent.is_some_and(|p| !new_ids.contains(&p)) {
                item.parent = None;
            }
            if let Some(origin) = item.usd_origin.as_deref_mut() {
                origin.file = file.clone();
                origin.selections = selections.clone();
            }
            if let (Some((name, transform, visible, hides)), Some(origin)) =
                (&kept, item.usd_origin.as_deref())
                && origin.prim == prim
            {
                item.name = name.clone();
                item.transform = transform.clone();
                item.visible = *visible;
                item.hides_children = *hides;
            }
        }
        let mut base = self.scene.clone();
        base.delete_items(&old, ChildrenOnDelete::MoveToRoot)?;
        let preset = Preset {
            header: PresetHeader {
                kind: PresetKind::Assembly,
                thumbnail: None,
                source: None,
            },
            scene: source,
        };
        let mut candidate = self.preset_candidate(base, preset, None)?;
        // Hang the new top items under the items for their parent prims.
        let by_prim: HashMap<String, u64> = candidate
            .items
            .iter()
            .filter_map(|i| {
                let o = i.usd_origin.as_deref()?;
                (o.file == file).then(|| (o.prim.clone(), i.id))
            })
            .collect();
        for item in candidate.items.iter_mut() {
            let Some(origin) = item.usd_origin.as_deref_mut() else {
                continue;
            };
            if origin.file != file {
                continue;
            }
            origin.selections = selections.clone();
            if item.parent.is_none()
                && let Some(parent) = hang.get(&origin.prim).and_then(|p| by_prim.get(p))
            {
                item.parent = Some(*parent);
            }
        }
        candidate.validate()?;
        self.next_item_id = self.next_item_id.max(candidate.next_id);
        let before = std::mem::replace(&mut self.scene, candidate);
        self.record(SWITCH_VARIANT.into(), before);
        Ok(())
    }
}

fn under_prim(item: &crate::Item, prim: &str) -> bool {
    item.usd_origin
        .as_deref()
        .is_some_and(|o| o.at_or_below(prim))
}
