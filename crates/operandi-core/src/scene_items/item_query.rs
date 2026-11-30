//! `operandi.item.list` (UIC-163): every item as JSON, for scripts and
//! kits (docs/KITS.md, kit API 2). A kit finds the items it made by their
//! tags (`tag:<Type>` channels) instead of keeping ids of its own.
use serde_json::{Map, Value, json};

/// The handler behind the registry entry: a query changes nothing.
pub fn run(
    _: &mut crate::Editor,
    _: &str,
    _: &Map<String, Value>,
) -> Result<Option<crate::Command>, String> {
    Ok(None)
}

/// What kind of item it is, in the words `scene_info` uses.
pub fn kind(i: &crate::Item) -> &'static str {
    if i.camera.is_some() {
        "camera"
    } else if i.light.is_some() {
        "light"
    } else if i.backdrop.is_some() {
        "backdrop"
    } else if i.environment.is_some() {
        "environment"
    } else if i.kit.is_some() {
        "kit"
    } else if i.is_group_locator() {
        "groupLocator"
    } else if i.locator.is_some() {
        "locator"
    } else {
        "mesh"
    }
}

/// `operandi.item.list [tag:<Type>] [value:<v>]`: id, name, kind, parent,
/// visible, tags and item groups of each item, in Items-list order; with `tag`, only the
/// items that have that tag (with `value`, that value too).
pub fn answer(
    e: &crate::Editor,
    name: &str,
    a: &Map<String, Value>,
) -> Option<Result<String, String>> {
    if name != "operandi.item.list" {
        return None;
    }
    let want_tag = a.get("tag").and_then(Value::as_str).map(str::trim);
    let want_value = a.get("value").map(|v| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    });
    let items: Vec<Value> =
        e.scene
            .items
            .iter()
            .filter(|i| match want_tag {
                None => true,
                Some(kind) => {
                    i.common.extras.tags.iter().any(|t| {
                        t.kind == kind && want_value.as_ref().is_none_or(|v| &t.value == v)
                    })
                }
            })
            .map(|i| {
                let tags: Map<String, Value> = i
                    .common
                    .extras
                    .tags
                    .iter()
                    .map(|t| (t.kind.clone(), Value::String(t.value.clone())))
                    .collect();
                json!({
                    "id": i.id,
                    "name": i.name,
                    "kind": kind(i),
                    "parent": i.parent,
                    "visible": i.visible,
                    // The active item and the others selected with it.
                    "selected": e.scene.selection.item == Some(i.id)
                        || e.scene.selection.also.contains(&i.id),
                    "tags": tags,
                    // The item groups it is in, by name (Groups panel).
                    "groups": e
                        .scene
                        .groups_of(i.id)
                        .into_iter()
                        .filter_map(|g| e.scene.group(g).map(|g| g.name.clone()))
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
    Some(Ok(Value::Array(items).to_string()))
}
