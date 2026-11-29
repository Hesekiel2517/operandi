// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// Turning a render snapshot into a USD stage in memory (never saved,
// unless asked to for debugging).
#pragma once

#include "ors.h"

#include <pxr/base/gf/vec3f.h>
#include <pxr/base/gf/vec4f.h>
#include <pxr/usd/sdf/path.h>
#include <pxr/usd/usd/stage.h>

#include <map>
#include <string>
#include <vector>

namespace operandi_hydra {

struct BuildOptions {
    // Where baked helpers (the world's dome picture) may be written and
    // reused between renders: OPERANDI_KIT_CACHE.
    std::string cache_dir;
};

struct BuiltScene {
    pxr::UsdStageRefPtr stage;
    pxr::SdfPath camera;
    int width = 0;
    int height = 0;
    // What's behind everything; alpha 0 for a transparent film.
    pxr::GfVec4f clear{0, 0, 0, 1};
    bool dome_visible = true;
    // Some light casts shadows (and one that isn't a distant light does).
    bool casts_shadows = false;
    bool shadows_beyond_distant = false;
    // Each mesh prim's Segment output colour (the snapshot's
    // segment_color), by the prim that draws it: a mesh, or a copy's
    // instance prim and the prototype's mesh.
    std::map<pxr::SdfPath, pxr::GfVec3f> segment_colours;
    // What the stage couldn't carry over, for `note:` lines.
    std::vector<std::string> notes;
};

// Build the stage. False with `error` set when the snapshot can't be used
// at all (no picture size, a malformed array); anything a part of it
// can't carry is left out with a note instead.
bool build_stage(const Snapshot& snapshot, const BuildOptions& options, BuiltScene* out,
                 std::string* error);

}  // namespace operandi_hydra
