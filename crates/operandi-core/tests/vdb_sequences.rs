//! VDB sequences (volume_sequence.rs): picking one numbered file finds the
//! others beside it, the volume shows the file for the scene's frame (held
//! at the ends, a gap shows the file before it), Frame Offset shifts it,
//! Sequence turns off and on, and it all saves and reopens.
use operandi_core::channels::{self, Target};
use operandi_core::item_list::AddItemKind;
use operandi_core::volume_sequence::{self, split_number};
use operandi_core::*;
use std::path::{Path, PathBuf};

/// A fresh folder holding `names`, each a copy of the sphere fixture.
fn folder(tag: &str, names: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("operandi-vdb-seq-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sphere = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/volumes/sphere.vdb");
    for n in names {
        std::fs::copy(&sphere, dir.join(n)).unwrap();
    }
    dir
}

fn path(dir: &Path, name: &str) -> String {
    dir.join(name).to_str().unwrap().to_owned()
}

fn new_volume(e: &mut Editor, file: &str) -> u64 {
    e.dispatch(Command::AddItem(AddItemKind::Volume)).unwrap();
    let id = e.scene.selection.item.unwrap();
    channels::set(e, Target::Item(id), "vdbFile", file).unwrap();
    id
}

fn volume(e: &Editor, id: u64) -> volume::Volume {
    e.scene.item(id).unwrap().volume.as_deref().unwrap().clone()
}

#[test]
fn the_frame_number_is_the_last_digits_in_the_name() {
    assert_eq!(
        split_number("/a/b2/smoke_v3.0012.vdb"),
        Some(("/a/b2/smoke_v3.", "0012", ".vdb"))
    );
    assert_eq!(
        split_number("C:\\x\\fire12.vdb"),
        Some(("C:\\x\\fire", "12", ".vdb"))
    );
    assert_eq!(
        split_number("/a/7/smoke.vdb"),
        None,
        "a folder's digits don't count"
    );
}

#[test]
fn picking_one_padded_file_plays_the_sequence_and_holds_its_ends() {
    let dir = folder(
        "padded",
        &[
            "smoke.0001.vdb",
            "smoke.0002.vdb",
            "smoke.0003.vdb",
            "other.0004.vdb",
        ],
    );
    let mut e = Editor::default();
    let id = new_volume(&mut e, &path(&dir, "smoke.0002.vdb"));
    let v = volume(&e, id);
    let seq = v.sequence.clone().expect("found the sequence");
    assert_eq!((seq.first, seq.last, seq.padding, seq.len()), (1, 3, 4, 3));
    assert_eq!(v.file_at(1), path(&dir, "smoke.0001.vdb"));
    assert_eq!(v.file_at(3), path(&dir, "smoke.0003.vdb"));
    assert_eq!(v.file_at(-5), path(&dir, "smoke.0001.vdb"), "held before");
    assert_eq!(v.file_at(99), path(&dir, "smoke.0003.vdb"), "held after");
    // Frame Offset: 1 shows file 2 at frame 1; one undo step.
    channels::set(&mut e, Target::Item(id), "vdbFrameOffset", "1").unwrap();
    assert_eq!(volume(&e, id).file_at(1), path(&dir, "smoke.0002.vdb"));
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(volume(&e, id).sequence.unwrap().offset, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unpadded_numbers_and_gaps() {
    let dir = folder(
        "gaps",
        &["fire_8.vdb", "fire_9.vdb", "fire_10.vdb", "fire_12.vdb"],
    );
    let mut e = Editor::default();
    let id = new_volume(&mut e, &path(&dir, "fire_9.vdb"));
    let v = volume(&e, id);
    let seq = v.sequence.clone().unwrap();
    assert_eq!((seq.first, seq.last, seq.padding, seq.len()), (8, 12, 0, 4));
    assert_eq!(v.file_at(10), path(&dir, "fire_10.vdb"));
    assert_eq!(
        v.file_at(11),
        path(&dir, "fire_10.vdb"),
        "a gap shows the file before"
    );
    assert_eq!(v.file_at(12), path(&dir, "fire_12.vdb"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_lone_file_is_no_sequence_and_sequence_turns_off_and_on() {
    let dir = folder(
        "lone",
        &["cloud.0001.vdb", "smoke.0001.vdb", "smoke.0002.vdb"],
    );
    let mut e = Editor::default();
    let lone = new_volume(&mut e, &path(&dir, "cloud.0001.vdb"));
    assert_eq!(volume(&e, lone).sequence, None);
    assert!(channels::set(&mut e, Target::Item(lone), "vdbSequence", "true").is_err());
    let id = new_volume(&mut e, &path(&dir, "smoke.0002.vdb"));
    channels::set(&mut e, Target::Item(id), "vdbSequence", "false").unwrap();
    let v = volume(&e, id);
    assert_eq!(v.sequence, None);
    assert_eq!(
        v.file_at(1),
        path(&dir, "smoke.0002.vdb"),
        "the picked file at every frame"
    );
    channels::set(&mut e, Target::Item(id), "vdbSequence", "true").unwrap();
    assert!(volume(&e, id).sequence.is_some());
    assert_eq!(
        volume_sequence::detect(&path(&dir, "missing.0001.vdb")),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_sequence_saves_and_reopens() {
    let dir = folder("save", &["s.001.vdb", "s.002.vdb"]);
    let mut e = Editor::default();
    let id = new_volume(&mut e, &path(&dir, "s.001.vdb"));
    channels::set(&mut e, Target::Item(id), "vdbFrameOffset", "-3").unwrap();
    let bytes = persistence::encode(&e.scene).unwrap();
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(
        back.item(id).unwrap().volume,
        e.scene.item(id).unwrap().volume
    );
    assert_eq!(volume(&e, id).sequence.unwrap().offset, -3);
    let _ = std::fs::remove_dir_all(&dir);
}
