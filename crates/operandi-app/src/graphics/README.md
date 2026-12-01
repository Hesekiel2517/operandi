# `graphics/`: GPU drawing (app)

Everything the 3D view draws on the graphics card with wgpu: meshes and
wireframes, subdivision surfaces as GPU patches, image layers per pixel,
the grid, environments, backdrops, matcaps, item outlines, Gaussian
Splats, VDB Volumes and Storm (Hydra) pictures. Also speed and memory
watching.

## Start here

- `gpu_scene.rs`: meshes kept on the graphics card. Each visible item's
  polygons and wireframe are built once and patched when they change. The
  biggest file in the app; start with its header comment.
- `gpu.rs`: the viewport's offscreen resources and render passes.
- `subd_gpu.rs`: subdivision drawn as patches
  ([SUBD_GPU_DESIGN.md](../../../../docs/SUBD_GPU_DESIGN.md)).
- `material_gpu.rs`: image layers per pixel, from the shader tree's WGSL.
- `gpu_arena.rs`, `gpu_chunks.rs`, `gpu_memory.rs`: packing small items,
  splitting big buffers, and the graphics memory watch.
- `display_shading` lives in [`materials/`](../materials/README.md); the
  per-style colour formula is there.
- `environment_gpu.rs`, `backdrop_gpu.rs`, `grid.rs` (+ `grid.wgsl`),
  `matcap.rs`, `item_outline_gpu.rs`, `outline.rs`.
- `splat_*.rs`, `volume_*.rs`, `item_kinds_gpu.rs`: non-mesh items, read
  in the background.
- `storm_gpu.rs`: Storm's picture in a view (Hydra kit).
- `frame_stats.rs`: Window > Frame Time and scripted timing.

## Testing

`drawing_equivalence_tests.rs` (fast paths draw the same picture),
`drag_patch_tests.rs`, `subd_gpu_tests.rs`, `material_gpu_tests.rs`
(viewport vs the shader-tree evaluator), `small_patches_tests.rs`,
`heavy_mesh_frames_tests.rs`, `list_release_tests.rs`, plus splat and
volume draw tests. The `gpu_chunks` tests are among the slowest.

## Gotchas

- **Update only what changed.** Drags patch points in place; selection
  changes patch only the polygons whose state changed. A change that
  rebuilds whole buffers per frame will fail the speed guard
  (`tools/tool_speed_guard_tests.rs`).
- Draw overlays on the GPU, not with CPU hidden-line tests.
- The real Apple GPU is only exercised by the Mac merge check; cloud CI
  runs without one.
