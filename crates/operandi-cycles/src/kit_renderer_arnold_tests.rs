//! Arnold through the Hydra kit (Hydra H6): the kit offers Arnold when
//! Autodesk's Arnold Hydra plug-in is installed on its plugin path, and
//! a snapshot of a red, lit cube renders with it. Arnold is closed source
//! and each user installs it, so these need the plug-in built
//! (`ARNOLD_SDK=<sdk> scripts/build-hydra-arnold.sh`, after
//! `scripts/build-hydra-helper.sh`); without it they say so and pass.
//! Without an Arnold licence Arnold draws a watermark, which these allow.
use super::*;
use operandi_core::camera_light::{LightKind, LightSettings};
use operandi_core::kit_folder::{self, KitState};
use operandi_core::kit_render::{self, KitRenderer};
use operandi_core::shader_tree::NodeKind;
use operandi_core::{Command, Editor, Mesh, Transform};
use std::path::PathBuf;

/// The built Hydra kit folder, when Arnold's plug-in is installed in it.
fn kit_with_arnold() -> Option<PathBuf> {
    let kits = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../development/hydra/kit");
    let plugin = kits
        .join("hydra/usd-plugins/hdArnold")
        .join("resources/plugInfo.json");
    let helper = kits.join(format!(
        "hydra/bin/{}/operandi-hydra{}",
        operandi_core::kit_manifest::this_platform(),
        std::env::consts::EXE_SUFFIX
    ));
    if helper.is_file() && plugin.is_file() {
        Some(kits)
    } else {
        eprintln!(
            "skipped: Arnold's Hydra plug-in isn't built \
             (ARNOLD_SDK=<sdk> scripts/build-hydra-arnold.sh)"
        );
        None
    }
}

fn arnold(kits: &std::path::Path, caches: &std::path::Path) -> KitRenderer {
    let mut state = KitState::default();
    state.enabled.insert("hydra".into());
    let report = kit_render::load(&kit_folder::discover(kits), &state, caches);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    report
        .renderers
        .into_iter()
        .find(|r| r.id == "hydra.arnold")
        .expect("the kit offers Arnold once its plug-in is installed")
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oc-arnold-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A red 1 m cube on the origin, lit by one directional light.
fn red_lit_cube() -> Editor {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    e.scene.active_mut().unwrap().mesh = Mesh::box_mesh(DVec3::ZERO, DVec3::ONE, 0).unwrap().into();
    e.scene
        .add_light(
            LightSettings::new(LightKind::Directional),
            Transform {
                rotation: DVec3::new(-50f64, 30., 0.).map(f64::to_radians),
                ..Default::default()
            },
        )
        .unwrap();
    for n in &mut e.scene.shader_tree.nodes {
        if let NodeKind::Material(m) = &mut n.kind {
            m.diffuse_color = [0.9, 0.1, 0.1];
        }
    }
    e
}

#[test]
fn the_hydra_kit_offers_arnold_with_its_settings() {
    let Some(kits) = kit_with_arnold() else {
        return;
    };
    let caches = temp("list");
    let renderer = arnold(&kits, &caches);
    assert_eq!(renderer.label, "Arnold (Hydra)");
    let keys: Vec<&str> = renderer.settings.iter().map(|s| s.key.as_str()).collect();
    for wanted in ["AA_samples", "GI_diffuse_depth"] {
        assert!(keys.contains(&wanted), "no {wanted} in {keys:?}");
    }
    assert!(
        renderer.outputs.iter().any(|o| o == "depth"),
        "{:?}",
        renderer.outputs
    );
    let _ = std::fs::remove_dir_all(&caches);
}

#[test]
fn the_hydra_kit_renders_a_red_lit_cube_with_arnold() {
    let Some(kits) = kit_with_arnold() else {
        return;
    };
    let out = temp("render");
    let renderer = arnold(&kits, &out.join("caches"));
    let e = red_lit_cube();
    let meshes = scene_meshes(&e.scene).unwrap();
    let view = View::perspective(DVec3::new(0., 0., 4.), DVec3::X, DVec3::Y, -DVec3::Z, 0.4);
    let settings = final_settings(&e.scene, 64, 48, view, &[]);
    let names = vec!["combined".to_owned()];
    let prepared = snapshot::prepare(&e.scene, &meshes, &settings, &names);
    let control = RenderControl::default();
    let image =
        kit_renderer::render(&renderer, prepared, &meshes, &settings, None, &control).unwrap();
    assert_eq!((image.width, image.height), (64, 48));
    // Not blank: the cube covers the centre and is lit.
    let centre = &image.rgba[(24 * 64 + 32) * 4..(24 * 64 + 32) * 4 + 4];
    assert!(centre[3] > 0.99, "the cube covers the centre: {centre:?}");
    // The material's base colour comes through: red, not grey.
    assert!(
        centre[0] > 0.05 && centre[0] > 3. * centre[1] && centre[0] > 3. * centre[2],
        "the cube is red: {centre:?}"
    );
    let _ = std::fs::remove_dir_all(&out);
}

/// A live session draws with Arnold too, red, and follows the camera.
/// Ignored: the first picture comes (red, with depth), but after a camera
/// move Arnold renders the new view (its log says so) while the colour
/// buffer the helper reads stays empty, so the view would go blank. Until
/// that's found, the 3D view's live mode stays Storm only (Hydra H6,
/// SPEC question HYD-H6-Q1). Run with
/// `cargo test --workspace -- a_live_arnold --ignored`.
#[test]
#[ignore]
fn a_live_arnold_session_draws_the_red_cube_and_follows_the_camera() {
    use operandi_core::kit_live::{LiveFrame, LiveSession, LiveState, LiveView};
    use std::time::{Duration, Instant};
    let Some(kits) = kit_with_arnold() else {
        return;
    };
    let caches = temp("live");
    let renderer = arnold(&kits, &caches);
    let e = red_lit_cube();
    let view_from = |x: f64| LiveView {
        width: 64,
        height: 48,
        eye: [x, 0., 4.],
        right: [1., 0., 0.],
        up: [0., 1., 0.],
        forward: [0., 0., -1.],
        orthographic: false,
        half: [0.4 * 64. / 48., 0.4],
        near: 0.1,
        far: 0.,
    };
    // Arnold checks for a licence before its first picture (about 10 s
    // without one), then draws progressively. A frame other than
    // `unlike`, for `view_seq` or later, with the cube covering the centre.
    let frame_for = |s: &mut LiveSession, view_seq: u64, unlike: &Vec<u8>| -> LiveFrame {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if let LiveState::Exited(why) = s.state() {
                panic!("the helper stopped: {why}");
            }
            if let Some(f) = s.take_frame()
                && f.view_seq >= view_seq
                && f.colour(32, 24)[3] > 250
                && f.rgba != *unlike
            {
                return f;
            }
            assert!(Instant::now() < until, "no picture ({:?})", s.last_error());
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let view = View::perspective(DVec3::new(0., 0., 4.), DVec3::X, DVec3::Y, -DVec3::Z, 0.4);
    let mut s = LiveSession::start(&renderer).unwrap();
    s.send_scene(snapshot::live(&e.scene, view, 64, 48).unwrap())
        .unwrap();
    s.send_view(&view_from(0.));
    let first = frame_for(&mut s, 1, &Vec::new());
    let centre = first.colour(32, 24);
    assert!(
        centre[0] > 20 && u32::from(centre[0]) > 2 * u32::from(centre[1]),
        "the cube is red: {centre:?}"
    );
    s.send_view(&view_from(0.8));
    // Arnold restarts after the move: a new picture comes.
    let moved = frame_for(&mut s, 2, &first.rgba);
    let d = moved.distance(32, 24);
    assert!(d > 3. && d < 5., "Arnold's depth reaches the view: {d}");
    drop(s);
    let _ = std::fs::remove_dir_all(&caches);
}
