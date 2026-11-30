// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// operandi-hydra: shared declarations. The helper renders USD stages with
// Hydra's Storm renderer, headless, and writes the picture to a file.
#pragma once

#include <pxr/base/gf/vec4f.h>
#include <pxr/pxr.h>
#include <pxr/usd/sdf/path.h>
#include <pxr/usd/usd/primRange.h>
#include <pxr/usd/usd/stage.h>
#include <pxr/usd/usd/timeCode.h>

#include <functional>
#include <string>
#include <vector>

namespace operandi_hydra {

// A float RGBA picture, top row first, linear.
struct Picture {
    int width = 0;
    int height = 0;
    std::vector<float> rgba;
};

// plugins.cpp: point OpenUSD at its plugin descriptions (Storm, the image
// readers and writers, MaterialX's standard library). Call before anything
// else touches OpenUSD. `exe` is argv[0].
void setup_plugins(const std::string& exe);

// The folder the helper's kit is in (OPERANDI_KIT_DIR, else worked out
// from the helper's own path: <kit>/bin/<platform>/operandi-hydra).
std::string kit_dir(const std::string& exe);

struct RenderRequest {
    pxr::UsdStageRefPtr stage;
    // The camera prim to look through; empty frames the whole stage.
    pxr::SdfPath camera;
    int width = 640;
    int height = 480;
    pxr::UsdTimeCode time = pxr::UsdTimeCode::Default();
    // Behind everything (alpha 0 keeps the film transparent).
    pxr::GfVec4f clear{0, 0, 0, 0};
    // A light at the camera when the stage has none (for `usd` previews
    // only; a snapshot renders with exactly its own lights).
    bool camera_light_if_unlit = false;
    // The world dome seen directly by the camera.
    bool dome_visible = true;
    // Polled between passes; true stops with what is there.
    std::function<bool()> cancelled;
    // 0..1 as passes are drawn.
    std::function<void(float)> progress;
};

// storm.cpp: render `request` with Storm. Returns false with `error` set
// when Storm can't start or draws nothing.
bool render_with_storm(const RenderRequest& request, Picture* out, std::string* error);

// image_out.cpp: write a picture. `.exr` keeps linear floats; `.png` is
// 8-bit sRGB.
bool write_picture(const Picture& picture, const std::string& path, std::string* error);

}  // namespace operandi_hydra
