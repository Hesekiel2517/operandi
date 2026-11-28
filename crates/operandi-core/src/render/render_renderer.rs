//! The Render item's Renderer choice as commands (renderer kits slice A):
//! `operandi.render.renderer`, `operandi.render.renderers` and
//! `operandi.render.snapshot` (docs/guide/src/kits/renderers.md).
use crate::kit_render;
use crate::{Command, Editor, Result};
use serde_json::{Map, Value};

pub const RENDERER: &str = "operandi.render.renderer";
pub const RENDERERS: &str = "operandi.render.renderers";
pub const SNAPSHOT: &str = "operandi.render.snapshot";

fn text<'a>(a: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    a.get(key).and_then(Value::as_str).map(str::trim)
}

/// The read-only forms: the renderer (`name:?` or no name), the table,
/// and a snapshot written to a folder (which changes nothing in the
/// scene).
pub fn answer(e: &Editor, name: &str, a: &Map<String, Value>) -> Option<Result<String>> {
    match name {
        RENDERER if text(a, "name").is_none_or(|n| n == "?" || n.is_empty()) => {
            let id = &e.scene.render.renderer;
            Some(Ok(
                match kit_render::choices(id).iter().find(|c| c.id == *id) {
                    Some(c) if c.missing => {
                        format!("{id} (missing: its kit isn't installed or is off)")
                    }
                    Some(c) => format!("{id} ({})", c.label),
                    None => id.clone(),
                },
            ))
        }
        RENDERERS => {
            let list: Vec<Value> = kit_render::choices(&e.scene.render.renderer)
                .into_iter()
                .map(|c| {
                    serde_json::json!({
                        "id": c.id,
                        "label": c.label,
                        "kit": c.kit,
                        "available": c.available,
                        "missing": c.missing,
                        "outputs": c.outputs,
                    })
                })
                .collect();
            Some(serde_json::to_string_pretty(&list).map_err(|e| e.to_string()))
        }
        SNAPSHOT => Some((|| {
            let path = text(a, "path")
                .filter(|p| !p.is_empty())
                .ok_or(format!("{SNAPSHOT} needs path:<folder>"))?;
            let frame = match a.get("frame") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_f64()
                        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
                        .ok_or("frame is a number")?
                        .round() as i64,
                ),
            };
            crate::render_snapshot::write_for_editor(e, std::path::Path::new(path), frame)
        })()),
        _ => None,
    }
}

/// `operandi.render.renderer name:<id>`: one Render Settings undo step.
/// Any well-formed id is taken, installed or not, so scripts can set up
/// a scene for a kit that isn't on here (KIT-1); Render then refuses.
pub fn run(e: &mut Editor, name: &str, a: &Map<String, Value>) -> Result<Option<Command>> {
    if name != RENDERER {
        return Err(format!("Unknown command {name}"));
    }
    let id = text(a, "name").ok_or(format!("{RENDERER} needs name:<renderer id>"))?;
    kit_render::check_id(id)?;
    let mut settings = e.scene.render.clone();
    settings.renderer = id.to_owned();
    e.set_render_settings(settings)?;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(pairs: &[(&str, &str)]) -> Map<String, Value> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned())))
            .collect()
    }

    #[test]
    fn set_query_and_undo_the_renderer() {
        let mut e = Editor::default();
        assert_eq!(
            answer(&e, RENDERER, &args(&[("name", "?")]))
                .unwrap()
                .unwrap(),
            "cycles (Cycles)"
        );
        run(&mut e, RENDERER, &args(&[("name", "moonray.moonray")])).unwrap();
        assert_eq!(e.scene.render.renderer, "moonray.moonray");
        assert!(
            answer(&e, RENDERER, &Map::new())
                .unwrap()
                .unwrap()
                .contains("missing")
        );
        assert!(
            kit_render::check(&e.scene.render.renderer)
                .unwrap_err()
                .contains("isn't installed")
        );
        e.dispatch(Command::Undo).unwrap();
        assert_eq!(e.scene.render.renderer, "cycles");
        let Err(bad) = run(&mut e, RENDERER, &args(&[("name", "Moon Ray")])) else {
            panic!("a bad id is refused");
        };
        assert!(bad.contains("isn't a renderer id"), "{bad}");
    }

    #[test]
    fn the_table_lists_cycles_and_a_missing_scene_renderer() {
        let mut e = Editor::default();
        e.scene.render.renderer = "gone.away".into();
        let json: Value =
            serde_json::from_str(&answer(&e, RENDERERS, &Map::new()).unwrap().unwrap()).unwrap();
        assert_eq!(json[0]["id"], "cycles");
        let last = json.as_array().unwrap().last().unwrap();
        assert_eq!(last["id"], "gone.away");
        assert_eq!(last["missing"], true);
    }
}
