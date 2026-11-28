//! GitHub #41: every item Properties channel keys, and the status light's
//! state comes from one place (channel_state.rs). Materials and shader
//! layers key under `layer:<id>:<name>`; environments key their own and
//! their material's channels.
use operandi_core::animation::{self, ChannelKey};
use operandi_core::shader_tree::{NodeId, ShaderTreeEdit};
use operandi_core::*;
use serde_json::Value;

fn line(e: &mut Editor, text: &str) -> Result<Option<String>> {
    command_line::run_line(e, text).expect("a headless command line")
}

fn ok(e: &mut Editor, text: &str) -> Option<String> {
    match line(e, text) {
        Ok(answer) => answer,
        Err(err) => panic!("{text}: {err}"),
    }
}

/// The Default material's layer id.
fn material(e: &Editor) -> NodeId {
    e.scene
        .shader_tree
        .material_for_tag("Default")
        .expect("a default material")
}

fn env_item(e: &Editor) -> u64 {
    e.scene.environments().next().expect("an environment").id
}

/// Sets material `id`'s setting `label` to `value`, one undo step.
fn set_setting(e: &mut Editor, id: NodeId, label: &str, value: f64) {
    let mut node = e.scene.shader_tree.get(id).unwrap().clone();
    for (l, c) in node.channels() {
        if l == label {
            match c {
                shader_tree::Channel::Percent(v)
                | shader_tree::Channel::PercentIn(v, ..)
                | shader_tree::Channel::Number(v, ..)
                | shader_tree::Channel::Distance(v)
                | shader_tree::Channel::Angle(v) => *v = value,
                _ => panic!("{label} isn't a number"),
            }
        }
    }
    e.dispatch(Command::ShaderTree(ShaderTreeEdit::Replace {
        node,
        continuing: false,
    }))
    .unwrap();
}

/// `operandi.channel.state`'s entry for `channel`.
fn state(e: &mut Editor, args: &str, channel: &str) -> Value {
    let text = ok(e, &format!("operandi.channel.state {args}")).expect("an answer");
    let list: Vec<Value> = serde_json::from_str(&text).unwrap();
    list.into_iter()
        .find(|c| c["channel"] == channel)
        .unwrap_or_else(|| panic!("{channel} not in {text}"))
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

#[test]
fn layer_keys_have_their_own_text_form() {
    let k = ChannelKey::layer(5, "opacity");
    assert_eq!(k.layer_id(), Some(5));
    assert_eq!(k.text(), "layer:5:opacity");
    assert_eq!(ChannelKey::parse("layer:5:opacity").unwrap(), k);
    assert!(ChannelKey::parse("layer:x:opacity").is_err());
    // Item keys are unchanged.
    assert_eq!(ChannelKey::parse("3:pos.X").unwrap().layer_id(), None);
}

/// A material setting lists as keyable, keys, eases between keys, and
/// its light state follows (static, key, animated).
#[test]
fn material_settings_key_and_animate() {
    let mut e = Editor::default();
    let id = material(&e);
    let name = format!("layer:{id}:diffuse_amount");
    let s = state(&mut e, &format!("layer:{id}"), &name);
    assert_eq!(s["keyable"], true);
    assert_eq!(s["state"], "static");
    let before = s["value"].as_f64().unwrap();

    ok(&mut e, &format!("operandi.key.set channels:{name}"));
    assert_eq!(
        state(&mut e, &format!("channels:{name}"), &name)["state"],
        "key"
    );
    ok(&mut e, "operandi.time.set frame:24");
    assert_eq!(
        state(&mut e, &format!("channels:{name}"), &name)["state"],
        "animated"
    );
    set_setting(&mut e, id, "Diffuse Amount", 0.2);
    // Auto Key (Animated) keys an edit of an animated channel.
    assert_eq!(
        state(&mut e, &format!("channels:{name}"), &name)["state"],
        "key"
    );
    ok(&mut e, "operandi.time.set frame:12");
    let mid = animation::read(&e.scene, &ChannelKey::layer(id, "diffuse_amount")).unwrap();
    assert!(mid > 0.2 && mid < before, "{mid} between 0.2 and {before}");
    ok(&mut e, "operandi.time.set frame:0");
    near(
        animation::read(&e.scene, &ChannelKey::layer(id, "diffuse_amount")).unwrap(),
        before,
    );
}

/// The layer block's table channels (opacity) key too, and undo/redo of
/// a key agree.
#[test]
fn layer_opacity_keys_with_undo_and_redo() {
    let mut e = Editor::default();
    let id = material(&e);
    let key = ChannelKey::layer(id, "opacity");
    assert!(animation::keyable(&e.scene, key.item, "opacity"));
    ok(&mut e, &format!("operandi.key.set channels:{}", key.text()));
    assert!(e.scene.animation.is_animated(&key));
    e.dispatch(Command::Undo).unwrap();
    assert!(!e.scene.animation.is_animated(&key));
    e.dispatch(Command::Redo).unwrap();
    assert!(e.scene.animation.is_animated(&key));
}

/// Keys on a material survive save and reopen, and pose the same.
#[test]
fn material_keys_save_and_reopen() {
    let mut e = Editor::default();
    let id = material(&e);
    let name = format!("layer:{id}:diffuse_amount");
    ok(&mut e, &format!("operandi.key.set channels:{name}"));
    ok(&mut e, "operandi.time.set frame:24");
    set_setting(&mut e, id, "Diffuse Amount", 0.1);
    ok(&mut e, "operandi.time.set frame:12");
    let bytes = persistence::encode(&e.scene).unwrap();
    let back = persistence::decode(&bytes).unwrap();
    assert_eq!(back.animation, e.scene.animation);
    let key = ChannelKey::layer(id, "diffuse_amount");
    near(
        animation::read(&back, &key).unwrap(),
        animation::read(&e.scene, &key).unwrap(),
    );
    let mut posed = back.clone();
    animation::pose(&mut posed, e.scene.time.rate.tick_of(24));
    near(animation::read(&posed, &key).unwrap(), 0.1);
}

/// An environment's own channels (Intensity) and its material's (Sky
/// Exponent) key; text channels don't.
#[test]
fn environment_channels_key() {
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    e.scene.add_default_camera_and_light().unwrap();
    e.next_item_id = e.scene.next_id;
    let env = env_item(&e);
    let s = state(&mut e, &format!("item:{env}"), &format!("{env}:intensity"));
    assert_eq!(s["keyable"], true);
    ok(
        &mut e,
        &format!("operandi.key.set channels:{env}:intensity"),
    );
    ok(&mut e, "operandi.time.set frame:10");
    ok(
        &mut e,
        &format!("item.channel item:{env} name:intensity value:3"),
    );
    ok(&mut e, "operandi.time.set frame:5");
    let i = animation::read(&e.scene, &ChannelKey::new(env, "intensity")).unwrap();
    assert!(i > 1. && i < 3., "{i}");
    assert!(line(&mut e, &format!("operandi.key.set channels:{env}:lpeLabel")).is_err());

    let mat = e
        .scene
        .item(env)
        .unwrap()
        .environment
        .as_ref()
        .unwrap()
        .material
        .id;
    let sky = ChannelKey::layer(mat, "skyExp");
    assert!(animation::keyable(&e.scene, sky.item, "skyExp"));
    ok(&mut e, &format!("operandi.key.set channels:{}", sky.text()));
    ok(&mut e, "operandi.time.set frame:20");
    ok(
        &mut e,
        &format!("item.channel layer:{mat} name:skyExp value:8"),
    );
    ok(&mut e, "operandi.time.set frame:10");
    let v = animation::read(&e.scene, &sky).unwrap();
    assert!(v > 4. && v < 8., "{v}");
}

/// A channel that feeds a link shows as driver; the linked one as driven.
#[test]
fn link_driver_and_driven_states() {
    let mut e = Editor::default();
    e.scene.new_mesh().unwrap();
    e.scene.new_mesh().unwrap();
    let (a, b) = (
        e.scene.items[e.scene.items.len() - 2].id,
        e.scene.items[e.scene.items.len() - 1].id,
    );
    ok(
        &mut e,
        &format!("operandi.rig.linkAdd driven:{a}:scl.Z driver:{b}:pos.X"),
    );
    assert_eq!(
        state(&mut e, &format!("item:{b}"), &format!("{b}:pos.X"))["state"],
        "driver"
    );
    assert_eq!(
        state(&mut e, &format!("item:{a}"), &format!("{a}:scl.Z"))["state"],
        "driven"
    );
    assert_eq!(
        state(&mut e, &format!("item:{a}"), &format!("{a}:pos.X"))["state"],
        "static"
    );
}

/// Keying a layer that doesn't exist, or a name it doesn't have, is
/// refused and changes nothing.
#[test]
fn missing_layers_and_channels_are_refused() {
    let mut e = Editor::default();
    let before = e.scene.clone();
    assert!(line(&mut e, "operandi.key.set channels:layer:999999:opacity").is_err());
    let id = material(&e);
    assert!(
        line(
            &mut e,
            &format!("operandi.key.set channels:layer:{id}:noSuchThing")
        )
        .is_err()
    );
    assert!(line(&mut e, "operandi.channel.state layer:999999").is_err());
    assert_eq!(e.scene, before);
}
