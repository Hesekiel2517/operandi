//! The records of an imported LXO that Operandi has no item or setting
//! for, kept as the file had them: plug-in items (a renderer's materials,
//! node graphs and settings), shader-tree items, render and environment
//! items, and the extra channels plug-ins add to cameras, lights and
//! meshes (channel packages).
//!
//! Nothing in Operandi reads them; kits do, through
//! `operandi.scene.snapshot lxo:true`, to bring a renderer's own data
//! across (the Octane kit, for scenes made with Octane's plug-in for the
//! reference). They are saved with the scene and stay as imported: an
//! edit in Operandi doesn't change them, and LXO export doesn't write
//! them back yet.
//!
//! Every item record is kept except transform items (they became the
//! items' transforms) and Schematic node records and pages (their places
//! are imported as Schematic pages). A record keeps its type, name,
//! channel values (vectors as `name.X`, `name.R` ...), its item links
//! (`parent`, `channelItems` ...), the channel links that leave it
//! (`chanLinks`: from one of its channels into a channel of another
//! item), its gradient channels as key lists and its keyed channels'
//! keys. Values the action layers hold override the item's own: the
//! setup layer's, then the scene layer's (the values Modo shows in
//! animate mode); gradients and keys come from the item and both layers.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A channel value as the file stores it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeptValue {
    Number(f64),
    Text(String),
}

/// An item link (`LINK`): graph, the linked item's file id, ordinal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptLink {
    pub graph: String,
    pub to: u32,
    pub ordinal: u32,
}

/// A channel link (`CLNK`) leaving the item: from its channel `from`
/// into channel `to_channel` of item `to`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptChannelLink {
    pub graph: String,
    pub from: String,
    pub to: u32,
    pub to_channel: String,
}

/// One item record of the file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptItem {
    /// The item's reference id in the file.
    pub id: u32,
    /// The item type (`material.octaneRenderer`, `cmOctaneUniversalmat`).
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The Operandi item it became, if it became one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub channels: BTreeMap<String, KeptValue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<KeptLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channel_links: Vec<KeptChannelLink>,
    /// Gradient channels: name → keys `[position, value]` in order.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gradients: BTreeMap<String, Vec<[f64; 2]>>,
    /// Keyed channels: name → keys `[seconds, value]` in order (the
    /// curve's tangents are left out). `channels` has the value the file
    /// stores beside the keys.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, Vec<[f64; 2]>>,
}

/// The kept records of the scene's LXO import, in file id order. Shared:
/// undo keeps whole-scene copies, and the records never change after the
/// import, so every copy points at one list.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// Where they came from (the file's name), for the kit's messages.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(default, skip_serializing_if = "shared::is_empty", with = "shared")]
    pub items: std::sync::Arc<Vec<KeptItem>>,
}

/// Serde for the shared list: written and read as a plain list.
mod shared {
    use super::KeptItem;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;
    pub fn is_empty(v: &Arc<Vec<KeptItem>>) -> bool {
        v.is_empty()
    }
    pub fn serialize<S: Serializer>(v: &Arc<Vec<KeptItem>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_slice().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Vec<KeptItem>>, D::Error> {
        Vec::<KeptItem>::deserialize(d).map(Arc::new)
    }
}

impl Kept {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Whether any kept item has a type starting with `prefix`.
    pub fn has_kind_prefix(&self, prefix: &str) -> bool {
        self.items.iter().any(|i| i.kind.starts_with(prefix))
    }
}

/// Item types not kept: transforms (imported as transforms) and the
/// Schematic's own records (imported as pages).
pub(super) fn kept_kind(kind: &str) -> bool {
    !matches!(
        kind,
        "translation" | "rotation" | "scale" | "shear" | "transform" | "schmNode" | "assembly"
    )
}

/// The kept records from the phase-1 reader's items.
pub(super) fn gather(
    items: &BTreeMap<u32, super::phase1::RawItem>,
    clinks: &[super::phase1::ChannelLink],
    envelopes: &BTreeMap<u32, super::envelope::Envelope>,
    actions: &super::actions::Actions,
    imported: &dyn Fn(u32) -> Option<u64>,
) -> Kept {
    let curve = |env: &u32| -> Option<Vec<[f64; 2]>> {
        let e = envelopes.get(env)?;
        Some(e.keys.iter().map(|k| [k.time, k.value]).collect())
    };
    let mut out: BTreeMap<u32, KeptItem> = BTreeMap::new();
    for (&id, raw) in items {
        if !kept_kind(&raw.kind) {
            continue;
        }
        let mut channels: BTreeMap<String, KeptValue> = raw
            .channels
            .iter()
            .map(|(k, v)| {
                let v = match v {
                    super::phase1::Value::Number(n) => KeptValue::Number(*n),
                    super::phase1::Value::Text(t) => KeptValue::Text(t.clone()),
                };
                (k.clone(), v)
            })
            .collect();
        let mut gradients: BTreeMap<String, Vec<[f64; 2]>> = raw
            .grads
            .iter()
            .filter_map(|(name, env)| Some((name.clone(), curve(env)?)))
            .collect();
        let mut keys = BTreeMap::new();
        for layer in [&actions.setup, &actions.scene] {
            for (name, rec) in layer.records.get(&id).into_iter().flatten() {
                match &rec.value {
                    Some(super::phase1::Value::Number(n)) => {
                        channels.insert(name.clone(), KeptValue::Number(*n));
                    }
                    Some(super::phase1::Value::Text(t)) => {
                        channels.insert(name.clone(), KeptValue::Text(t.clone()));
                    }
                    None => {}
                }
                if let Some(k) = rec.envelope.as_ref().and_then(curve) {
                    keys.insert(name.clone(), k);
                }
            }
            for (name, env) in layer.grads.get(&id).into_iter().flatten() {
                if let Some(k) = curve(env) {
                    gradients.insert(name.clone(), k);
                }
            }
        }
        out.insert(
            id,
            KeptItem {
                id,
                kind: raw.kind.clone(),
                name: raw.label(),
                item: imported(id),
                channels,
                links: raw
                    .links
                    .iter()
                    .map(|(graph, to, ordinal)| KeptLink {
                        graph: graph.clone(),
                        to: *to,
                        ordinal: *ordinal,
                    })
                    .collect(),
                channel_links: Vec::new(),
                gradients,
                keys,
            },
        );
    }
    for l in clinks {
        if let Some(item) = out.get_mut(&l.from) {
            item.channel_links.push(KeptChannelLink {
                graph: l.graph.clone(),
                from: l.from_channel.clone(),
                to: l.to,
                to_channel: l.to_channel.clone(),
            });
        }
    }
    Kept {
        source: String::new(),
        items: std::sync::Arc::new(out.into_values().collect()),
    }
}
