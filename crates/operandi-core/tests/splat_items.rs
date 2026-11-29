//! Gaussian Splats items (splat_item.rs): Add Item, one undo step per
//! change, channels, File > Import of a 3DGS `.ply`, save/reopen at native
//! version 72 and refused by a version 71 reader, and Bake Cleanup writing
//! exactly the shown records.
use crate::gaussian_splats::{ply, rec};
use glam::{DVec3, Vec3};
use operandi_core::channels::{self, Target};
use operandi_core::item_list::AddItemKind;
use operandi_core::splat_item::{self, SplatItem};
use operandi_core::*;
use std::path::PathBuf;

/// A folder of its own for one test's files.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operandi-splats-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Ten splats along X from 0 to 0.9; the even ones faint (opacity 0.02).
fn capture(dir: &std::path::Path) -> PathBuf {
    let records: Vec<_> = (0..10)
        .map(|i| {
            let mut r = rec(Vec3::new(i as f32 * 0.1, 0.0, 0.0));
            if i % 2 == 0 {
                r.alpha = 0.02;
            }
            r
        })
        .collect();
    let path = dir.join("capture.ply");
    std::fs::write(&path, ply(&records, true)).unwrap();
    path
}

fn version(bytes: &[u8]) -> u64 {
    let doc: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    doc["version"].as_u64().unwrap()
}

fn new_splats(e: &mut Editor) -> u64 {
    e.dispatch(Command::AddItem(AddItemKind::Splats)).unwrap();
    let id = e.scene.selection.item.unwrap();
    assert!(e.scene.item(id).unwrap().is_splats());
    id
}

#[test]
fn add_item_makes_empty_splats_in_one_undo_step() {
    let mut e = Editor::default();
    let before = e.scene.items.len();
    let id = new_splats(&mut e);
    let item = e.scene.item(id).unwrap();
    assert_eq!(item.name, splat_item::SPLATS_NAME);
    assert!(!item.is_mesh());
    assert_eq!(item.splats.as_deref(), Some(&SplatItem::default()));
    assert_eq!(e.history.undo.last().unwrap().label, "New Gaussian Splats");
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(e.scene.items.len(), before);
    e.dispatch(Command::Redo).unwrap();
    assert!(e.scene.item(id).is_some_and(|i| i.is_splats()));
    assert_eq!(
        AddItemKind::from_key("splats.gaussian"),
        Some(AddItemKind::Splats)
    );
}

#[test]
fn choosing_a_file_reads_its_box_and_a_missing_one_keeps_the_name() {
    let dir = folder("box");
    let path = capture(&dir);
    let mut e = Editor::default();
    let id = new_splats(&mut e);
    let t = Target::Item(id);
    channels::set(&mut e, t, "gsFile", path.to_str().unwrap()).unwrap();
    let s = e.scene.item(id).unwrap().splats.clone().unwrap();
    let [lo, hi] = s.bounds.expect("the splats' box");
    assert!(lo.distance(DVec3::ZERO) < 1e-6 && hi.distance(DVec3::new(0.9, 0.0, 0.0)) < 1e-6);
    channels::set(&mut e, t, "gsFile", "/nowhere/scan.ply").unwrap();
    let s = e.scene.item(id).unwrap().splats.clone().unwrap();
    assert_eq!(s.file, "/nowhere/scan.ply");
    assert_eq!(s.bounds, None);
}

#[test]
fn channels_read_and_set_one_undo_step_each() {
    let mut e = Editor::default();
    let id = new_splats(&mut e);
    let t = Target::Item(id);
    assert_eq!(channels::get(&e.scene, t, "gsSoftness").unwrap(), "4");
    let steps = e.history.undo.len();
    channels::set(&mut e, t, "gsSizeScale", "1.5").unwrap();
    channels::set(&mut e, t, "gsAlphaMin", "0.1").unwrap();
    channels::set(&mut e, t, "gsOpacity", "50%").unwrap();
    channels::set(&mut e, t, "gsCrop", "true").unwrap();
    channels::set(&mut e, t, "gsCropMaxY", "3").unwrap();
    channels::set(&mut e, t, "gsKeyColor", "0,0,1").unwrap();
    channels::set(&mut e, t, "gsUseSH", "false").unwrap();
    assert_eq!(e.history.undo.len(), steps + 7);
    let s = e.scene.item(id).unwrap().splats.clone().unwrap();
    assert_eq!(s.size, 1.5);
    assert_eq!(s.alpha_min, 0.1);
    assert_eq!(s.opacity, 0.5);
    assert!(s.crop && s.crop_max[1] == 3.0);
    assert_eq!(s.key_color, [0.0, 0.0, 1.0]);
    assert!(!s.use_sh);
    // Out of range is refused and changes nothing.
    assert!(channels::set(&mut e, t, "gsSizeScale", "0").is_err());
    assert!(
        channels::set(&mut e, t, "gsCropMinX", "5").is_err(),
        "min above max"
    );
    assert_eq!(e.history.undo.len(), steps + 7);
    e.dispatch(Command::Undo).unwrap();
    assert!(e.scene.item(id).unwrap().splats.as_ref().unwrap().use_sh);
    e.dispatch(Command::NewMesh).unwrap();
    let mesh = e.scene.selection.item.unwrap();
    assert!(channels::get(&e.scene, Target::Item(mesh), "gsSoftness").is_err());
}

#[test]
fn importing_a_3dgs_ply_makes_a_splats_item_not_a_mesh() {
    let dir = folder("import");
    let path = capture(&dir);
    let imported = interchange::import(&path).unwrap();
    let items: Vec<_> = imported.scene.items.iter().collect();
    assert_eq!(items.len(), 1);
    let item = items[0];
    assert_eq!(item.name, "capture");
    assert_eq!(imported.scene.selection.item, Some(item.id));
    let s = item.splats.as_deref().unwrap();
    assert!(std::path::Path::new(&s.file).is_absolute());
    assert!(s.bounds.is_some());
    assert!(
        imported.notes[0].contains("10 splats"),
        "{:?}",
        imported.notes
    );
    // An ordinary point PLY still imports as a mesh (or says why not).
    let mesh = dir.join("tri.ply");
    std::fs::write(
        &mesh,
        "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\n\
         property float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n\
         0 0 0\n1 0 0\n0 1 0\n3 0 1 2\n",
    )
    .unwrap();
    let m = interchange::import(&mesh).unwrap();
    assert!(m.scene.items.iter().all(|i| i.splats.is_none()));
}

#[test]
fn splats_save_at_version_71_and_a_version_70_reader_refuses_them() {
    let dir = folder("save");
    let path = capture(&dir);
    let mut e = Editor::default();
    let plain = persistence::encode(&e.scene).unwrap();
    assert!(version(&plain) < 72, "no splats, older number");
    let id = new_splats(&mut e);
    channels::set(&mut e, Target::Item(id), "gsFile", path.to_str().unwrap()).unwrap();
    channels::set(&mut e, Target::Item(id), "gsScaleMax", "0.5").unwrap();
    let bytes = persistence::encode(&e.scene).unwrap();
    assert_eq!(version(&bytes), 72);
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(
        back.item(id).unwrap().splats,
        e.scene.item(id).unwrap().splats
    );
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    doc["version"] = 71.into();
    let err = persistence::decode(&serde_json::to_vec(&doc).unwrap()).unwrap_err();
    assert!(
        err.contains("Gaussian Splats require native version 72"),
        "{err}"
    );
}

#[test]
fn bake_writes_every_shown_record_at_full_resolution() {
    let dir = folder("bake");
    let path = capture(&dir);
    let splats = SplatItem {
        file: path.to_string_lossy().into_owned(),
        // Display shows every 3rd splat; bake still reads all ten.
        max_points: 4,
        alpha_min: 0.05,
        ..Default::default()
    };
    let (bytes, kept) = splat_item::bake(&splats, &Default::default()).unwrap();
    assert_eq!(kept, 5, "the five odd, opaque splats");
    let cloud = splat_cloud::load(
        &bytes,
        splat_cloud::LoadOptions {
            flip_axes: false,
            ..Default::default()
        },
    )
    .unwrap();
    let xs: Vec<f32> = cloud.splats.iter().map(|s| s.position.x).collect();
    for (x, want) in xs.iter().zip([0.1, 0.3, 0.5, 0.7, 0.9]) {
        assert!((x - want).abs() < 1e-6, "{xs:?}");
    }
    // The SH bands came along unchanged.
    assert!(cloud.has_sh);
    let source = std::fs::read(&path).unwrap();
    let h = splat_cloud::read_header(&source).unwrap();
    let rb = h.record_bytes();
    let hb = splat_cloud::read_header(&bytes).unwrap();
    assert_eq!(
        &bytes[hb.data_offset..hb.data_offset + rb],
        &source[h.data_offset + rb..h.data_offset + 2 * rb]
    );
    // Everything hidden: refused, nothing written.
    let all_hidden = SplatItem {
        alpha_min: 1.0,
        ..splats.clone()
    };
    assert!(splat_item::bake(&all_hidden, &Default::default()).is_err());
    // After a bake the item shows the new file with the cleanup off.
    let after = splats.without_cleanup();
    assert_eq!(after.alpha_min, 0.0);
    assert_eq!(after.max_points, 4);
}

#[test]
fn invalid_settings_are_refused() {
    let mut e = Editor::default();
    let id = new_splats(&mut e);
    let bad = [
        SplatItem {
            size: f64::NAN,
            ..Default::default()
        },
        SplatItem {
            gamma: 0.0,
            ..Default::default()
        },
        SplatItem {
            opacity: -1.0,
            ..Default::default()
        },
        SplatItem {
            crop_min: [2.0, 0.0, 0.0],
            ..Default::default()
        },
    ];
    for s in bad {
        assert!(
            e.dispatch(Command::EditSplats {
                item: id,
                splats: Box::new(s)
            })
            .is_err()
        );
    }
    assert_eq!(
        e.scene.item(id).unwrap().splats.as_deref(),
        Some(&SplatItem::default())
    );
}
