// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// Rendering a stage with Storm, headless: UsdImagingGLEngine on the
// platform's own graphics API (Metal on the Mac, through Hgi), with
// presentation off, reading the colour AOV back to the CPU. No window and
// no OpenGL context are needed.
#include "helper.h"

#include <pxr/base/gf/frustum.h>
#include <pxr/base/gf/half.h>
#include <pxr/base/gf/range3d.h>
#include <pxr/imaging/cameraUtil/framing.h>
#include <pxr/imaging/glf/simpleLight.h>
#include <pxr/imaging/glf/simpleMaterial.h>
#include <pxr/imaging/hd/aov.h>
#include <pxr/imaging/hd/driver.h>
#include <pxr/imaging/hd/renderBuffer.h>
#include <pxr/imaging/hd/types.h>
#include <pxr/imaging/hdx/tokens.h>
#include <pxr/imaging/hgi/hgi.h>
#include <pxr/imaging/hgi/tokens.h>
#include <pxr/usd/usdGeom/bboxCache.h>
#include <pxr/usd/usdGeom/metrics.h>
#include <pxr/usd/usdGeom/tokens.h>
#include <pxr/usd/usdLux/lightAPI.h>
#include <pxr/usdImaging/usdImagingGL/engine.h>

#include <cmath>
#include <cstring>

PXR_NAMESPACE_USING_DIRECTIVE

namespace operandi_hydra {

namespace {

bool stage_has_lights(const UsdStageRefPtr& stage) {
    for (const UsdPrim& prim : stage->Traverse()) {
        if (prim.HasAPI<UsdLuxLightAPI>()) return true;
    }
    return false;
}

// A camera looking at the whole stage from above and to the side, for
// `usd` files that have no camera.
void frame_stage(const RenderRequest& r, GfMatrix4d* view, GfMatrix4d* projection) {
    UsdGeomBBoxCache cache(r.time, {UsdGeomTokens->default_, UsdGeomTokens->render});
    GfRange3d box = cache.ComputeWorldBound(r.stage->GetPseudoRoot()).ComputeAlignedRange();
    if (box.IsEmpty()) box = GfRange3d(GfVec3d(-1), GfVec3d(1));
    const GfVec3d centre = box.GetMidpoint();
    const double radius = std::max(box.GetSize().GetLength() * 0.5, 1e-3);
    const bool z_up = UsdGeomGetStageUpAxis(r.stage) == UsdGeomTokens->z;
    const GfVec3d up = z_up ? GfVec3d(0, 0, 1) : GfVec3d(0, 1, 0);
    const GfVec3d toward = z_up ? GfVec3d(1.0, -1.4, 0.8) : GfVec3d(1.0, 0.8, 1.4);
    const double fov = 40.0;
    const double distance = radius / std::sin(fov * 0.5 * M_PI / 180.0);
    GfFrustum frustum;
    frustum.SetPerspective(fov, double(r.width) / double(r.height), distance * 0.01,
                           distance * 4.0);
    *view = GfMatrix4d().SetLookAt(centre + toward.GetNormalized() * distance, centre, up);
    *projection = frustum.ComputeProjectionMatrix();
}

float component(const uint8_t* data, HdFormat component_format, size_t index) {
    switch (component_format) {
        case HdFormatFloat32: return reinterpret_cast<const float*>(data)[index];
        case HdFormatFloat16: return float(reinterpret_cast<const GfHalf*>(data)[index]);
        case HdFormatUNorm8: return data[index] / 255.0f;
        default: return 0.0f;
    }
}

}  // namespace

bool render_with_storm(const RenderRequest& r, Picture* out, std::string* error) {
    // The Hgi outlives the engine that draws with it.
    HgiUniquePtr hgi = Hgi::CreatePlatformDefaultHgi();
    if (!hgi || !hgi->IsBackendSupported()) {
        *error = "This computer's graphics card can't run Storm (no supported Hgi backend)";
        return false;
    }
    {
        UsdImagingGLEngine::Parameters params;
        params.driver = HdDriver{HgiTokens->renderDriver, VtValue(hgi.get())};
        params.rendererPluginId = TfToken("HdStormRendererPlugin");
        params.gpuEnabled = true;
        UsdImagingGLEngine engine(params);
        if (engine.GetCurrentRendererId() != params.rendererPluginId) {
            *error = "Storm (HdStormRendererPlugin) didn't load: its plugin description "
                     "wasn't found (usd-plugins/ in the kit)";
            return false;
        }
        engine.SetEnablePresentation(false);
        engine.SetRendererAov(HdAovTokens->color);
        engine.SetRenderBufferSize(GfVec2i(r.width, r.height));
        engine.SetFraming(CameraUtilFraming(GfRect2i(GfVec2i(0, 0), r.width, r.height)));
        engine.SetRendererSetting(TfToken("domeLightCameraVisibility"), VtValue(r.dome_visible));
        if (!r.camera.IsEmpty()) {
            engine.SetCameraPath(r.camera);
        } else {
            GfMatrix4d view, projection;
            frame_stage(r, &view, &projection);
            engine.SetCameraState(view, projection);
        }
        // Storm only gathers the scene's own lights once it has a lighting
        // state, so always give it one: empty (no ambient, no fill) unless
        // a `usd` preview has no lights of its own.
        GlfSimpleLightVector extra_lights;
        GfVec4f ambient(0, 0, 0, 1);
        if (r.camera_light_if_unlit && !stage_has_lights(r.stage)) {
            GlfSimpleLight light;
            light.SetIsCameraSpaceLight(true);
            light.SetPosition(GfVec4f(0, 0, 0, 1));
            extra_lights.push_back(light);
            ambient = GfVec4f(0.05f, 0.05f, 0.05f, 1.0f);
        }
        GlfSimpleMaterial material;
        engine.SetLightingState(extra_lights, material, ambient);

        UsdImagingGLRenderParams render;
        render.frame = r.time;
        render.enableLighting = true;
        render.enableSceneLights = true;
        render.enableSceneMaterials = true;
        render.clearColor = r.clear;
        // Linear, scene-referred values: no display transform.
        render.colorCorrectionMode = HdxColorCorrectionTokens->disabled;
        render.cullStyle = UsdImagingGLCullStyle::CULL_STYLE_NOTHING;

        // Storm usually finishes in one pass; textures and MaterialX
        // shaders can take a few more while they load.
        const int max_passes = 200;
        for (int pass = 0; pass < max_passes; ++pass) {
            engine.Render(r.stage->GetPseudoRoot(), render);
            if (r.progress) r.progress(std::min(1.0f, float(pass + 1) / 4.0f));
            if (engine.IsConverged()) break;
            if (r.cancelled && r.cancelled()) break;
        }

        HdRenderBuffer* buffer = engine.GetAovRenderBuffer(HdAovTokens->color);
        if (!buffer) {
            *error = "Storm drew no colour picture";
            return false;
        }
        buffer->Resolve();
        const HdFormat format = buffer->GetFormat();
        const HdFormat component_format = HdGetComponentFormat(format);
        const size_t components = HdGetComponentCount(format);
        const int width = int(buffer->GetWidth());
        const int height = int(buffer->GetHeight());
        const auto* data = static_cast<const uint8_t*>(buffer->Map());
        if (!data || width <= 0 || height <= 0) {
            if (data) buffer->Unmap();
            *error = "Storm's colour picture couldn't be read back";
            return false;
        }
        out->width = width;
        out->height = height;
        out->rgba.assign(size_t(width) * height * 4, 0.0f);
        // Hydra's buffers start at the bottom row; pictures start at the top.
        for (int y = 0; y < height; ++y) {
            const size_t src_row = size_t(height - 1 - y) * width;
            for (int x = 0; x < width; ++x) {
                const size_t src = (src_row + x) * components;
                float* dst = &out->rgba[(size_t(y) * width + x) * 4];
                for (size_t c = 0; c < 4; ++c) {
                    dst[c] = c < components ? component(data, component_format, src + c)
                                            : 1.0f;
                }
            }
        }
        buffer->Unmap();
    }
    return true;
}

}  // namespace operandi_hydra
