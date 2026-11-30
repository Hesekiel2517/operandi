//! glTF material variants (KHR_materials_variants), as glTFKit keeps them:
//! the import puts each primitive with variants on its own polygon part
//! ("glTF Primitive N") and stores, on the mesh item's "glTF Variants" tag,
//! which material tag each part takes in each variant (the empty name is
//! the file's default). `operandi.gltf.variant` re-tags those polygons; the export
//! writes the mapping back out, the current materials as the default.
use crate::item_extras::ItemTag;
use crate::{Editor, Item, Result, Scene};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The item tag type holding a mesh's variants.
pub const VARIANTS_TAG: &str = "glTF Variants";

/// One mesh's variants.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Variants {
    /// The file's variant names, in its order.
    pub variants: Vec<String>,
    /// Part → variant name ("" the default) → material tag.
    pub parts: BTreeMap<String, BTreeMap<String, String>>,
}

impl Variants {
    /// Item `item`'s variants, if it has the tag.
    pub fn of(item: &Item) -> Option<Variants> {
        let tag = item
            .common
            .extras
            .tags
            .iter()
            .find(|t| t.kind == VARIANTS_TAG)?;
        serde_json::from_str(&tag.value).ok()
    }

    /// Puts these variants on `item` (replacing its tag).
    pub fn store(&self, item: &mut Item) {
        let tags = &mut item.common.extras.tags;
        tags.retain(|t| t.kind != VARIANTS_TAG);
        tags.push(ItemTag {
            kind: VARIANTS_TAG.into(),
            value: serde_json::to_string(self).unwrap_or_default(),
        });
    }

    /// The material tag `part` takes in `variant` (the default where the
    /// variant doesn't name one).
    pub fn tag(&self, part: &str, variant: &str) -> Option<&str> {
        let entry = self.parts.get(part)?;
        entry
            .get(variant)
            .or_else(|| entry.get(""))
            .map(String::as_str)
    }
}

/// Every variant name in the scene, first seen first.
pub fn variant_names(scene: &Scene) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in scene.items.iter().filter_map(Variants::of) {
        for n in v.variants {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// `operandi.gltf.variant`: shows variant `name` ("" the file's default materials)
/// on every mesh that has variants. One undo step.
pub fn apply_variant(e: &mut Editor, name: &str) -> Result<()> {
    let names = variant_names(&e.scene);
    if names.is_empty() {
        return Err("No mesh in the scene has glTF material variants".into());
    }
    if !name.is_empty() && !names.iter().any(|n| n == name) {
        return Err(format!(
            "No glTF variant named \"{name}\" (variants: {})",
            names.join(", ")
        ));
    }
    let name = name.to_owned();
    e.anim_step("glTF Variant", move |e| {
        let mut changed = false;
        for item in &mut e.scene.items {
            let Some(v) = Variants::of(item) else {
                continue;
            };
            let mut mesh = item.mesh.open().clone();
            let mut edited = false;
            for face in &mut mesh.faces {
                let Some(tag) = face.part.as_deref().and_then(|p| v.tag(p, &name)) else {
                    continue;
                };
                if face.material != tag {
                    face.material = tag.to_owned();
                    edited = true;
                }
            }
            if edited {
                item.mesh = mesh.into();
                changed = true;
            }
        }
        Ok(changed)
    })
}
