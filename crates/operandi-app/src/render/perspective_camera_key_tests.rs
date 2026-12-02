//! Numpad "." Perspective View, SC-054 "Perspective (press again:
//! camera)": Perspective, then the scene's camera, then back.
use crate::tests::box_app;
use crate::*;

#[test]
fn press_again_goes_to_the_camera_and_back() {
    let mut a = box_app();
    a.add_item(operandi_core::item_list::AddItemKind::Camera);
    a.camera.view = View::Top;
    a.execute("perspective view");
    assert_eq!(a.camera.view, View::Perspective);
    assert!(!a.camera.looks_through());
    a.execute("perspective view");
    assert!(a.camera.through, "second press: Camera view");
    a.execute("perspective view");
    assert!(
        !a.camera.looks_through(),
        "third press: back to Perspective"
    );
    assert_eq!(a.camera.view, View::Perspective);
}

#[test]
fn no_camera_stays_perspective_and_says_why() {
    let mut a = box_app();
    a.camera.view = View::Perspective;
    a.execute("perspective view");
    assert_eq!(a.camera.view, View::Perspective);
    assert!(!a.camera.looks_through());
    assert!(a.status.contains("no camera"), "{}", a.status);
}

/// Forum report 2026-12-02: "." into Camera view and "." again came back
/// to Perspective where the camera was, losing the view's own placement.
#[test]
fn back_from_the_camera_is_where_perspective_was() {
    let mut a = box_app();
    a.add_item(operandi_core::item_list::AddItemKind::Camera);
    a.camera.view = View::Perspective;
    a.camera.target = glam::DVec3::new(1.5, -0.25, 2.);
    a.camera.distance = 7.5;
    a.camera.yaw = 2.25;
    a.camera.pitch = -0.5;
    a.camera.lens = 1.75;
    let before = a.camera.pose();
    a.execute("perspective view");
    assert!(a.camera.through);
    // The view takes the camera's placement for a frame, then leaves.
    let r = eframe::egui::Rect::from_min_size(
        eframe::egui::Pos2::ZERO,
        eframe::egui::vec2(1600., 900.),
    );
    a.sync_camera_view(r);
    assert_ne!(a.camera.pose(), before, "Camera view moved the view");
    a.execute("perspective view");
    assert!(!a.camera.looks_through());
    assert_eq!(a.camera.pose(), before);
    assert_eq!(a.camera.own_view, None);
}

/// Camera view, then Light view, then out: the placement from before the
/// first one comes back, not the camera's.
#[test]
fn camera_then_light_view_still_returns_to_the_own_view() {
    let mut a = box_app();
    a.add_item(operandi_core::item_list::AddItemKind::Camera);
    let camera = a.editor.scene.selection.item.unwrap();
    a.add_item(operandi_core::item_list::AddItemKind::Light(
        operandi_core::camera_light::LightKind::Spot,
    ));
    let light = a.editor.scene.selection.item.unwrap();
    a.camera.target = glam::DVec3::new(-2., 1., 0.5);
    a.camera.distance = 3.25;
    let before = a.camera.pose();
    let r = eframe::egui::Rect::from_min_size(
        eframe::egui::Pos2::ZERO,
        eframe::egui::vec2(1600., 900.),
    );
    a.look_through(camera).unwrap();
    a.sync_camera_view(r);
    a.look_through(light).unwrap();
    a.sync_camera_view(r);
    a.leave_camera_view();
    assert_eq!(a.camera.pose(), before);
}
