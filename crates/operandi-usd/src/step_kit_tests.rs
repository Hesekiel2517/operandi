//! The STEP import kit (examples/kits/step_import) end to end: packed,
//! installed, turned on, and a STEP assembly imported through its helper
//! and this crate's USD reader. It lives here rather than in core's
//! tests/kits.rs because the kit writes .usda, which only a `usd` build
//! reads.
//!
//! Ignored: packing builds the kit's Python runtime (a download of about
//! 150 MB the first time). Run by hand:
//! `cargo test --locked -p operandi-usd --features usd -- step_kit --ignored`
//! (needs scripts/build-usd.sh's library, like every test here).
use operandi_core::kit_folder::{self, KitState};
use operandi_core::kit_import;
use operandi_core::kit_manifest::this_platform;
use operandi_core::{PolygonRepresentation, interchange};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operandi-step-kit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Packs and installs the kit into `root`/Kits, turned on; returns the
/// installed kit folder.
fn install_kit(root: &Path) -> PathBuf {
    let packed = Command::new(repo().join("scripts/package-kit.sh"))
        .arg(repo().join("examples/kits/step_import"))
        .arg(root)
        .status()
        .unwrap();
    assert!(packed.success());
    let zip = std::fs::read_dir(root)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "zip"))
        .expect("a kit zip");
    let kits = root.join("Kits");
    assert_eq!(
        kit_folder::install(&zip, &kits, false).unwrap(),
        "step_import"
    );
    kits.join("step_import")
}

/// The kit's own test assembly (helper/tests/fixtures.py), written with
/// the Python build-kit.sh put in the source folder (an installed kit's
/// isn't runnable until its helper first runs, issue #84): three
/// brackets, a post and a leg used twice.
fn assembly(dir: &Path) -> PathBuf {
    let python = repo().join(format!(
        "examples/kits/step_import/bin/{}/python/bin/python3",
        this_platform()
    ));
    let made = Command::new(python)
        .arg("-I")
        .arg(repo().join("examples/kits/step_import/helper/tests/fixtures.py"))
        .arg(dir)
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    dir.join("assembly.step")
}

fn import(kits: &Path, step: &Path) -> interchange::Imported {
    let mut state = KitState::default();
    state.enabled.insert("step_import".into());
    let report = kit_import::load(&kit_folder::discover(kits), &state);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    kit_import::run(&report.importers[0], step).unwrap()
}

#[test]
#[ignore = "packs the STEP kit (downloads its Python runtime); run by hand (see the comment)"]
fn the_step_kit_imports_an_assembly_with_instances_and_creases() {
    interchange::set_usd_importer(crate::import);
    let root = scratch("e2e");
    let kit = install_kit(&root);
    let step = assembly(&root);

    // Polygons: six parts, three unique; repeats are Mesh Instances.
    let imported = import(&root.join("Kits"), &step);
    let meshes: Vec<_> = imported
        .scene
        .items
        .iter()
        .filter(|i| i.is_mesh())
        .collect();
    assert_eq!(meshes.len(), 6, "{:?}", imported.notes);
    assert_eq!(meshes.iter().filter(|i| i.instance_of.is_some()).count(), 3);
    assert!(
        imported
            .notes
            .iter()
            .any(|n| n.contains("6 parts, 3 unique")),
        "{:?}",
        imported.notes
    );
    for name in ["Rig", "Leg", "Leg_2", "Bracket_3", "Post"] {
        assert!(
            imported.scene.items.iter().any(|i| i.name == name),
            "no item {name}"
        );
    }
    assert!(meshes.iter().all(|i| i.subdivision.is_none()));

    // SubD: the cage is Catmull-Clark with full-weight creases.
    std::fs::write(kit.join("settings.toml"), "subd = true\n").unwrap();
    let imported = import(&root.join("Kits"), &step);
    let owners: Vec<_> = imported
        .scene
        .items
        .iter()
        .filter(|i| i.is_mesh() && i.instance_of.is_none())
        .collect();
    assert_eq!(owners.len(), 3);
    for item in owners {
        let a = &item.mesh.attributes;
        assert!(!item.mesh.faces.is_empty(), "{}", item.name);
        assert!(
            a.representations
                .iter()
                .all(|r| *r == PolygonRepresentation::CatmullClark)
        );
        assert!(!a.creases.is_empty(), "{} has creases", item.name);
        assert!(a.creases.iter().all(|c| (c.weight - 1.0).abs() < 1e-9));
    }
    let _ = std::fs::remove_dir_all(&root);
}
