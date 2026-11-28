//! Render passes (render_passes.rs): pass groups of channels, passes that
//! store overrides, one active pass per group, edits while active going
//! into the pass, undo, save/reopen at native version 69.
use glam::DVec3;
use operandi_core::render_passes::ChannelAddr;
use operandi_core::*;

fn line(e: &mut Editor, text: &str) -> Result<Option<String>> {
    command_line::run_line(e, text).expect("a headless command line")
}
fn ok(e: &mut Editor, text: &str) {
    line(e, text).unwrap_or_else(|err| panic!("{text}: {err}"));
}
fn version(bytes: &[u8]) -> u64 {
    let doc: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    doc["version"].as_u64().unwrap()
}

/// A mesh at x = 1 and a pass group "Looks" with its pos.X and visible,
/// passes Left (x = -5), Hidden (visible off) and Plain (stores nothing).
fn scene() -> (Editor, u64, u64) {
    let mut e = Editor::default();
    e.dispatch(Command::NewMesh).unwrap();
    let a = e.scene.active().unwrap().id;
    e.scene.item_mut(a).unwrap().transform.translation = DVec3::new(1., 0., 0.);
    ok(
        &mut e,
        &format!("operandi.passGroup.create name:Looks channels:{a}:pos.X,{a}:visible"),
    );
    let g = e.scene.current_pass_group().unwrap().id;
    for name in ["Left", "Hidden", "Plain"] {
        ok(&mut e, &format!("operandi.pass.create name:{name}"));
    }
    ok(
        &mut e,
        &format!("operandi.pass.setValue pass:Left channel:{a}:pos.X value:-5"),
    );
    ok(
        &mut e,
        &format!("operandi.pass.setValue pass:Hidden channel:{a}:visible value:No"),
    );
    (e, a, g)
}
fn x(e: &Editor, a: u64) -> f64 {
    e.scene.item(a).unwrap().transform.translation.x
}
fn visible(e: &Editor, a: u64) -> String {
    render_passes::read(&e.scene, &ChannelAddr::item(a, "visible")).unwrap()
}
fn pass(e: &Editor, g: u64, name: &str) -> u64 {
    e.scene
        .pass_group(g)
        .unwrap()
        .passes
        .iter()
        .find(|p| p.name == name)
        .unwrap()
        .id
}

#[test]
fn storing_values_in_inactive_passes_leaves_the_scene_alone() {
    let (e, a, g) = scene();
    assert_eq!(x(&e, a), 1.);
    assert_eq!(visible(&e, a), "Default");
    let group = e.scene.pass_group(g).unwrap();
    assert_eq!(group.active, None);
    let left = pass(&e, g, "Left");
    let plain = pass(&e, g, "Plain");
    let px = ChannelAddr::item(a, "pos.X");
    assert_eq!(group.value(&e.scene, left, &px), Some(("-5".into(), true)));
    // Plain stores nothing: it shows the base and says so.
    assert_eq!(group.value(&e.scene, plain, &px), Some(("1".into(), false)));
}

#[test]
fn activating_switches_values_and_deactivating_puts_the_base_back() {
    let (mut e, a, g) = scene();
    let steps = e.history.undo.len();
    ok(&mut e, "operandi.pass.activate pass:Left");
    assert_eq!(e.history.undo.len(), steps + 1, "one undo step");
    assert_eq!(x(&e, a), -5.);
    assert_eq!(visible(&e, a), "Default");
    ok(&mut e, "operandi.pass.activate pass:Hidden");
    assert_eq!(x(&e, a), 1., "Hidden stores no pos.X: back to base");
    assert_eq!(visible(&e, a), "No");
    ok(&mut e, "operandi.pass.activate pass:Plain");
    assert_eq!((x(&e, a), visible(&e, a).as_str()), (1., "Default"));
    ok(&mut e, "operandi.pass.activate pass:Left");
    ok(&mut e, "operandi.pass.activate pass:none group:Looks");
    assert_eq!(x(&e, a), 1.);
    assert_eq!(e.scene.pass_group(g).unwrap().active, None);
    assert!(e.scene.pass_group(g).unwrap().base.is_empty());
    // Undo walks back through the switches.
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(x(&e, a), -5.);
    assert_eq!(
        e.scene.pass_group(g).unwrap().active,
        Some(pass(&e, g, "Left"))
    );
    e.dispatch(Command::Undo).unwrap();
    assert_eq!(x(&e, a), 1.);
    assert_eq!(
        e.scene.pass_group(g).unwrap().active,
        Some(pass(&e, g, "Plain"))
    );
}

#[test]
fn an_edit_while_a_pass_is_active_goes_into_that_pass() {
    let (mut e, a, g) = scene();
    ok(&mut e, "operandi.pass.activate pass:Plain");
    ok(
        &mut e,
        &format!("item.channel item:{a} name:visible value:No"),
    );
    let plain = pass(&e, g, "Plain");
    let vis = ChannelAddr::item(a, "visible");
    assert_eq!(
        e.scene
            .pass_group(g)
            .unwrap()
            .pass(plain)
            .unwrap()
            .values
            .get(&vis),
        Some(&"No".to_string())
    );
    ok(&mut e, "operandi.pass.activate pass:Left");
    assert_eq!(visible(&e, a), "Default", "the base stayed as it was");
    ok(&mut e, "operandi.pass.activate pass:Plain");
    assert_eq!(visible(&e, a), "No");
    // A channel outside the group is not taken in.
    ok(
        &mut e,
        &format!("item.channel item:{a} name:label value:Hi"),
    );
    assert!(
        !e.scene
            .pass_group(g)
            .unwrap()
            .pass(plain)
            .unwrap()
            .values
            .contains_key(&ChannelAddr::item(a, "label"))
    );
}

#[test]
fn editing_the_active_pass_from_the_table_reaches_the_scene() {
    let (mut e, a, g) = scene();
    ok(&mut e, "operandi.pass.activate pass:Left");
    let steps = e.history.undo.len();
    ok(
        &mut e,
        &format!("operandi.pass.setValue pass:Left channel:{a}:pos.X value:-7"),
    );
    assert_eq!(e.history.undo.len(), steps + 1);
    assert_eq!(x(&e, a), -7.);
    ok(
        &mut e,
        &format!("operandi.pass.clearValue pass:Left channel:{a}:pos.X"),
    );
    assert_eq!(x(&e, a), 1., "cleared: the pass inherits the base");
    let left = pass(&e, g, "Left");
    assert!(
        e.scene
            .pass_group(g)
            .unwrap()
            .pass(left)
            .unwrap()
            .values
            .is_empty()
    );
}

#[test]
fn bad_values_and_foreign_channels_are_refused_and_change_nothing() {
    let (mut e, a, _) = scene();
    let before = e.scene.clone();
    let steps = e.history.undo.len();
    assert!(
        line(
            &mut e,
            &format!("operandi.pass.setValue pass:Left channel:{a}:visible value:purple"),
        )
        .is_err()
    );
    assert!(
        line(
            &mut e,
            &format!("operandi.pass.setValue pass:Left channel:{a}:pos.Y value:1"),
        )
        .is_err(),
        "pos.Y isn't in the group"
    );
    assert!(line(&mut e, "operandi.pass.activate pass:Nope").is_err());
    assert!(line(&mut e, "operandi.pass.create group:Nope").is_err());
    assert_eq!(e.scene, before);
    assert_eq!(e.history.undo.len(), steps);
}

#[test]
fn deleting_the_active_pass_or_group_puts_the_base_back() {
    let (mut e, a, g) = scene();
    ok(&mut e, "operandi.pass.activate pass:Left");
    ok(&mut e, "operandi.pass.delete pass:Left");
    assert_eq!(x(&e, a), 1.);
    assert_eq!(e.scene.pass_group(g).unwrap().active, None);
    ok(&mut e, "operandi.pass.activate pass:Hidden");
    ok(&mut e, "operandi.passGroup.delete");
    assert_eq!(visible(&e, a), "Default");
    assert!(e.scene.render_passes.groups.is_empty());
    assert_eq!(e.scene.render_passes.current, None);
}

#[test]
fn deleting_an_item_drops_its_channels_from_every_pass() {
    let (mut e, a, g) = scene();
    e.dispatch(Command::NewMesh).unwrap();
    let b = e.scene.active().unwrap().id;
    ok(
        &mut e,
        &format!("operandi.passGroup.addChannels channels:{b}:pos.Z"),
    );
    ok(
        &mut e,
        &format!("operandi.pass.setValue pass:Left channel:{b}:pos.Z value:3"),
    );
    e.scene.selection.item = Some(b);
    ok(&mut e, &format!("item.delete item:{b}"));
    let group = e.scene.pass_group(g).unwrap();
    assert_eq!(group.channels.len(), 2);
    assert!(group.passes.iter().all(|p| {
        p.values
            .keys()
            .all(|k| k.target == render_passes::AddrTarget::Item(a))
    }));
}

#[test]
fn passes_save_and_reopen_at_version_69() {
    let (mut e, a, g) = scene();
    ok(&mut e, "operandi.pass.activate pass:Left");
    ok(&mut e, "operandi.pass.setRender pass:Plain value:false");
    let bytes = persistence::encode(&e.scene).unwrap();
    assert_eq!(version(&bytes), 69);
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(back.render_passes, e.scene.render_passes);
    assert_eq!(back.item(a).unwrap().transform.translation.x, -5.);
    let group = back.pass_group(g).unwrap();
    assert_eq!(group.render_list().len(), 2);
    // A scene without passes keeps its older number.
    let plain = Editor::default();
    assert!(version(&persistence::encode(&plain.scene).unwrap()) < 69);
    // A v68 file can't hold passes.
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    doc["version"] = 68.into();
    assert!(persistence::decode(&serde_json::to_vec(&doc).unwrap()).is_err());
}

#[test]
fn duplicate_rename_move_sort_and_unique_names() {
    let (mut e, _, g) = scene();
    ok(&mut e, "operandi.pass.duplicate pass:Left");
    let names = |e: &Editor| -> Vec<String> {
        e.scene
            .pass_group(g)
            .unwrap()
            .passes
            .iter()
            .map(|p| p.name.clone())
            .collect()
    };
    assert_eq!(names(&e), ["Left", "Left (2)", "Hidden", "Plain"]);
    let copy = pass(&e, g, "Left (2)");
    assert_eq!(
        e.scene
            .pass_group(g)
            .unwrap()
            .pass(copy)
            .unwrap()
            .values
            .len(),
        1,
        "the copy keeps the values"
    );
    assert!(line(&mut e, "operandi.pass.rename pass:Hidden name:Left").is_err());
    ok(&mut e, "operandi.pass.rename pass:Hidden name:Off");
    ok(&mut e, "operandi.pass.move pass:Plain to:0");
    assert_eq!(names(&e), ["Plain", "Left", "Left (2)", "Off"]);
    ok(&mut e, "operandi.pass.sort");
    assert_eq!(names(&e), ["Left", "Left (2)", "Off", "Plain"]);
    // Two passes with one name (as an import could make) get made unique.
    let s = &mut e.scene;
    let gi = s
        .render_passes
        .groups
        .iter()
        .position(|x| x.id == g)
        .unwrap();
    s.render_passes.groups[gi].passes[1].name = "Left".into();
    assert_eq!(e.scene.pass_group(g).unwrap().duplicate_names(), ["Left"]);
    ok(&mut e, "operandi.pass.uniqueNames");
    assert!(e.scene.pass_group(g).unwrap().duplicate_names().is_empty());
}

#[test]
fn channel_addresses_read_and_write_as_text() {
    for t in ["3:pos.X", "layer:7:opacity", "scene:fps"] {
        let a = ChannelAddr::parse(t).unwrap();
        assert_eq!(a.text(), t);
    }
    assert_eq!(
        ChannelAddr::parse("item:3:pos.X").unwrap(),
        ChannelAddr::item(3, "pos.X")
    );
    for bad in ["", "pos.X", "x:pos", "layer:7", "scene:"] {
        assert!(ChannelAddr::parse(bad).is_err(), "{bad}");
    }
    let mut names = ["Pass 10", "pass 2", "Pass 1"];
    names.sort_by_key(|n| render_passes::natural(n));
    assert_eq!(names, ["Pass 1", "pass 2", "Pass 10"]);
}

#[test]
fn a_batch_render_asks_the_app_for_one_picture_per_ticked_pass() {
    let (mut e, _, g) = scene();
    ok(&mut e, "operandi.pass.setRender pass:Hidden value:false");
    let before = e.scene.clone();
    ok(&mut e, "operandi.pass.render name:{Shot A} format:exr");
    assert_eq!(e.scene, before, "asking changes nothing in the scene");
    let req = e.anim.pass_requests.pop().unwrap();
    let render_passes::PassRequest::Render(batch) = req else {
        panic!("a render request")
    };
    let labels: Vec<&str> = batch.runs.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Left", "Plain"]);
    assert_eq!(batch.runs[0].activate, [(g, pass(&e, g, "Left"))]);
    assert_eq!(
        batch.path(std::path::Path::new("/r"), 1),
        std::path::PathBuf::from("/r/Shot A_Plain.exr")
    );
    ok(&mut e, "operandi.pass.render passes:Hidden");
    let Some(render_passes::PassRequest::Render(b)) = e.anim.pass_requests.pop() else {
        panic!()
    };
    assert_eq!(b.runs.len(), 1);
    assert!(line(&mut e, "operandi.pass.render format:tif").is_err());
    for p in ["Left", "Plain"] {
        ok(
            &mut e,
            &format!("operandi.pass.setRender pass:{p} value:false"),
        );
    }
    assert!(
        line(&mut e, "operandi.pass.render").is_err(),
        "nothing ticked"
    );
    assert_eq!(render_passes::safe_file_part("a/b: c?"), "a_b_ c_");
}

/// Two groups: Body (Left, Hidden, Plain) and Light (Warm, Cold) on a
/// light's intensity.
fn two_groups() -> (Editor, u64, u64, u64) {
    let (mut e, a, g) = scene();
    e.dispatch(Command::NewMesh).unwrap();
    let b = e.scene.active().unwrap().id;
    ok(
        &mut e,
        &format!("operandi.passGroup.create name:Light channels:{b}:pos.Y"),
    );
    let l = e.scene.current_pass_group().unwrap().id;
    for (n, v) in [("Warm", 1), ("Cold", 2)] {
        ok(&mut e, &format!("operandi.pass.create name:{n}"));
        ok(
            &mut e,
            &format!("operandi.pass.setValue pass:{n} channel:{b}:pos.Y value:{v}"),
        );
    }
    let _ = a;
    (e, g, l, b)
}

#[test]
fn combinations_cross_render_and_become_a_pass_group() {
    let (mut e, g, l, b) = two_groups();
    ok(&mut e, "operandi.passCombo.addCross");
    assert_eq!(e.scene.render_passes.combinations.len(), 6);
    ok(&mut e, "operandi.passCombo.addCross");
    assert_eq!(e.scene.render_passes.combinations.len(), 6, "no duplicates");
    ok(&mut e, "operandi.passCombo.setRender all:true value:false");
    ok(&mut e, "operandi.passCombo.setRender index:0 value:true");
    ok(&mut e, "operandi.passCombo.setRender index:5 value:true");
    ok(&mut e, "operandi.pass.render combinations:true");
    let Some(render_passes::PassRequest::Render(batch)) = e.anim.pass_requests.pop() else {
        panic!()
    };
    let labels: Vec<&str> = batch.runs.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Left + Warm", "Plain + Cold"]);
    assert_eq!(
        batch.runs[1].activate,
        [(g, pass(&e, g, "Plain")), (l, pass(&e, l, "Cold"))]
    );
    // To a pass group: Left + Warm holds Left's pos.X, the base visible
    // and Warm's pos.Y.
    ok(&mut e, "operandi.passCombo.toGroup name:Shots");
    let shots = e.scene.current_pass_group().unwrap().clone();
    assert!(shots.output);
    assert_eq!(shots.passes.len(), 2);
    let lw = &shots.passes[0];
    assert_eq!(lw.name, "Left + Warm");
    let a = match shots.channels[0].target {
        render_passes::AddrTarget::Item(id) => id,
        _ => panic!(),
    };
    assert_eq!(lw.values[&ChannelAddr::item(a, "pos.X")], "-5");
    assert_eq!(lw.values[&ChannelAddr::item(a, "visible")], "Default");
    assert_eq!(lw.values[&ChannelAddr::item(b, "pos.Y")], "1");
    // The output group stays out of the categories, and running it again
    // replaces rather than adds.
    assert!(!render_passes::categories(&e.scene).contains(&shots.id));
    ok(&mut e, "operandi.passCombo.toGroup name:Shots");
    assert_eq!(e.scene.pass_group(shots.id).unwrap().passes.len(), 2);
    // Activating the combined pass shows what rendering the combination does.
    ok(&mut e, &format!("operandi.pass.activate pass:{}", lw.id));
    assert_eq!(x(&e, a), -5.);
    assert_eq!(e.scene.item(b).unwrap().transform.translation.y, 1.);
    // Deleting a pass drops it from rendering with a reason.
    ok(&mut e, "operandi.passCombo.setRender all:true value:false");
    ok(&mut e, "operandi.passCombo.setRender index:0 value:true");
    ok(&mut e, "operandi.pass.delete pass:Left group:Looks");
    assert!(line(&mut e, "operandi.pass.render combinations:true").is_err());
    // Categories narrow the cross product.
    ok(&mut e, "operandi.passCombo.remove all:true");
    ok(&mut e, "operandi.passCombo.categories groups:Light");
    ok(&mut e, "operandi.passCombo.addCross");
    assert_eq!(e.scene.render_passes.combinations.len(), 2);
    assert!(
        line(&mut e, "operandi.passCombo.add passes:Warm,Cold").is_err(),
        "one group twice"
    );
    let _ = g;
}
