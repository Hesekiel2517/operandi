//! Kits without typing: the install dialog for a package, Install Only,
//! removing, new kits, the Kits menu and kit panels (kit_manager.rs,
//! kit_ui.rs; docs/KITS.md).
use super::*;
use operandi_core::kit_folder::{self, KitState};
use std::path::{Path, PathBuf};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operandi-kitman-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Each test uses its own kit id: the kit panel table is one per
/// process and tests run in parallel.
///
/// A kit with no Python: a Kits menu entry and a panel whose button sets
/// the panel's own status line, so the whole route runs in a test.
fn manifest(id: &str, version: &str) -> String {
    format!(
        r#"[kit]
id = "{id}"
name = "Menu Toy"
version = "{version}"
api_version = 2
licence = "MIT"
authors = ["Tester"]
description = "Adds a menu and a panel."

[[menu]]
path = "Toy/Kit Manager"
command = "operandi.kit.manager"

[[menu]]
path = "Toy/Reload"
command = "operandi.kit.reload"
separator_before = true

[[panel]]
id = "tools"
label = "Toy Tools"
status = "Idle"

[[panel.field]]
key = "note"
label = "Note"
kind = "text"
default = "hello"

[[panel.button]]
label = "Mark"
command = "operandi.kit.panelSet panel:{id}.tools key:status value:Marked"
"#
    )
}

fn package(root: &Path, id: &str, version: &str) -> PathBuf {
    let dir = root.join(format!("src-{id}-{version}"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("kit.toml"), manifest(id, version)).unwrap();
    let out = root.join(format!("{id}-{version}-macos-aarch64.opkit"));
    kit_folder::write_package(&dir, &out).unwrap();
    out
}

fn app(root: &Path) -> (Operandi, PathBuf) {
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let mut a = Operandi::empty_at(data.clone());
    a.load_palettes();
    (a, data)
}

fn state(data: &Path) -> KitState {
    KitState::read(&data.join("kits.toml"))
}

#[test]
fn opening_a_package_asks_then_install_and_turn_on_trusts_it() {
    let root = temp("open");
    let (mut a, data) = app(&root);
    let pkg = package(&root, "toy_open", "1.0.0");
    // Finder and a window drop both end here.
    a.request_open_path(pkg.clone());
    let message = a
        .kit_manager
        .install_message()
        .expect("the install dialog")
        .to_owned();
    for part in [
        "Menu Toy 1.0.0",
        "By Tester",
        "Licence MIT",
        "Adds a menu and a panel.",
        "menu entries Kits > Toy > Kit Manager, Kits > Toy > Reload",
        "panels Toy Tools",
        "run programs",
    ] {
        assert!(message.contains(part), "{part}: {message}");
    }
    assert!(a.has_modal(), "the dialog owns the screen");
    assert!(
        !data.join("Kits/toy_open").exists(),
        "nothing before the answer"
    );
    a.answer_install_kit(true);
    assert!(!a.has_modal());
    assert!(data.join("Kits/toy_open/kit.toml").is_file());
    let s = state(&data);
    assert!(s.enabled.contains("toy_open"), "{}", a.status);
    assert!(s.known.contains("toy_open"));
    // Its UI is there at once, no restart: the menu and the panel palette.
    assert_eq!(a.kit_ui.menus.len(), 2);
    assert!(a.palettes.find("kit.toy_open.tools").is_some());
}

#[test]
fn install_only_leaves_it_off_and_a_second_version_says_it_replaces() {
    let root = temp("only");
    let (mut a, data) = app(&root);
    a.ask_install_kit(&package(&root, "toy_only", "1.0.0"));
    a.answer_install_kit(false);
    let s = state(&data);
    assert!(!s.enabled.contains("toy_only") && s.known.contains("toy_only"));
    assert!(a.kit_ui.menus.is_empty(), "off: no menu");
    assert!(a.palettes.find("kit.toy_only.tools").is_none());
    a.ask_install_kit(&package(&root, "toy_only", "1.1.0"));
    let message = a.kit_manager.install_message().unwrap().to_owned();
    assert!(
        message.contains("Replaces the installed version 1.0.0"),
        "{message}"
    );
    a.answer_install_kit(false);
    assert_eq!(
        kit_folder::installed(&data.join("Kits"), "toy_only")
            .unwrap()
            .kit
            .version,
        "1.1.0"
    );
}

#[test]
fn a_package_that_cant_be_read_says_why() {
    let root = temp("bad");
    let (mut a, data) = app(&root);
    let dir = root.join("newer");
    std::fs::create_dir_all(&dir).unwrap();
    let junk = root.join("junk.opkit");
    std::fs::write(&junk, "not a zip").unwrap();
    a.request_open_path(junk);
    assert!(a.kit_manager.install_message().is_none());
    let notice = a.kit_manager.ask_message().unwrap().to_owned();
    assert!(notice.contains("can't be installed"), "{notice}");
    assert!(!data.join("Kits").exists());
}

#[test]
fn turning_off_and_on_adds_and_drops_the_menu_and_panel() {
    let root = temp("toggle");
    let (mut a, _data) = app(&root);
    a.ask_install_kit(&package(&root, "toy_toggle", "1.0.0"));
    a.answer_install_kit(true);
    let titles = |a: &Operandi| -> Vec<String> {
        let item = |action, title: String, why, checked, _key: String| {
            crate::app_menu::Entry::Item(crate::app_menu::Item {
                action,
                enabled: true,
                title,
                why,
                checked,
                command_key: String::new(),
            })
        };
        let mut menus = vec![crate::app_menu::Menu {
            id: "menu.help".into(),
            title: "Help".into(),
            entries: Vec::new(),
        }];
        a.kit_menus(&mut menus, &item);
        menus.iter().map(|m| m.title.clone()).collect()
    };
    assert_eq!(titles(&a), ["Kits", "Help"], "before Help");
    a.palettes.open.insert("kit.toy_toggle.tools".into());
    a.execute("operandi.kit.disable id:toy_toggle");
    assert_eq!(titles(&a), ["Help"]);
    assert!(a.palettes.find("kit.toy_toggle.tools").is_none());
    assert!(
        !a.palettes.open.contains("kit.toy_toggle.tools"),
        "its window closes"
    );
    a.execute("operandi.kit.enable id:toy_toggle");
    assert_eq!(titles(&a), ["Kits", "Help"]);
}

#[test]
fn the_kits_menu_nests_by_path_with_separators() {
    let decl = |path: &str, sep: bool| crate::kit_ui::KitMenu {
        kit: "k".into(),
        decl: operandi_core::kit_manifest::MenuDecl {
            path: path.into(),
            command: "operandi.kit.reload".into(),
            key: None,
            separator_before: sep,
        },
    };
    let entries = [
        decl("Kits/Plasticity/Refresh", false),
        decl("Plasticity/Live Link", true),
        decl("Kit Help", false),
    ];
    let item = |_: &crate::kit_ui::KitMenu, label: &str| {
        crate::app_menu::Entry::Item(crate::app_menu::Item {
            action: crate::app_menu::line_action("operandi.kit.reload"),
            title: label.into(),
            enabled: true,
            why: None,
            checked: false,
            command_key: String::new(),
        })
    };
    let menu = crate::kit_ui::kits_menu(&entries, &item).unwrap();
    assert_eq!(menu.title, "Kits");
    let crate::app_menu::Entry::Submenu(plasticity) = &menu.entries[0] else {
        panic!("a Plasticity submenu");
    };
    assert_eq!(plasticity.title, "Plasticity");
    assert_eq!(plasticity.entries.len(), 3, "Refresh, separator, Live Link");
    assert!(matches!(
        plasticity.entries[1],
        crate::app_menu::Entry::Separator
    ));
    assert_eq!(menu.leaves().len(), 3);
    assert!(
        crate::kit_ui::kits_menu(&[], &item).is_none(),
        "no entries, no menu"
    );
}

#[test]
fn a_panel_button_runs_its_line_and_the_panel_shows_the_new_status() {
    let root = temp("panel");
    let (mut a, _data) = app(&root);
    a.ask_install_kit(&package(&root, "toy_panel", "1.0.0"));
    a.answer_install_kit(true);
    let id = "toy_panel.tools";
    let p = operandi_core::kit_panel::panel(id).unwrap();
    let (rows, values) = crate::kit_ui::panel_form(&p);
    assert_eq!(rows[0].label, "Status: Idle");
    assert_eq!(values.text("note"), "hello");
    a.press_kit_panel_button(id, 0);
    assert_eq!(
        operandi_core::kit_panel::get(id, "status").unwrap(),
        serde_json::json!("Marked")
    );
    // Values are passed only to arguments the command takes.
    let line = crate::kit_ui::button_line(&p, 0, &["note".into()]).unwrap();
    assert!(line.ends_with(" note:{hello}"), "{line}");
    let line = crate::kit_ui::button_line(&p, 0, &[]).unwrap();
    assert!(!line.contains("note:"), "{line}");
    a.execute(&format!(
        "operandi.kit.panelSet panel:{id} key:note value:{{two words}}"
    ));
    assert_eq!(
        operandi_core::kit_panel::get(id, "note").unwrap(),
        serde_json::json!("two words")
    );
    a.execute(&format!(
        "operandi.kit.panelSet panel:{id} key:nope value:1"
    ));
    assert!(a.status.contains("no value nope"), "{}", a.status);
}

#[test]
fn remove_stops_the_kit_deletes_its_folder_and_forgets_it() {
    let root = temp("remove");
    let (mut a, data) = app(&root);
    a.ask_install_kit(&package(&root, "toy_remove", "1.0.0"));
    a.answer_install_kit(true);
    a.ask_remove_kit("toy_remove");
    assert!(
        a.kit_manager
            .ask_message()
            .unwrap()
            .contains("Its folder is deleted")
    );
    a.kit_manager = Default::default();
    a.execute("operandi.kit.remove id:toy_remove");
    assert!(a.status.contains("Removed kit toy_remove"), "{}", a.status);
    assert!(!data.join("Kits/toy_remove").exists());
    assert!(state(&data).is_new("toy_remove"), "forgotten");
    assert!(a.kit_ui.menus.is_empty());
    assert!(operandi_core::kit_panel::panel("toy_remove.tools").is_none());
    a.execute("operandi.kit.remove id:toy_remove");
    assert!(a.status.contains("No kit toy_remove"), "{}", a.status);
}

#[test]
fn a_kit_copied_in_by_hand_is_new_and_stays_off() {
    let root = temp("new");
    let (_, data) = app(&root);
    let dir = data.join("Kits/hand_kit");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("kit.toml"), manifest("hand_kit", "1.0.0")).unwrap();
    let mut a = Operandi::empty_at(data.clone());
    a.load_kits();
    assert!(
        a.status.contains("1 new kit found — System > Kits…"),
        "{}",
        a.status
    );
    assert!(
        !state(&data).enabled.contains("hand_kit"),
        "never on by itself"
    );
    // The Kit Manager offers Turn On…, which asks first.
    a.kit_manager_pressed("hand_kit.turnOn", &form::Values::default());
    assert!(
        a.kit_manager
            .ask_message()
            .unwrap()
            .contains("run programs")
    );
    a.kit_manager = Default::default();
    a.execute("operandi.kit.enable id:hand_kit");
    let mut b = Operandi::empty_at(data.clone());
    b.load_kits();
    assert!(!b.status.contains("new kit"), "{}", b.status);
}

#[test]
fn the_kit_manager_is_a_palette_opened_by_its_command() {
    let root = temp("window");
    let (mut a, _data) = app(&root);
    assert!(!a.palette_open(crate::kit_manager::WINDOW_HASH));
    a.execute("operandi.kit.manager");
    assert!(
        a.palette_open(crate::kit_manager::WINDOW_HASH),
        "{}",
        a.status
    );
    a.execute("operandi.kit.manager");
    assert!(!a.palette_open(crate::kit_manager::WINDOW_HASH));
}

/// Finder opens .opkit packages in Operandi: the app bundle declares the
/// type (merged into Info.plist beside .opscene).
#[test]
fn macos_bundle_declares_opkit() {
    let plist = include_str!("../../../../assets/macos/opkit-document-type.plist");
    for part in [
        "<string>org.operandi3d.opkit</string>",
        "<string>opkit</string>",
        "<key>LSHandlerRank</key><string>Owner</string>",
    ] {
        assert!(plist.contains(part), "{part}");
    }
    let script = include_str!("../../../../scripts/macos-app-bundle.sh");
    assert!(script.contains("assets/macos/opkit-document-type.plist"));
}

/// The example kit's panel button runs its own `[[command]]` with the
/// panel's values as arguments: two meshes named from the fields.
#[test]
fn the_example_kits_panel_runs_its_kit_command_with_the_values() {
    let root = temp("example");
    let (mut a, _data) = app(&root);
    let src =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/kits/command_macro");
    let pkg = root.join("command_macro.opkit");
    kit_folder::write_package(&src, &pkg).unwrap();
    a.ask_install_kit(&pkg);
    a.answer_install_kit(true);
    assert!(
        a.palettes.find("kit.command_macro.pair").is_some(),
        "{}",
        a.status
    );
    let id = "command_macro.pair";
    a.execute(&format!(
        "operandi.kit.panelSet panel:{id} key:first value:Wheel"
    ));
    let before = a.editor.scene.items.len();
    a.press_kit_panel_button(id, 0);
    let names: Vec<&str> = a.editor.scene.items[before..]
        .iter()
        .map(|i| i.name.as_str())
        .collect();
    assert_eq!(names, ["Wheel", "Right"], "{}", a.status);
}

/// A status of several lines shows one row per line (a compositor's
/// layer list), the first with "Status:".
#[test]
fn a_multi_line_status_is_a_row_per_line() {
    let root = temp("lines");
    let (mut a, _data) = app(&root);
    a.ask_install_kit(&package(&root, "toy_lines", "1.0.0"));
    a.answer_install_kit(true);
    let id = "toy_lines.tools";
    a.execute(&format!(
        "operandi.kit.panelSet panel:{id} key:status value:{{Two layers}}"
    ));
    operandi_core::kit_panel::set(id, "status", &serde_json::json!("Two layers\nBeauty\nGlow"))
        .unwrap();
    let p = operandi_core::kit_panel::panel(id).unwrap();
    let (rows, _) = crate::kit_ui::panel_form(&p);
    let labels: Vec<&str> = rows.iter().take(3).map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Status: Two layers", "Beauty", "Glow"]);
}

#[test]
fn the_plasticity_panel_groups_its_rows_and_its_icons_are_built_in() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/kits/plasticity_link");
    let m = operandi_core::kit_manifest::KitManifest::read(&dir).unwrap();
    let decl = m.panels[0].clone();
    for b in &decl.buttons {
        if let Some(slug) = &b.icon {
            assert!(
                crate::kit_ui::built_in_icon(slug).is_some(),
                "{}: no built-in icon {slug}",
                b.label
            );
        }
    }
    let p = operandi_core::kit_panel::KitPanel {
        kit: m.kit.id.clone(),
        kit_name: m.kit.name.clone(),
        values: Default::default(),
        status: decl.status.clone(),
        decl,
    };
    let (sections, _) = crate::kit_ui::panel_sections(&p);
    let names: Vec<_> = sections.iter().map(|s| s.name.as_deref()).collect();
    assert_eq!(
        names,
        [
            None,
            Some("Connection"),
            Some("Import"),
            Some("Live Link"),
            Some("Refacet"),
            Some("Refacet Advanced"),
            Some("Import Options"),
            Some("Utilities"),
            Some("Game Assets"),
        ]
    );
    // Only the status line is outside a section; each section shows its
    // values above its buttons.
    assert_eq!(sections[0].rows.len(), 1);
    let connection: Vec<_> = sections[1].rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(
        connection,
        ["Server", "Connect", "Disconnect", "Show Status"]
    );
    let bevel = sections[7]
        .rows
        .iter()
        .find(|r| r.label == "Bevel CAD Borders")
        .unwrap();
    assert_eq!(bevel.icon, crate::kit_ui::built_in_icon("edge-bevel"));
    assert!(bevel.icon.is_some());
}
