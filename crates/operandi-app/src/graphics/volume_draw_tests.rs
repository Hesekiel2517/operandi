//! A VDB Volume draws in the viewport (volume_gpu.rs), and geometry in
//! front of it hides it: the ray march stops at the meshes' depth.
use crate::camera::View;
use crate::*;
use operandi_core::channels::{self, Target};
use operandi_core::item_list::AddItemKind;

/// A 40 m square floor at height `y`, filling the view.
fn floor(y: f64) -> operandi_core::Mesh {
    let mut mesh = operandi_core::Mesh::default();
    for (x, z) in [(-20., -20.), (20., -20.), (20., 20.), (-20., 20.)] {
        mesh.vertices.push(DVec3::new(x, y, z));
    }
    mesh.faces.push(Face {
        vertices: vec![0, 3, 2, 1],
        uv: None,
        material: String::new(),
        smooth: false,
        part: None,
        material_label: None,
    });
    mesh
}

/// The Top view's picture of a floor at `y`, with or without the fixture
/// sphere volume (1.1 m across, at the origin).
fn picture(y: f64, volume: bool) -> Option<Vec<u8>> {
    let state = crate::performance_tests::headless_gpu()?;
    let ctx = Context::default();
    theme::install(&ctx);
    let mut a = Operandi::empty();
    a.viewport_gpu = Some(gpu::ViewportGpu::new(state));
    a.run(Command::NewMesh);
    a.editor.scene.active_mut().unwrap().mesh = floor(y).into();
    if volume {
        a.run(Command::AddItem(AddItemKind::Volume));
        let id = a.editor.scene.selection.item.unwrap();
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/volumes/sphere.vdb"
        );
        channels::set(&mut a.editor, Target::Item(id), "vdbFile", file).unwrap();
        // Unselected, so only the volume's smoke differs, not its box.
        a.editor.scene.selection.item = None;
        let v = a.editor.scene.item(id).unwrap().volume.clone().unwrap();
        let state = a.volumes.get_blocking(&v.source_key());
        assert!(
            matches!(state, Some(crate::volume_cache::VolumeState::Ready(_))),
            "the fixture reads"
        );
    }
    a.display.settings.drawing.grid = false;
    a.display.settings.drawing.grid_axes = false;
    a.camera.view = View::Top;
    a.camera.target = DVec3::ZERO;
    a.camera.distance = 3.;
    for _ in 0..3 {
        crate::tests::draw(&mut a, &ctx, vec2(600., 400.), vec![]);
    }
    let views = a.viewport_gpu.as_ref().unwrap().read_views();
    // The biggest view is the viewport (smaller ones are previews).
    views
        .into_iter()
        .max_by_key(|(_, [w, h], _)| w * h)
        .map(|(_, _, rgba)| rgba)
}

/// How many pixels differ between two pictures.
fn changed(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(p, q)| p.iter().zip(*q).any(|(x, y)| x.abs_diff(*y) > 2))
        .count()
}

#[test]
fn a_volume_draws_over_geometry_behind_it_and_not_through_geometry_in_front() {
    let Some(behind_off) = picture(-1., false) else {
        eprintln!("skipped: no graphics device");
        return;
    };
    let behind_on = picture(-1., true).unwrap();
    let pixels = behind_on.len() / 4;
    // The sphere covers roughly a fifth of the view's height.
    assert!(
        changed(&behind_off, &behind_on) > pixels / 100,
        "the smoke should show over the floor below it ({} of {pixels})",
        changed(&behind_off, &behind_on)
    );
    let front_off = picture(1., false).unwrap();
    let front_on = picture(1., true).unwrap();
    assert_eq!(
        changed(&front_off, &front_on),
        0,
        "the floor above the volume should hide it"
    );
}
