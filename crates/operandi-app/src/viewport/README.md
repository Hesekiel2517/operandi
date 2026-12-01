# `viewport/`: one 3D view's input and drawing (app)

A 3D view's pointer and key input (tools, handles, selection, navigation)
and drawing one view (scene, wireframes, overlays, handles, falloffs).
The owner file `../viewport.rs` declares the files and shared helpers.

Refactor batch 7 is planned to split `view_ui.rs` and `pointer_input.rs`,
so this page stays short. Check [CODEMAP.md](../../../../docs/CODEMAP.md)
for the current layout after that lands.

## Start here

- `pointer_input.rs`: presses, drags and releases for tools, handles,
  selection and navigation in one view.
- `view_ui.rs`: drawing one view.
- `handles.rs`, `handle_drag.rs`, `plane_handles.rs`: the live tool's
  handles and dragging them. Tool-specific handles: `*_handles.rs`,
  `bend_view.rs`, `tweak_view.rs`.
- `center_drag.rs`, `right_press_center.rs`: placing the Action Center
  with a left press off the handle and with a right press (UIC-318,
  UIC-320).
- `pick.rs`, `pick_glyphs.rs`, `select_click.rs`, `lasso_select.rs`:
  picking and clicking.
- `gesture.rs`, `nav_cursor.rs`: navigation gestures.
- `falloff_view.rs`, `falloff_screen_view.rs`, `falloff_drag.rs`:
  falloffs in the view.
- `base_memo.rs`: values computed once per drag (`BaseMemo`).

## Testing

`handle_tracking_tests.rs`, `item_outline_tests.rs`,
`item_rollover_tests.rs`, `meshop_handles_tests.rs`,
`pick_glyphs_tests.rs`, `work_plane_tests.rs`. Most tool gestures in the
view are tested from their own area (for example `tools/` and
`create_tools/`), through real pointer events.

## Gotchas

- Anything derived only from the drag's start scene (handle frames,
  rails) belongs in `BaseMemo`, computed once per drag, not per frame.
- Dense meshes draw as boxes when their wireframe would be too heavy
  (`dense_box.rs`).
