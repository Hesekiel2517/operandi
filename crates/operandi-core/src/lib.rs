//! Portable modeling state. No window, graphics, or platform API dependencies.
mod transforms;
#[allow(unused_imports)]
pub use transforms::workplane_fit;
#[allow(unused_imports)]
pub(crate) use transforms::{absolute_scaling, set_position};
#[allow(unused_imports)]
pub use transforms::{
    action_center, align_tools, angle_snap, element_center, freeze, item_pivots, multi_tools,
    multi_transform, part_action_center, pivot_service, selection_axes, symmetrize_tool, symmetry,
    symmetry_fix, symmetry_sides, symmetry_support, transform_repeat, units,
};
pub mod bake;
mod sculpting;
#[allow(unused_imports)]
pub use sculpting::{brush_engine, multires, remesh, remesh_voxel, sculpt, sculpt_blender};
mod painting;
#[allow(unused_imports)]
pub use painting::mesh_paint;
#[cfg(feature = "painting")]
#[allow(unused_imports)]
pub use painting::{
    paint, paint_geometry_brush, paint_inks, paint_lasso, paint_sculpt, paint_starters,
    paint_stroke, paint_tips,
};
mod selections;
#[allow(unused_imports)]
pub use selections::{
    click_select, element_state, multi_active, select_conditional, select_tools, selection,
    selection_inference, selection_sets, tag_selection,
};
#[allow(unused_imports)]
pub(crate) use selections::{
    mode_eligibility, selection_continuation, selection_neighbour_loop, selection_polygon_loop,
    selection_symmetry,
};
mod splats;
#[allow(unused_imports)]
pub use splats::{splat_cloud, splat_deform, splat_filter, splat_sort};
mod uv;
#[allow(unused_imports)]
pub(crate) use uv::corner_uv;
#[allow(unused_imports)]
pub use uv::{
    planar_texture, primitive_uv, uv_atlas, uv_box, uv_charts, uv_edit, uv_export, uv_maps, uv_ops,
    uv_peel, uv_pipe, uv_project, uv_relax, uv_seams, uv_symmetry, uv_tools,
};
/// Largest file read whole: interchange imports, Gaussian Splats captures
/// and VDB files. Text OBJ files of real models can be large;
/// the mesh validator's point/face budget still applies after parsing.
/// A text OBJ of 5 million polygons is about 500 MB, so this was raised
/// from 512 MiB; it only stops a file far bigger than any real model from
/// being read into memory whole.
/// Raised from 4 GiB with scene Open (hidden-limits B7): a 50M polygon OBJ
/// is 3-5 GB. What fits in memory is read.
pub(crate) const MAX_IMPORT_BYTES: u64 = 256 << 30;

pub use action_center::*;
mod curve_tools;
pub use align_tools::{
    GroundAlign, GroundMode, QuickAlign, QuickAlignKind, SelectionAxisMode, Tack, TackOptions,
};
#[allow(unused_imports)]
pub use curve_tools::{
    contour, curve_boolean, curve_commands, curve_convert, curve_edit, curve_fit, curve_ops,
    curves, patch, patch_live, path_tools, pen, pen_interactive, sketch, sketch_extrude,
    solid_sketch_editor, solid_sketch_store, solid_sketch_symmetry, text, topology_pen,
};
#[path = "commands/clipboard.rs"]
pub mod clipboard;
mod slicing;
#[allow(unused_imports)]
pub(crate) use slicing::support_edges;
#[allow(unused_imports)]
pub use slicing::{axis_slice, boolean, dicer, drill, path_slice, slice};
mod meshops;
#[allow(unused_imports)]
pub use meshops::meshop_cable_geometry;
#[allow(unused_imports)]
pub(crate) use meshops::meshop_cable_grow;
#[allow(unused_imports)]
pub use meshops::meshop_cable_sim;
#[allow(unused_imports)]
pub use meshops::meshop_python;
#[allow(unused_imports)]
pub use meshops::meshop_python_data;
#[allow(unused_imports)]
pub use meshops::volume_stack;
#[allow(unused_imports)]
pub use meshops::{
    eval_build, eval_graph, eval_state, evaluate, generator_ops, mesh_stack, mesh_stack_deform,
    mesh_stack_editor, mesh_stack_items, mesh_stack_selection, mesh_stack_tools,
    meshop_conditional_loop, meshop_lattice, meshop_screw, meshop_selection,
    meshop_selection_items, meshop_tool_chain, meshop_tool_pipe, meshop_types, meshop_uv_transform,
    meshop_wrap, procedural, screw_parts, script_mesh, splat_stack,
};
#[allow(unused_imports)]
pub(crate) use meshops::{
    mesh_stack_builtin, meshop_arc, meshop_assign_selection_set, meshop_bend,
    meshop_bezier_deformer, meshop_bridge, meshop_chamfer_edit, meshop_create_uv_map,
    meshop_create_vertex_map, meshop_curve_boolean, meshop_curve_common, meshop_curve_constraint,
    meshop_curve_convert, meshop_curve_deform_common, meshop_curve_fill, meshop_curve_rebuild,
    meshop_curve_rebuild_spans, meshop_curve_slice, meshop_curve_sweep, meshop_curve_winding,
    meshop_cutter_common, meshop_deformer_common, meshop_edge_slide, meshop_edges_to_curves,
    meshop_flood_weight, meshop_geodesic_weight, meshop_hard_edge, meshop_lace, meshop_loop_slice,
    meshop_magnet, meshop_morph_influence, meshop_part_tag, meshop_pen_slice, meshop_polygon_type,
    meshop_primitive_slice, meshop_push_influence, meshop_radial_sweep, meshop_rotate_effector,
    meshop_scene, meshop_set_edge_weight, meshop_set_rgb, meshop_set_seam,
    meshop_set_vertex_normals, meshop_set_weight, meshop_spline_deformer, meshop_text,
    meshop_thicken, meshop_transform_effector, meshop_twist, meshop_uv_flip, meshop_uv_relax,
    meshop_uv_to_mesh, meshop_uv_unwrap_relax, meshop_vertex_map_common, meshop_vortex,
    meshop_weight_influence, primitive_ops, screw_heads, screw_marks,
};
#[path = "scene_items/item_merge.rs"]
pub mod item_merge;
pub use clipboard::{Clipboard, PastePlacement};
mod typeop;
pub use curve_edit::{AddGeometry, CurveEdit};
pub use text::{TextJustification, TextLocation, TextParameters};
#[allow(unused_imports)]
pub use typeop::{
    typeop_document, typeop_docx, typeop_effect, typeop_fonts, typeop_hyphen, typeop_layout,
    typeop_markup, typeop_op, typeop_tessellate,
};
mod primitives;
pub use pen::*;
#[allow(unused_imports)]
pub use primitives::{
    cone, cone_editor, ellipsoid, plane_item, primitive, primitive_shapes, shape_falloff, shapes,
    teapot, unit_insert,
};
#[allow(unused_imports)]
pub(crate) use primitives::{cone_grid, ellipsoid_editor, shape_editor};
pub use unit_insert::UnitShape;
#[path = "scene_items/background_constraint.rs"]
pub mod background_constraint;
mod render;
#[allow(unused_imports)]
pub(crate) use render::environment_channels;
#[allow(unused_imports)]
pub use render::{
    backdrop, camera_light, camera_light_defaults, camera_props, environment,
    light_path_expressions, locator, per_light_outputs, photometry, physical_sun, post_effects,
    render_outputs, render_passes, render_settings,
};
mod tools;
#[allow(unused_imports)]
pub use tools::{
    active_task, click_start, drop_action, haul, numeric, scaffold, tool_card, tool_preset,
};
#[allow(unused_imports)]
pub(crate) use tools::{
    live_apply, mid_tool_undo, numeric_session, preset_store, tool_reset, tool_session, tool_yield,
};
#[path = "cable/cable_build.rs"]
mod cable_build;
#[path = "cable/cable_bundle.rs"]
mod cable_bundle;
#[path = "cable/cable_frames.rs"]
mod cable_frames;
#[path = "cable/cable_grow_tree.rs"]
mod cable_grow_tree;
#[path = "cable/cable_inputs.rs"]
mod cable_inputs;
#[path = "cable/cable_materials.rs"]
mod cable_materials;
#[path = "cable/cable_profiles.rs"]
mod cable_profiles;
#[path = "cable/cable_sections.rs"]
mod cable_sections;
#[path = "cable/cable_sim_bake.rs"]
mod cable_sim_bake;
#[path = "cable/cable_sim_newton.rs"]
mod cable_sim_newton;
#[path = "cable/cable_sim_rod.rs"]
mod cable_sim_rod;
#[path = "cable/cable_sim_scene.rs"]
mod cable_sim_scene;
#[path = "cable/cable_strands.rs"]
mod cable_strands;
#[path = "cable/cable_ties.rs"]
mod cable_ties;
#[path = "cable/cable_topology.rs"]
mod cable_topology;
#[path = "scene_items/item_common.rs"]
pub mod item_common;
#[path = "scene_items/item_common_channels.rs"]
pub mod item_common_channels;
#[path = "scene_items/item_delete.rs"]
pub mod item_delete;
#[path = "scene_items/item_extras.rs"]
pub mod item_extras;
#[path = "scene_items/item_groups.rs"]
pub mod item_groups;
#[path = "scene_items/item_list.rs"]
pub mod item_list;
#[path = "scene_items/item_put.rs"]
pub mod item_put;
#[path = "scene_items/item_query.rs"]
pub mod item_query;
#[path = "scene_items/item_reference.rs"]
pub mod item_reference;
#[path = "scene_items/item_shear.rs"]
pub mod item_shear;
#[path = "scene_items/item_target.rs"]
pub mod item_target;
#[path = "scene_items/item_transform_ops.rs"]
pub mod item_transform_ops;
#[path = "scene_items/polygon_groups.rs"]
pub mod polygon_groups;
#[path = "preset/reference_item.rs"]
pub mod reference_item;
#[path = "command_registry/scene_sample.rs"]
pub mod scene_sample;
#[path = "command_registry/scene_snapshot.rs"]
pub mod scene_snapshot;
#[path = "scene_items/usd_origin.rs"]
pub mod usd_origin;
pub use drop_action::DropAction;
#[path = "commands/command_record.rs"]
pub mod command_record;
pub mod editor;
pub use command_record::{CommandClass, CommandRecord, RecordLog, Source, StepRecords};
#[path = "commands/history_settings.rs"]
mod history_settings;
#[path = "commands/user_defaults.rs"]
pub mod user_defaults;
pub use history_settings::*;
#[path = "geometry/component_modes.rs"]
pub mod component_modes;
mod polygons;
#[allow(unused_imports)]
pub use polygons::{
    auto_part, bevel, correspondence, detriangulate, extrude, fix_black_dots, inset, keyholes,
    live_extrude, loop_subdivide, mesh_cleanup, mesh_cleanup_ops, polygon, polygon_collapse,
    polygon_make, polygon_material, polygon_merge, polygon_part, polygon_remove, polygon_subdivide,
    polygon_tags, polygon_triple, polygon_unify, reduction, skeleton_tool, smart_inset,
    smooth_shift, spike, straight_skeleton, topology_cleanup, twist_bevel, vertex_commands,
    vertex_map_texture, vertex_normals,
};
#[allow(unused_imports)]
pub(crate) use polygons::{
    bevel_editor, bevel_profile, bevel_weld, flatten_ngons, flip, flip_it, polygon_align,
    polygon_quadruple, polygon_scale_offset, polygon_spin, polygon_split, reduction_editor,
    reduction_qem, smooth_shift_editor, spike_editor,
};
mod deformers;
#[allow(unused_imports)]
pub use deformers::{
    bend, deform, deform_finish, falloff, falloff_path, falloff_pattern, falloff_random,
    falloff_reach, falloff_screen, heat_weight, laplacian_smooth, poly_haul, poly_haul_modes,
    tweak,
};
#[path = "geometry/fxhash.rs"]
pub mod fxhash;
#[path = "geometry/heat_geodesic.rs"]
pub mod heat_geodesic;
pub mod interchange;
pub mod lxo;
pub use component_modes::{Mode, SetKind, SetRef};
pub use keyholes::{KeyholeSplit, repeats_a_point, split_keyholes};
#[path = "geometry/mesh.rs"]
pub mod mesh;
#[path = "geometry/polygon_kind.rs"]
pub mod polygon_kind;
pub use polygon_kind::{CurveKind, PolygonRepresentation};
mod materials;
#[allow(unused_imports)]
pub use materials::shader_osl;
#[allow(unused_imports)]
pub use materials::{
    blender_principled, colour_math, cycles_noise, cycles_voronoi, dispersion, editor_color,
    gradient, material, material_values, process_occlusion, shader_eval, shader_func,
    shader_instances, shader_layer_menu, shader_library, shader_tree, shader_wgsl, shading,
    texture_locator,
};
pub mod subdivision;
pub use polygon::*;
mod nodes;
#[allow(unused_imports)]
pub use nodes::{
    graph_view, node_graph, node_graph_reader, node_material, node_view, node_view_board,
    node_view_commands, node_view_settings,
};
mod anim;
pub mod materialx;
pub mod openpbr;
#[allow(unused_imports)]
pub use anim::{
    anim_camera_channels, anim_commands, anim_curve, anim_edit, anim_graph, animation,
    channel_sets, channel_state, channels, layer_channels, time_tick, transform_channel,
};
pub use flatten_ngons::*;
pub use material::{Material, MaterialKind};
pub use polygon_material::*;
pub use polygon_tags::*;
pub use shader_tree::ShaderTreeEdit;
mod edges;
#[allow(unused_imports)]
pub use edges::{
    bridge, chamfer, diagonal_redirect, edge_bevel, edge_commands, edge_crease, edge_extend,
    edge_extrude, edge_insert, edge_relax, edge_slide, edge_zip,
};
#[allow(unused_imports)]
pub(crate) use edges::{bridge_commands, bridge_editor, edge_bevel_junctions};
mod duplication;
#[allow(unused_imports)]
pub use duplication::best_fit;
#[allow(unused_imports)]
pub(crate) use duplication::duplicate_hierarchy;
#[allow(unused_imports)]
pub use duplication::{
    duplicate, duplicate_copier, duplicate_items, duplicate_sweep, duplicate_transform,
    merge_instance, mesh_instance, radial, replicator, transform_duplicate,
};
pub use editor_color::EditorColor;
pub use polygon_part::*;
pub use polygon_unify::*;
pub use tag_selection::{TagRegion, TagSelection};
mod rigging;
#[allow(unused_imports)]
pub use rigging::{
    acs3_biped, acs3_controllers, acs3_ik, acs3_ikfk, acs3_spline_spine, character_rig,
    character_rig_commands, ik, ik_body, ik_commands, ik_joint, ik_switch, muscle, muscle_commands,
    muscle_rig, pose_tool, rig, rig_commands, rig_eval, rig_expression, rig_list, rig_schematic,
    rig_user_set, schematic_layout, schematic_pages, skeleton, skin, skin_bind, skin_commands,
    skin_influence, skin_weights,
};
#[path = "commands/command_args.rs"]
pub mod command_args;
#[path = "commands/command_exec.rs"]
pub mod command_exec;
#[path = "commands/command_line.rs"]
pub mod command_line;
#[path = "commands/command_names.rs"]
pub mod command_names;
pub mod command_registry;
#[path = "commands/command_runtime.rs"]
pub mod command_runtime;
pub use absolute_scaling::*;
pub use detriangulate::{DetriangulateOptions, DetriangulatePreset};
pub use edge_bevel::{
    CornerPattern, EdgeBevelMode, EdgeBevelOptions, EdgeBevelPreset, EdgeBevelResult,
    EdgeBevelSettings, EdgeBevelShape, EdgeBevelToolPreset, EdgeChamferToolPreset, EdgeEnd,
    edge_bevel_geometry, edge_bevel_with,
};
pub use edge_commands::{
    EdgeCommand, edge_bridge, edge_bridge_geometry, edge_command_geometry, edge_delete_geometry,
    edge_join_symmetric_geometry, edge_subdivide_geometry,
};
pub use edge_crease::edge_crease_geometry;
pub use edge_extend::{
    EXTEND_UV_MAP, EdgeExtendOptions, ExtendHandles, ExtendHaul, ExtendPlane, ExtendShape,
    ExtendUvs, edge_extend_at_zero, edge_extend_geometry, edge_extend_shaped,
};
pub use edge_extrude::{
    edge_extrude_geometry, edge_extrude_start_width, edge_extrude_with, vertex_extrude_start_width,
};
pub use edge_relax::edge_relax_geometry;
pub use edge_slide::{
    SlideExtras, edge_slide_extra, edge_slide_geometry, edge_slide_weighted, edge_slide_with,
};
pub use mesh_cleanup::*;
pub use part_action_center::{PartBox, PartCenter, PartSource, part_clusters};
pub use polygon_collapse::*;
pub use polygon_merge::*;
pub use polygon_remove::*;
pub use polygon_subdivide::{
    SubdivideBoundary, SubdivideMethod, SubdivideOptions, SubdivideOutcome, SubdividePreset,
    UnsubdivideOptions, UnsubdividePreset,
};
pub use polygon_triple::*;
pub use set_position::*;
pub use skeleton_tool::{SkeletonMode, SkeletonOptions, SkeletonOutcome, skeleton_geometry};
mod kits;
#[allow(unused_imports)]
pub use kits::kit_fields;
#[allow(unused_imports)]
pub use kits::kit_meshop;
#[allow(unused_imports)]
pub use kits::kit_panel;
#[allow(unused_imports)]
pub use kits::kit_progress;
#[allow(unused_imports)]
pub use kits::kit_structure;
#[allow(unused_imports)]
pub use kits::{
    kit_commands, kit_folder, kit_import, kit_live, kit_manifest, kit_reference, kit_render,
    live_delta, render_renderer, render_snapshot,
};
#[path = "scene_items/kit_item.rs"]
pub mod kit_item;
pub mod meshblend;
pub mod meshblend_spike;
#[path = "scene_items/scene_time.rs"]
pub mod scene_time;
#[path = "scene_items/splat_bake_sequence.rs"]
pub mod splat_bake_sequence;
#[path = "scene_items/volume_sequence.rs"]
pub mod volume_sequence;
pub use axis_slice::{AxisSlice, AxisSliceMode, axis_slice_bounds, axis_slice_planes};
pub use boolean::{BooleanOp, BooleanOptions, BooleanProblem, DriveMesh};
pub use drill::{DrillAxis, DrillKind, DrillOp, DrillOptions};
pub use duplicate::{
    Array, Circle, CloneLine, Copies, DuplicateParameters, Lathe, Mirror, MirrorMode, RadialArray,
    Sweep, UvsAround,
};
#[path = "scene_items/profile.rs"]
pub mod profile;
pub use profile::{
    CustomProfile, Profile, ProfileAxis, ProfileDimension, ProfileGroup, ProfilePick, ProfilePoint,
    ProfileShape, ProfileSource,
};
#[path = "scene_items/profile_preset.rs"]
pub mod profile_preset;
#[path = "geometry/slice_cut.rs"]
pub(crate) mod slice_cut;
pub use edge_insert::{
    EdgeInsertOptions, add_loop, add_loop_ring, add_loop_with, add_point, add_point_with,
};
pub use path_slice::{
    CurveSlice, CutPath, PathCutResult, PathCutter, PenSlice, PrimitiveShape, PrimitiveSlice,
    ShapePlace, SliceAxis, SliceOperation, path_cut,
};
pub use polygon_make::*;
pub use slice::{
    EdgeSlice, LoopSlice, LoopSliceEdit, LoopSliceMode, OffsetSide, PlaneCut, PolygonSlice,
    SliceParameters, SlicePoint, SliceShow,
};
pub use tweak::{
    TweakConnect, TweakElement, TweakGrab, TweakMirror, TweakMode, TweakOptions, TweakPlan,
    edge_loop_points, tweak_apply, tweak_mirror, tweak_mirror_points, tweak_plan, tweak_points,
    tweak_points_mirrored,
};
pub use vertex_commands::{
    MakeType, MergeOptions, ReorderMode, VERTEX_BEVEL_MAX_ROUND_LEVEL, VertexCommand,
    VertexMergePreset, WeldDrop, add_points, make_polygon_from_points, make_polygon_typed,
    sync_index_order, vertex_bevel_geometry, vertex_bevel_round, vertex_command_geometry,
    vertex_extrude_geometry, vertex_extrude_with, vertex_join_symmetric_geometry,
    vertex_merge_geometry, vertex_merge_with, vertex_slide_direction, vertex_slide_geometry,
    vertex_tear_geometry, weld_drag_geometry, weld_points,
};
#[path = "geometry/mesh_pack.rs"]
pub mod mesh_pack;
#[path = "geometry/mesh_slot.rs"]
pub mod mesh_slot;
#[path = "geometry/packed_mesh.rs"]
pub mod packed_mesh;
pub use mesh_slot::{MeshSlot, MeshView};
pub use packed_mesh::{MeshRead, PackedMesh};
#[path = "commands/document_state.rs"]
mod document_state;
#[path = "commands/persistence.rs"]
pub mod persistence;
pub mod preset;
#[path = "commands/undo_history.rs"]
mod undo_history;
pub use undo_history::History;
#[path = "commands/undo_memory.rs"]
mod undo_memory;
pub use primitive::*;
pub use primitive_shapes::*;
pub use shape_falloff::{FalloffSample, FalloffSpacing, ShapeFalloff, ShapeWeights};
#[path = "scene_items/project.rs"]
pub mod project;
#[path = "scene_items/project_paths.rs"]
pub mod project_paths;
pub use primitive_uv::*;
pub use project::Project;
pub use radial::*;
#[path = "scene_items/last_mesh.rs"]
pub mod last_mesh;
pub use multi_active::ComponentSelection;
#[path = "scene_items/scene.rs"]
pub mod scene;
pub use active_task::ActiveTask;
pub use bend::BendOptions;
pub use deform::{DeformPreset, PushNormals, SmoothMethod, SmoothOptions};
pub use deform_finish::{
    JitterOptions, LinearAlignOptions, LinearMode, QuantizeOptions, RadialAlignOptions, RadialMode,
    RelaxMeshOptions,
};
pub use editor::*;
pub use element_center::{CenterPress, element_axes, element_frame};
pub use mesh::*;
pub use preset_store::{PresetKey, ToolPresets};
pub use scene::*;
pub use selection::*;
pub use selection_sets::UseSetMode;
pub use tool_preset::{PresetRow, PresetSession};
pub use tool_session::ToolSession;
pub use topology_pen::{PenEdit, PenMode, TopologyPenOptions};
#[path = "scene_items/scene_index.rs"]
pub mod scene_index;
#[path = "geometry/shared.rs"]
pub mod shared;
#[path = "geometry/topology.rs"]
pub mod topology;
#[path = "geometry/topology_cache.rs"]
pub mod topology_cache;
pub use falloff::{
    ActiveFalloff, CylinderFalloff, Falloff, FalloffShape, FalloffSymmetric, LinearFalloff,
    MixMode, RadialFalloff, SelectionFalloff, VertexMapFalloff, VertexMapMode,
};
pub use falloff_path::{CurvatureFalloff, PathFalloff};
pub use falloff_pattern::{GrayImage, ImageFalloff, NoiseFalloff};
pub use falloff_random::{RandomFalloff, RandomSource};
pub use falloff_reach::{CoplanarFalloff, ElementFalloff, SoftSelectionFalloff};
pub use falloff_screen::{AirbrushFalloff, LassoFalloff, LassoStyle, ScreenFalloff};
// The rest stays under `sculpt::` (its `Stroke` would clash with egui's in
// the app's glob imports).
pub use sculpt::{SculptBrush, SculptEdit, SculptItemEdit, SculptSettings};
pub use shared::Shared;
pub use symmetry::{Side, SymmetrizeSide, Symmetry};
pub use tool_card::ToolCard;
pub type Result<T> = std::result::Result<T, String>;

pub use cone::*;
pub use inset::{InsetResult, inset_geometry, shift_geometry};
pub use mesh_cleanup_ops::{CleanupOption, CleanupResult, mesh_cleanup_geometry};
pub use smart_inset::{
    SmartInsetMode, SmartInsetParameters, SmartInsetResult, smart_inset_geometry,
};
#[path = "geometry/mesh_attributes.rs"]
pub mod mesh_attributes;
pub use mesh_attributes::*;

pub use numeric_session::*;

pub use ellipsoid::*;

pub use element_state::{ElementKind, ElementMask, ElementOp, ElementState, Protection};
pub use shapes::*;

pub use spike::*;

pub use extrude::*;

pub use smooth_shift::*;

pub use bevel::*;

pub use twist_bevel::{
    TubeFrame, TwistAxis, TwistBevelOptions, TwistBevelPipe, TwistBevelResult, twist_bevel_frames,
    twist_bevel_geometry, twist_bevel_rings,
};

pub use bevel_editor::*;

pub use bevel_profile::*;

pub use correspondence::*;
#[path = "scene_items/identity.rs"]
pub mod identity;
pub use identity::*;

#[path = "scene_items/identity_block.rs"]
pub mod identity_block;
pub use identity_block::LazyIdentity;

#[path = "scene_items/identity_editor.rs"]
mod identity_editor;

pub use live_extrude::*;

#[path = "commands/history_policy.rs"]
mod history_policy;
pub use history_policy::*;
pub use mid_tool_undo::{ToolReopen, ToolTweaks};

#[path = "commands/session_ownership.rs"]
mod session_ownership;

#[path = "commands/history_completion.rs"]
mod history_completion;
pub use history_completion::*;

pub use mode_eligibility::*;

pub use bridge::*;

pub use pen_interactive::*;
#[path = "scene_items/guides.rs"]
pub mod guides;
pub use reduction::*;
pub use reduction_editor::*;
pub use remesh::{CountMode, OctreeMode, OctreeOptions, RemeshOp, RetopoOptions, VoxelOptions};

pub use chamfer::*;

pub use poly_haul::*;
pub use poly_haul_modes::{HaulAmount, HaulTarget, PolyHaulMode, poly_haul_mode_geometry};

pub mod solid_sketch;
pub use solid_sketch_editor::{SketchEdit, SketchSession};
#[path = "scene_items/splat_channels.rs"]
mod splat_channels;
#[path = "scene_items/splat_item.rs"]
pub mod splat_item;
#[path = "scene_items/statistics.rs"]
pub mod statistics;
#[path = "scene_items/statistics_edit.rs"]
pub mod statistics_edit;
#[path = "scene_items/volume.rs"]
pub mod volume;
#[path = "scene_items/volume_bricks.rs"]
pub mod volume_bricks;
#[path = "scene_items/volume_channels.rs"]
mod volume_channels;
pub use sketch_extrude::*;
