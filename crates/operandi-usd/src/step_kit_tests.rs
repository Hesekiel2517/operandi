//! The STEP import kit end to end: packed, installed, turned on, and a
//! STEP assembly imported through its helper and this crate's USD reader,
//! also with parts picked through `structure` and `include`. It lives here
//! rather than in core's tests/kits.rs because the kit writes .usda, which
//! only a `usd` build reads.
//!
//! The kit lives in its own repository (github.com/operandi3d/operandi-kit-step).
//! Point `OPERANDI_STEP_KIT` at a checkout of it whose runtime is built
//! (its `build-kit.sh`); without it the test does nothing. Ignored, since
//! packing copies the kit's 160 MB runtime. Run by hand:
//! `OPERANDI_STEP_KIT=<kit checkout> cargo test --locked -p operandi-usd --features usd -- step_kit --ignored`
//! (needs scripts/build-usd.sh's library, like every test here). Core's
//! tests/kits.rs covers the kit protocol itself with small test kits.
use operandi_core::kit_folder::{self, KitState};
use operandi_core::kit_import;
use operandi_core::kit_manifest::this_platform;
use operandi_core::{PolygonRepresentation, interchange};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The STEP kit checkout `OPERANDI_STEP_KIT` names, if any.
fn kit_source() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("OPERANDI_STEP_KIT")?);
    assert!(
        dir.join("kit.toml").is_file(),
        "OPERANDI_STEP_KIT={} has no kit.toml",
        dir.display()
    );
    Some(dir)
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operandi-step-kit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Packs and installs the kit into `root`/Kits, turned on; returns the
/// installed kit folder.
fn install_kit(source: &Path, root: &Path) -> PathBuf {
    let packed = Command::new(repo().join("scripts/package-kit.sh"))
        .arg(source)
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
fn assembly(source: &Path, dir: &Path) -> PathBuf {
    let python = source.join(format!("bin/{}/python/bin/python3", this_platform()));
    let made = Command::new(python)
        .arg("-I")
        .arg(source.join("helper/tests/fixtures.py"))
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

fn importer(kits: &Path) -> kit_import::KitImporter {
    let mut state = KitState::default();
    state.enabled.insert("step_import".into());
    let report = kit_import::load(&kit_folder::discover(kits), &state);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    report.importers[0].clone()
}

fn import(kits: &Path, step: &Path) -> interchange::Imported {
    kit_import::run(&importer(kits), step).unwrap()
}

#[test]
#[ignore = "packs the STEP kit from OPERANDI_STEP_KIT; run by hand (see the comment)"]
fn the_step_kit_imports_an_assembly_with_instances_and_creases() {
    let Some(source) = kit_source() else {
        eprintln!("OPERANDI_STEP_KIT isn't set: no STEP kit to test");
        return;
    };
    interchange::set_usd_importer(crate::import);
    let root = scratch("e2e");
    install_kit(&source, &root);
    let step = assembly(&source, &root);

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

    // Picking parts: `structure` lists them, `include` brings in only the
    // chosen ones (here the post), and the emptied assemblies stay out.
    let imp = importer(&root.join("Kits"));
    assert!(imp.structure);
    let watch = operandi_core::kit_progress::ImportWatch::new();
    let tree = kit_import::read_structure(&imp, &step, &watch).unwrap();
    assert_eq!(tree.parts(), 6);
    let post = tree
        .nodes
        .iter()
        .find(|n| n.name.starts_with("Post"))
        .unwrap();
    let mut options = imp.default_options();
    options.insert("include".into(), serde_json::json!([post.id]));
    let picked = kit_import::run_watched(&imp, &step, &options, &watch).unwrap();
    let meshes = picked.scene.items.iter().filter(|i| i.is_mesh()).count();
    assert_eq!(meshes, 1, "{:?}", picked.notes);
    assert!(!picked.scene.items.iter().any(|i| i.name.starts_with("Leg")));

    // SubD: the cage is Catmull-Clark with full-weight creases. The
    // import option wins over settings.toml, so it's given as one.
    let mut options = imp.default_options();
    options.insert("subd".into(), serde_json::json!(true));
    let imported = kit_import::run_watched(&imp, &step, &options, &watch).unwrap();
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
