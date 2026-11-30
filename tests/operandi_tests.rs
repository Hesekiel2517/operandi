// Operandi-side test of the kit: a real editor, its AE_Export group, keys
// and the sample query, through the kit's own Python. It needs Operandi's
// test helpers, so it runs from an Operandi checkout: put this kit at
// examples/kits/ae_export, append this file to
// crates/operandi-python/src/tests.rs and run
//   PYO3_PYTHON=$(command -v python3) cargo test -p operandi-python --features python -- ae_export
//
// MIT, (c) 2026 Leonard Billeke. See LICENSE.

/// The kit exports the AE_Export group's camera and Group Locator with
/// their keys: the locator's move and the camera's lens change reach the
/// script, the items outside the group don't; gltf:true writes the
/// scene's .glb beside it.
#[test]
fn the_ae_export_kit_writes_the_groups_keys() {
    let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/kits/ae_export");
    let out_dir = std::env::temp_dir().join(format!("ae_export_test_{}", std::process::id()));
    std::fs::create_dir_all(&out_dir).unwrap();
    let mut e = Editor::default();
    let line = |e: &mut Editor, l: &str| {
        operandi_core::command_line::run_line(e, l)
            .expect("a command")
            .unwrap_or_else(|err| panic!("{l}: {err}"));
    };
    line(&mut e, "item.create camera");
    let cam = e.scene.selection.item.expect("camera");
    let loc = e.scene.add_group_locator().expect("locator");
    let other = e.scene.add_group_locator().expect("locator");
    // A child of the exported locator, through an item that isn't exported.
    let middle = e.scene.add_group_locator().expect("locator");
    let child = e.scene.add_group_locator().expect("locator");
    e.scene.item_mut(middle).unwrap().parent = Some(loc);
    e.scene.item_mut(child).unwrap().parent = Some(middle);
    line(&mut e, "operandi.time.set frame:0");
    line(&mut e, &format!("transform.channel name:pos.X value:0 item:{loc}"));
    line(&mut e, &format!("item.channel name:focalLength value:0.05 item:{cam}"));
    line(&mut e, &format!("operandi.key.set channels:{loc}:pos.X,{cam}:focalLength"));
    line(&mut e, "operandi.time.set frame:10");
    line(&mut e, &format!("transform.channel name:pos.X value:2 item:{loc}"));
    line(&mut e, &format!("item.channel name:focalLength value:0.025 item:{cam}"));
    line(&mut e, &format!("operandi.key.set channels:{loc}:pos.X,{cam}:focalLength"));
    // A mesh outside the group, so the scene's .glb has something in it.
    line(&mut e, "mesh.new");
    e.set_mesh_data(
        None,
        vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
        Some(vec![vec![0, 1, 2]]),
    )
    .unwrap();
    let jsx = out_dir.join("shot.jsx");
    ok(
        &mut e,
        &format!(
            "import sys, types\nsys.path.insert(0, {:?})\nimport ae_export as kit\n\
             kit.start(types.SimpleNamespace(id='ae_export', folder={:?}))\n\
             kit.addToGroup(items='{cam},{loc}')\nkit.addToGroup(items='{child}')\n\
             print(kit.export(path={:?}, start=0, end=10, scale=100, gltf=True))",
            kit.join("python").display().to_string(),
            out_dir.display().to_string(),
            jsx.display().to_string(),
        ),
    );
    let text = std::fs::read_to_string(&jsx).expect("the .jsx");
    let data = text
        .split("var D = ")
        .nth(1)
        .and_then(|t| t.split(";\napp.beginUndoGroup").next())
        .expect("the data");
    let d: serde_json::Value = serde_json::from_str(data).expect("json");
    let layers = d["layers"].as_array().expect("layers");
    assert_eq!(layers.len(), 3, "{d}");
    // The group was made by the kit's command, one undo step each.
    let g = e.scene.groups.iter().find(|g| g.name == "AE_Export").expect("group");
    assert_eq!(e.scene.group_members(g.id), vec![cam, loc, child]);
    // The child hangs from the exported locator in After Effects.
    let kid = layers.iter().find(|l| l["id"] == serde_json::json!(child)).expect("child");
    assert_eq!(kid["parent"], serde_json::json!(loc), "{kid}");
    assert!(!text.contains(&format!("\"id\":{other},")), "the item outside the group stayed out");
    let by_kind = |k: &str| layers.iter().find(|l| l["kind"] == k).expect(k);
    let root = layers.iter().find(|l| l["id"] == serde_json::json!(loc)).expect("null");
    let pos = root["tracks"]["position"].as_array().unwrap().clone();
    assert_eq!(pos.len(), 11);
    let width = d["width"].as_f64().unwrap();
    let x = |n: usize| pos[n][0].as_f64().unwrap();
    // Relative to the comp's centre, which After Effects adds.
    let _ = width;
    assert!(x(0).abs() < 1e-6, "{d}");
    assert!((x(10) - 200.0).abs() < 1e-6, "{d}");
    // The child moves with its parent: its own position stays put.
    let kp = kid["tracks"]["position"].as_array().unwrap();
    assert_eq!(kp[0], kp[10], "{kid}");
    // Half the focal length, half the zoom.
    let zoom = by_kind("camera")["tracks"]["zoom"].as_array().unwrap().clone();
    let (z0, z10) = (zoom[0].as_f64().unwrap(), zoom[10].as_f64().unwrap());
    assert!((z0 / z10 - 2.0).abs() < 1e-3, "zoom {z0} -> {z10}");
    // The scene as .glb beside it, for After Effects' 3D model import.
    assert!(out_dir.join("shot.glb").exists(), "the .glb");
    let _ = std::fs::remove_dir_all(&out_dir);
}
