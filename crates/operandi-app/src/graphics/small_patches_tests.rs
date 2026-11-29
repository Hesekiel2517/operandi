//! A big scene draws every smooth mesh that can as patches, however small
//! (subdivision_view.rs `plan`; big-scene-perf, 2026-11-29): a film set is
//! thousands of small Subdivision meshes, whose stored surfaces took tens
//! of gigabytes. Items showing one mesh share one set of patches, and only
//! the meshes being edited keep an evaluated surface.
use super::*;
use operandi_core::Shared;
use operandi_core::subdivision::{PATCH_MIN_PIECES, Toggle};
use std::sync::Arc;

/// A Subdivision sheet of `n` × `n` quads.
fn sheet(n: u32) -> operandi_core::Mesh {
    let mut mesh = operandi_core::Mesh::default();
    for j in 0..=n {
        for i in 0..=n {
            let (x, y) = (i as f64 / n as f64 - 0.5, j as f64 / n as f64 - 0.5);
            mesh.vertices
                .push(DVec3::new(x, y, 0.1 * (x * 9.).sin() * (y * 7.).cos()));
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = j * (n + 1) + i;
            mesh.faces.push(Face {
                vertices: vec![a, a + 1, a + n + 2, a + n + 1],
                uv: None,
                material: String::new(),
                smooth: true,
                part: None,
                material_label: None,
            });
        }
    }
    operandi_core::subdivision::toggle(&mesh, &[], Toggle::Subdivision).unwrap()
}

/// `count` items showing the one `mesh`, side by side.
fn instances(a: &mut Operandi, mesh: &Shared<operandi_core::Mesh>, count: usize) -> Vec<u64> {
    (0..count)
        .map(|k| {
            a.run(Command::NewMesh);
            let item = a.editor.scene.active_mut().unwrap();
            item.mesh = mesh.clone().into();
            item.transform.translation.x = 1.2 * k as f64;
            item.id
        })
        .collect()
}

/// Nine 60 × 60 sheets at level 2: 57,600 smooth pieces each, together
/// just over the line from which a scene is a big one.
const SHEETS: usize = 9;
fn sheets(a: &mut Operandi) -> Vec<u64> {
    let mesh = Shared::new(sheet(60));
    let ids = instances(a, &mesh, SHEETS);
    let each = operandi_core::subdivision::display_pieces(&mesh, &Default::default());
    assert!(each < PATCH_MIN_PIECES / 5, "each is a small mesh");
    assert!(each * SHEETS as u64 >= PATCH_MIN_PIECES);
    assert!(each * (SHEETS as u64 - 1) < PATCH_MIN_PIECES);
    ids
}

fn item(a: &Operandi, id: u64) -> &operandi_core::Item {
    a.editor.scene.items.iter().find(|i| i.id == id).unwrap()
}

/// `plan` for a frame showing the first `shown` of `ids`.
fn plan(a: &Operandi, frame: u64, ids: &[u64], shown: usize, kept: &[u64]) {
    a.subdivision_cache.plan(
        frame,
        ids[..shown].iter().map(|&id| item(a, id)),
        kept.iter().copied(),
        false,
        false,
    );
}

#[test]
fn a_big_scene_draws_its_small_smooth_meshes_as_patches() {
    let mut a = Operandi::empty();
    let ids = sheets(&mut a);
    let cache = &a.subdivision_cache;
    // One short of the line: each mesh keeps the stored surface.
    plan(&a, 1, &ids, SHEETS - 1, &[]);
    assert!(!cache.lean());
    assert!(cache.patches(item(&a, ids[0])).is_none());
    // Over it: every one draws as patches.
    plan(&a, 2, &ids, SHEETS, &[]);
    assert!(cache.lean());
    for &id in &ids {
        assert!(cache.patches(item(&a, id)).is_some());
    }
    // It stays a big scene until a fifth under the line, so a scene near
    // the line doesn't switch back and forth.
    plan(&a, 3, &ids, SHEETS - 1, &[]);
    assert!(cache.lean());
    plan(&a, 4, &ids, SHEETS - 3, &[]);
    assert!(!cache.lean());
    assert!(cache.patches(item(&a, ids[0])).is_none());
    // A procedural layer can't be drawn on patches yet: the size rule
    // stays per mesh.
    cache.plan(
        5,
        ids.iter().map(|&id| item(&a, id)),
        std::iter::empty(),
        true,
        false,
    );
    assert!(!cache.lean());
    // A view that reads stored surfaces (shadows, a see-through
    // override): the scene is still a big one, but the memory watch
    // weighs its unbuilt meshes as stored until two frames after.
    let all = || ids.iter().map(|&id| item(&a, id));
    cache.plan(6, all(), std::iter::empty(), false, false);
    assert!(cache.lean() && cache.patched());
    cache.plan(7, all(), std::iter::empty(), false, true);
    cache.plan(7, all(), std::iter::empty(), false, false);
    assert!(cache.lean() && !cache.patched());
    cache.plan(8, all(), std::iter::empty(), false, false);
    assert!(!cache.patched());
    cache.plan(9, all(), std::iter::empty(), false, false);
    assert!(cache.patched());
}

#[test]
fn a_mesh_with_locked_polygons_keeps_the_stored_surface() {
    let mut a = Operandi::empty();
    let ids = sheets(&mut a);
    let locked = ids[4];
    let entry = a
        .editor
        .scene
        .items
        .iter_mut()
        .find(|i| i.id == locked)
        .unwrap();
    entry.elements.locked.faces.insert(3);
    plan(&a, 1, &ids, SHEETS, &[]);
    let cache = &a.subdivision_cache;
    assert!(cache.lean());
    assert!(cache.patches(item(&a, locked)).is_none());
    assert!(cache.patches(item(&a, ids[0])).is_some());
}

#[test]
fn items_showing_one_mesh_share_one_set_of_patches() {
    let mut a = Operandi::empty();
    let ids = sheets(&mut a);
    plan(&a, 1, &ids, SHEETS, &[]);
    let nets: Vec<_> = ids
        .iter()
        .map(|&id| a.subdivision_cache.patches(item(&a, id)).unwrap())
        .collect();
    assert!(nets.iter().all(|n| Arc::ptr_eq(n, &nets[0])));
    assert_eq!(a.subdivision_cache.patch_builds(), 1);

    // One of them edited (a point moved): it gets its own, updated near
    // the point as a drag always is, and the others keep theirs.
    let moved = |a: &mut Operandi, id: u64, by: f64| {
        let entry = a
            .editor
            .scene
            .items
            .iter_mut()
            .find(|i| i.id == id)
            .unwrap();
        let mut mesh = (*entry.mesh).clone();
        mesh.vertices[70].z += by;
        mesh
    };
    let updates = a.subdivision_cache.updates();
    let mesh = moved(&mut a, ids[3], 0.1);
    let entry = a.editor.scene.items.iter_mut().find(|i| i.id == ids[3]);
    entry.unwrap().mesh = mesh.into();
    let own = a.subdivision_cache.patches(item(&a, ids[3])).unwrap();
    assert!(!Arc::ptr_eq(&own, &nets[0]));
    assert_eq!(a.subdivision_cache.patch_builds(), 1);
    assert_eq!(a.subdivision_cache.updates(), updates + 1);
    let fresh = operandi_core::subdivision::patches::build(&item(&a, ids[3]).mesh, 2).unwrap();
    assert!(own.controls == fresh.controls, "as a full build gives");
    let other = a.subdivision_cache.patches(item(&a, ids[4])).unwrap();
    assert!(Arc::ptr_eq(&other, &nets[0]));
    assert!(other.controls != fresh.controls);

    // Two items moved to the very same new mesh (instances edited
    // together): updated once, shared again.
    let mesh = Shared::new(moved(&mut a, ids[5], 0.2));
    for id in [ids[5], ids[6]] {
        let entry = a.editor.scene.items.iter_mut().find(|i| i.id == id);
        entry.unwrap().mesh = mesh.clone().into();
    }
    let first = a.subdivision_cache.patches(item(&a, ids[5])).unwrap();
    let second = a.subdivision_cache.patches(item(&a, ids[6])).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(a.subdivision_cache.updates(), updates + 2);
    assert_eq!(a.subdivision_cache.patch_builds(), 1);
}

#[test]
fn only_the_meshes_being_edited_keep_an_evaluated_surface() {
    let mut a = Operandi::empty();
    let ids = sheets(&mut a);
    let cache = &a.subdivision_cache;
    let kept = [ids[0]];
    plan(&a, 1, &ids, SHEETS, &kept);
    for &id in &ids {
        cache.patches(item(&a, id)).unwrap();
    }
    // Picking and hiding ask through `smooth`: the edited mesh has its
    // surface made, the others go by their cage.
    assert!(cache.smooth(item(&a, ids[0])).is_some());
    assert!(cache.smooth(item(&a, ids[1])).is_none());
    assert_eq!(cache.full_builds(), 1);
    // The rollover asks for one outright (the pointer rests on it): made,
    // held while it is asked for, and let go once nobody does.
    assert!(cache.get(item(&a, ids[2])).is_some());
    assert_eq!(cache.full_builds(), 2);
    plan(&a, 2, &ids, SHEETS, &kept);
    assert!(cache.smooth(item(&a, ids[2])).is_some(), "still held");
    plan(&a, 3, &ids, SHEETS, &kept);
    assert!(cache.smooth(item(&a, ids[2])).is_none(), "let go");
    assert!(cache.smooth(item(&a, ids[0])).is_some());
    assert_eq!(cache.full_builds(), 2, "the edited mesh kept its own");
    // The same frame planned again (a second view) lets nothing go.
    assert!(cache.get(item(&a, ids[2])).is_some());
    plan(&a, 3, &ids, SHEETS, &kept);
    plan(&a, 3, &ids, SHEETS, &kept);
    assert!(cache.smooth(item(&a, ids[2])).is_some());
}

#[test]
fn picking_makes_a_surface_only_for_the_mesh_being_edited() {
    let mut a = Operandi::empty();
    let ids = sheets(&mut a);
    plan(&a, 1, &ids, SHEETS, &[ids[0]]);
    a.surface_cache.get(&a.editor.scene, &a.subdivision_cache);
    assert_eq!(a.subdivision_cache.full_builds(), 1);
    let parts = a.surface_cache.part_builds();
    assert_eq!(parts, SHEETS as u64);
    // Another mesh becomes the one edited: its part is built again, on
    // its surface now, and so is the part of the one no longer edited.
    plan(&a, 2, &ids, SHEETS, &[ids[1]]);
    a.surface_cache.get(&a.editor.scene, &a.subdivision_cache);
    assert_eq!(a.surface_cache.part_builds(), parts + 2);
    assert_eq!(a.subdivision_cache.full_builds(), 2);
    // Nothing changed: the surface is the one held.
    plan(&a, 3, &ids, SHEETS, &[ids[1]]);
    let builds = a.surface_cache.builds();
    a.surface_cache.get(&a.editor.scene, &a.subdivision_cache);
    assert_eq!(a.surface_cache.builds(), builds);
}

#[test]
fn the_memory_watch_counts_patches_lighter_than_their_triangles() {
    let mut a = Operandi::empty();
    let ids = sheets(&mut a);
    let resident = crate::gpu_scene::Resident::default();
    let it = item(&a, ids[0]);
    // 3,600 quads: 16 pieces of two triangles each stored, or four
    // patches each, a quarter of a triangle's weight a patch.
    assert_eq!(resident.triangles(it), (3_600 * 16 * 2, false));
    assert_eq!(resident.weight(it, false, 1), (3_600 * 16 * 2, false));
    assert_eq!(resident.weight(it, true, 1), (3_600, false));
    // Nine items showing it: a ninth of the patches each, and the looks
    // and placement each adds of its own.
    assert_eq!(resident.weight(it, true, 9), (400 + 3_600 / 12 + 2, false));
    // Outside a big scene nothing is shared.
    assert_eq!(resident.weight(it, false, 9), (3_600 * 16 * 2, false));
}

/// The whole frame on a real (headless) card: nine small sheets of one
/// mesh draw as patches from one build, no evaluated surface is made for
/// those nobody edits, and the picture is the stored one's.
#[test]
fn a_big_scene_draws_through_patches_and_makes_no_stored_surfaces() {
    let picture = |patches: bool| {
        let state = super::performance_tests::headless_gpu()?;
        crate::subd_gpu::set_off(!patches);
        let ctx = Context::default();
        theme::install(&ctx);
        let mut a = Operandi::empty();
        a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
        a.selection_preferences.selection_xray = 0;
        // The sheets' cage polygons are under two points across here.
        // Patch wire fades by the cage edge's length and the stored
        // surface's traced cage edges never fade (subd_gpu.rs
        // `vs_patch_edge`), so the surfaces are compared with Fade
        // Wireframe on Small Polygons off.
        a.viewport_preferences.fade_small_wire = false;
        let ids = sheets(&mut a);
        // Nothing selected but the last made (the mesh being edited).
        a.camera.view = crate::camera::View::Perspective;
        a.frame(false);
        a.camera.yaw += 0.4;
        a.camera.pitch -= 0.3;
        for _ in 0..3 {
            super::tests::draw(&mut a, &ctx, vec2(900., 600.), vec![]);
        }
        crate::subd_gpu::set_off(false);
        let gpu = a.viewport_gpu.as_ref().unwrap();
        if patches {
            assert_eq!(gpu.patched_items(), SHEETS);
            assert_eq!(a.subdivision_cache.patch_builds(), 1);
            // None but the mesh being edited (the last made): its point
            // dots sit on its surface.
            assert!(a.subdivision_cache.full_builds() <= 1);
        } else {
            assert_eq!(gpu.patched_items(), 0);
        }
        let _ = ids;
        let (_, size, rgba) = gpu.read_views().into_iter().next()?;
        // For a person to look at, when OPERANDI_CAPTURE_DIR is set.
        if let Ok(dir) = std::env::var("OPERANDI_CAPTURE_DIR")
            && let Some(image) = image::RgbaImage::from_raw(size[0], size[1], rgba.clone())
        {
            let name = if patches { "patches" } else { "stored" };
            let _ = image.save(std::path::Path::new(&dir).join(format!("big scene {name}.png")));
        }
        Some(rgba)
    };
    let (Some(new), Some(old)) = (picture(true), picture(false)) else {
        println!("no graphics device");
        return;
    };
    let differ = new
        .chunks(4)
        .zip(old.chunks(4))
        .filter(|(p, q)| p.iter().zip(*q).any(|(a, b)| a.abs_diff(*b) > 24))
        .count();
    let drawn = old.chunks(4).filter(|p| p[3] > 0).count();
    assert!(drawn > 20_000, "the sheets weren't drawn: {drawn} pixels");
    assert!(
        differ * 100 < drawn,
        "{differ} of {drawn} pixels differ by more than 24/255"
    );
}

/// The sheets on a graphics card, looked at from above one corner.
fn staged() -> Option<(Operandi, Context, Vec<u64>)> {
    let state = super::performance_tests::headless_gpu()?;
    let ctx = Context::default();
    theme::install(&ctx);
    let mut a = Operandi::empty();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    a.selection_preferences.selection_xray = 0;
    let ids = sheets(&mut a);
    a.camera.view = crate::camera::View::Perspective;
    a.frame(false);
    a.camera.yaw += 0.4;
    a.camera.pitch -= 0.3;
    Some((a, ctx, ids))
}

fn drawn(a: &mut Operandi, ctx: &Context) -> Vec<u8> {
    for _ in 0..3 {
        super::tests::draw(a, ctx, vec2(900., 600.), vec![]);
    }
    let gpu = a.viewport_gpu.as_ref().unwrap();
    let (_, _, rgba) = gpu.read_views().into_iter().next().unwrap();
    rgba
}

/// A bump raised in the middle of `id`'s mesh (the same polygons, moved,
/// as a drag leaves them).
fn bumped(a: &Operandi, id: u64, by: f64) -> operandi_core::Mesh {
    let mut mesh = (*item(a, id).mesh).clone();
    for j in 25..=35 {
        for i in 25..=35 {
            mesh.vertices[j * 61 + i].z += by;
        }
    }
    mesh
}

/// One item moved alone, then two moved together to one new mesh.
fn edit(a: &mut Operandi, ids: &[u64]) {
    let set = |a: &mut Operandi, id: u64, mesh: &Shared<operandi_core::Mesh>| {
        let entry = a.editor.scene.items.iter_mut().find(|i| i.id == id);
        entry.unwrap().mesh = mesh.clone().into();
    };
    let alone = Shared::new(bumped(a, ids[3], 0.3));
    set(a, ids[3], &alone);
    let together = Shared::new(bumped(a, ids[5], -0.3));
    set(a, ids[5], &together);
    set(a, ids[6], &together);
}

/// On the card too, items showing one mesh share its patches: they are
/// sent once. An item whose mesh moves away gets lists of its own and
/// leaves the others' alone; items moved together share the new ones. The
/// picture is the one the same scene draws when made that way from
/// nothing.
#[test]
fn items_showing_one_mesh_send_its_patches_to_the_card_once() {
    let Some((mut a, ctx, ids)) = staged() else {
        println!("no graphics device");
        return;
    };
    let before = drawn(&mut a, &ctx);
    let uploads = |a: &Operandi| a.viewport_gpu.as_ref().unwrap().patch_net_uploads();
    assert_eq!(a.viewport_gpu.as_ref().unwrap().patched_items(), SHEETS);
    assert_eq!(uploads(&a), 1, "nine items, one mesh");

    edit(&mut a, &ids);
    let after = drawn(&mut a, &ctx);
    assert_eq!(
        uploads(&a),
        3,
        "one more for the lone item, one for the pair"
    );
    assert!(after != before, "the bumps show");

    let (mut b, ctx, ids) = staged().unwrap();
    edit(&mut b, &ids);
    let fresh = drawn(&mut b, &ctx);
    assert_eq!(uploads(&b), 3);
    let differ = after
        .chunks(4)
        .zip(fresh.chunks(4))
        .filter(|(p, q)| p != q)
        .count();
    assert_eq!(
        differ, 0,
        "{differ} pixels differ from a scene made that way"
    );

    // The lone item dragged on: nobody else draws from its lists, so they
    // are rewritten where they changed, not sent again.
    let mesh = Shared::new(bumped(&a, ids[3], 0.2));
    let entry = a.editor.scene.items.iter_mut().find(|i| i.id == ids[3]);
    entry.unwrap().mesh = mesh.into();
    let dragged = drawn(&mut a, &ctx);
    assert_eq!(uploads(&a), 3);
    assert!(dragged != after);
}
