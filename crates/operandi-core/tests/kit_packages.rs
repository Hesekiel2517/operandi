//! Removing kits, new-kit detection and the kit UI parts of
//! kit API 2 (`[[menu]]`, `[[panel]]`, the panel value table; docs/KITS.md).
use operandi_core::kit_folder::{self, KitState};
use operandi_core::kit_manifest::KitManifest;
use operandi_core::kit_panel;
use serde_json::json;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operandi-kitpkg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const UI_KIT: &str = r#"
[kit]
id = "ui_toy"
name = "UI Toy"
version = "0.2.0"
api_version = 2
licence = "MIT"

[[command]]
name = "ui_toy.push"
help = "Adds a mesh."
run = ["mesh.new name:{mode}"]

[[command.arg]]
name = "scale"
type = "float"
default = 1

[[command.arg]]
name = "mode"
type = "text"
default = "Mesh"

[[menu]]
path = "Kits/Toy/Push"
command = "ui_toy.push"
separator_before = true

[[menu]]
path = "Toy/Kits Window"
command = "operandi.kit.manager"

[[panel]]
id = "link"
label = "Toy Link"
status = "Not connected"

[[panel.field]]
key = "scale"
label = "Scale"
kind = "number"
default = 1.0

[[panel.field]]
key = "mode"
label = "Mode"
kind = "choice"
choices = ["Mesh", "SubD"]

[[panel.button]]
label = "Push"
command = "ui_toy.push"
"#;

#[test]
fn menus_and_panels_parse() {
    let m = KitManifest::parse(UI_KIT).unwrap();
    assert_eq!(m.menus.len(), 2);
    assert_eq!(m.menus[0].segments(), ["Toy", "Push"]);
    assert_eq!(m.menus[1].segments(), ["Toy", "Kits Window"]);
    assert!(m.menus[0].separator_before);
    let p = &m.panels[0];
    assert_eq!((p.id.as_str(), p.label.as_str()), ("link", "Toy Link"));
    assert_eq!(p.status.as_deref(), Some("Not connected"));
    assert_eq!(p.fields.len(), 2);
    assert_eq!(p.buttons[0].command, "ui_toy.push");
}

#[test]
fn bad_menus_and_panels_are_refused_with_a_reason() {
    let bad = |from: &str, to: &str, says: &str| {
        let text = UI_KIT.replacen(from, to, 1);
        let e = KitManifest::parse(&text).unwrap_err();
        assert!(e.contains(says), "{from} -> {to}: {e}");
    };
    bad("api_version = 2", "api_version = 1", "need kit API 2");
    bad("Kits/Toy/Push", "File/Push", "Kits menu only");
    bad("Kits/Toy/Push", "Toy//Push", "every part of the path");
    bad("Kits/Toy/Push", "Toy/Kits Window", "listed twice");
    bad("Kits/Toy/Push", "A/B/C/D/E", "nested too deep");
    bad(
        "command = \"ui_toy.push\"\nseparator",
        "command = \"ui_toy.pull\"\nseparator",
        "neither one of this kit's",
    );
    bad(
        "operandi.kit.manager",
        "other_kit.thing",
        "neither one of this kit's [[command]]s",
    );
    bad(
        "separator_before = true",
        "separator_before = true\nicon = \"x\"",
        "unknown field",
    );
    bad("id = \"link\"", "id = \"Link\"", "letters and digits");
    bad("kind = \"number\"", "kind = \"item\"", "use one of");
    bad("kind = \"number\"", "kind = \"colour\"", "use one of");
    bad("key = \"scale\"", "key = \"status\"", "status line");
    bad(
        "choices = [\"Mesh\", \"SubD\"]",
        "choices = []",
        "lists no choices",
    );
    bad("default = 1.0", "default = \"big\"", "doesn't fit");
    bad("label = \"Toy Link\"", "label = \"\"", "needs a label");
    bad(
        "[[panel.button]]\nlabel = \"Push\"\ncommand = \"ui_toy.push\"",
        "[[panel.button]]\nlabel = \"Push\"\ncommand = \"nope.push\"",
        "button Push",
    );
}

/// A panel whose button runs an Operandi command needs no [[command]].
#[test]
fn a_panel_may_run_only_operandi_commands() {
    let text = r#"
[kit]
id = "plain_panel"
name = "Plain"
version = "1"
api_version = 2
licence = "MIT"

[[panel]]
id = "tools"
label = "Tools"

[[panel.button]]
label = "Reload Kits"
command = "operandi.kit.reload"
"#;
    let m = KitManifest::parse(text).unwrap();
    assert_eq!(m.panels[0].buttons.len(), 1);
    let empty = text.replace(
        "[[panel.button]]\nlabel = \"Reload Kits\"\ncommand = \"operandi.kit.reload\"\n",
        "",
    );
    let e = KitManifest::parse(&empty).unwrap_err();
    assert!(e.contains("shows nothing"), "{e}");
}

#[test]
fn remove_deletes_only_the_kit_folder() {
    let root = temp_dir("remove");
    let kits = root.join("Kits");
    let src = root.join("ui_toy");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("kit.toml"), UI_KIT).unwrap();
    kit_folder::install(&src, &kits, false).unwrap();
    std::fs::create_dir_all(kits.join("other")).unwrap();
    kit_folder::remove(&kits, "ui_toy").unwrap();
    assert!(!kits.join("ui_toy").exists());
    assert!(kits.join("other").is_dir());
    assert!(
        kit_folder::remove(&kits, "ui_toy")
            .unwrap_err()
            .contains("No kit ui_toy")
    );
    assert!(
        kit_folder::remove(&kits, "../x")
            .unwrap_err()
            .contains("isn't a kit id")
    );
}

#[test]
fn kits_never_seen_are_new_until_turned_on_or_off() {
    let root = temp_dir("known");
    let path = root.join("kits.toml");
    let mut state = KitState::default();
    assert!(state.is_new("ui_toy"));
    state.known.insert("ui_toy".into());
    assert!(!state.is_new("ui_toy"));
    state.enabled.insert("other".into());
    assert!(!state.is_new("other"));
    state.write(&path).unwrap();
    assert_eq!(KitState::read(&path), state);
    state.forget("ui_toy");
    state.forget("other");
    assert!(state.is_new("ui_toy") && state.is_new("other"));
    // A kits.toml from before `known` still reads.
    std::fs::write(&path, "enabled = [\"a\"]\n").unwrap();
    let old = KitState::read(&path);
    assert!(old.enabled.contains("a") && old.known.is_empty());
}

#[test]
fn panel_values_start_at_defaults_take_text_and_go_with_their_kit() {
    let m = KitManifest::parse(&UI_KIT.replace("ui_toy", "panel_toy")).unwrap();
    kit_panel::set_kit_panels("panel_toy", "Panel Toy", &m.panels);
    let id = "panel_toy.link";
    assert_eq!(kit_panel::get(id, "scale").unwrap(), json!(1.0));
    assert_eq!(
        kit_panel::get(id, "status").unwrap(),
        json!("Not connected")
    );
    kit_panel::set(id, "scale", &json!("2.5")).unwrap();
    kit_panel::set(id, "mode", &json!("SubD")).unwrap();
    kit_panel::set(id, "status", &json!("Connected")).unwrap();
    assert_eq!(kit_panel::get(id, "scale").unwrap(), json!(2.5));
    assert_eq!(kit_panel::get(id, "mode").unwrap(), json!(1));
    let e = kit_panel::set(id, "mode", &json!("7")).unwrap_err();
    assert!(e.contains("mode"), "{e}");
    assert!(kit_panel::set(id, "nope", &json!(1)).is_err());
    // The query a kit's Python runs.
    let e = operandi_core::Editor::default();
    let answer = |line: &str| {
        let words = operandi_core::command_line::tokens(line).unwrap();
        let args = operandi_core::command_line::json_args(&words[0], &words[1..]).unwrap();
        operandi_core::command_exec::answer(&e, &words[0], &args).unwrap()
    };
    assert_eq!(
        answer("operandi.kit.panelGet panel:panel_toy.link key:status").unwrap(),
        "\"Connected\""
    );
    let all: serde_json::Value =
        serde_json::from_str(&answer("operandi.kit.panelGet panel:link").unwrap()).unwrap();
    assert_eq!(all["scale"], json!(2.5));
    // A reload keeps the values; turning the kit off drops the panel.
    kit_panel::set_kit_panels("panel_toy", "Panel Toy", &m.panels);
    assert_eq!(kit_panel::get(id, "scale").unwrap(), json!(2.5));
    kit_panel::forget_kit("panel_toy");
    assert!(
        kit_panel::get(id, "scale")
            .unwrap_err()
            .contains("No kit panel")
    );
}

/// The example kit's menu and panel pass the manifest's checks.
#[test]
fn the_example_kit_describes_its_ui() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let m = KitManifest::read(&repo.join("examples/kits/command_macro")).unwrap();
    assert_eq!(m.menus[0].segments(), ["Command Macro", "Add Pair"]);
    assert_eq!(m.panels[0].id, "pair");
    assert_eq!(m.panels[0].buttons[0].command, "command_macro.pair");
}

/// Menu entries and panel buttons may run the kit's `[[python.command]]`s
/// (`<kit id>.<name>`); a name the kit doesn't declare is refused.
#[test]
fn menus_and_buttons_may_run_python_commands() {
    let text = r#"
[kit]
id = "py_ui"
name = "Python UI"
version = "1"
api_version = 2
licence = "MIT"

[python]

[[python.command]]
name = "connect"
label = "Connect"
args = ["server"]

[[menu]]
path = "Python UI/Connect"
command = "py_ui.connect"

[[panel]]
id = "link"
label = "Link"
status = "Not connected"

[[panel.field]]
key = "server"
label = "Server"
kind = "text"
default = "localhost:8980"

[[panel.button]]
label = "Connect"
command = "py_ui.connect"
"#;
    let m = KitManifest::parse(text).unwrap();
    assert_eq!(m.panels[0].buttons[0].command, "py_ui.connect");
    let e = KitManifest::parse(
        &text.replace("command = \"py_ui.connect\"", "command = \"py_ui.nope\""),
    )
    .unwrap_err();
    assert!(e.contains("neither one of this kit's"), "{e}");
}
