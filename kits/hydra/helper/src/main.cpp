// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// operandi-hydra: Operandi's Hydra renderer kit helper.
//
//   operandi-hydra usd <file.usd> <out.exr|out.png> [--width W] [--height H] [--camera /Path]
//       Render a USD file with Storm (a camera in the file, else one that
//       frames the whole stage).
//   operandi-hydra stats <image.exr|png>
//       Print a picture's size, how much of it is covered (alpha > 0.5),
//       its mean colour and its centre pixel: the smoke tests read this.
//
//   operandi-hydra render <snapshot folder> <output folder>
//       Renderer-kit helper protocol 2 (docs/guide/src/kits/renderers.md):
//       read the render snapshot, build a USD stage from it in memory,
//       render it with Storm and write combined.exr.
//
// docs/guide/src/kits/hydra.md describes the kit.
#include "helper.h"
#include "stage.h"

#include <pxr/imaging/hio/image.h>
#include <pxr/usd/usdGeom/camera.h>

#include <cstdio>
#include <filesystem>
#include <pxr/usd/sdf/layer.h>
#include <cstdlib>
#include <cstring>
#include <iostream>
#include <sstream>

PXR_NAMESPACE_USING_DIRECTIVE
using namespace operandi_hydra;

namespace {

namespace fs = std::filesystem;

int usage() {
    std::cerr << "usage: operandi-hydra render <snapshot folder> <output folder>\n"
                 "       operandi-hydra usd <file.usd> <out.exr|out.png> [--width W] [--height H] "
                 "[--camera /Path]\n"
                 "       operandi-hydra stats <image>\n";
    return 2;
}

int render_usd_file(int argc, char** argv) {
    if (argc < 4) return usage();
    const std::string input = argv[2];
    const std::string output = argv[3];
    RenderRequest request;
    std::string camera;
    for (int i = 4; i < argc; ++i) {
        const std::string flag = argv[i];
        if (i + 1 >= argc) return usage();
        const char* value = argv[++i];
        if (flag == "--width") request.width = std::atoi(value);
        else if (flag == "--height") request.height = std::atoi(value);
        else if (flag == "--camera") camera = value;
        else return usage();
    }
    if (request.width <= 0 || request.height <= 0 || request.width > 16384 ||
        request.height > 16384) {
        std::cerr << "Width and height must be 1..16384\n";
        return 2;
    }
    request.stage = UsdStage::Open(input);
    if (!request.stage) {
        std::cerr << "Couldn't open " << input << "\n";
        return 1;
    }
    if (!camera.empty()) {
        request.camera = SdfPath(camera);
        if (!request.camera.IsAbsolutePath() ||
            !UsdGeomCamera(request.stage->GetPrimAtPath(request.camera))) {
            std::cerr << "No camera " << camera << " in " << input << "\n";
            return 1;
        }
    } else {
        for (const UsdPrim& prim : request.stage->Traverse()) {
            if (prim.IsA<UsdGeomCamera>()) {
                request.camera = prim.GetPath();
                break;
            }
        }
    }
    request.camera_light_if_unlit = true;
    Picture picture;
    std::string error;
    if (!render_with_storm(request, &picture, &error) || !write_picture(picture, output, &error)) {
        std::cerr << error << "\n";
        return 1;
    }
    std::cout << "Rendered " << input << " to " << output << " (" << picture.width << "x"
              << picture.height << ")\n";
    return 0;
}

// Protocol lines go to stdout, one per line, flushed at once so Operandi
// sees them while the frame renders.
void say(const char* key, const std::string& text) {
    std::cout << key << ": " << text << std::endl;
}

bool env_is(const char* name, const char* value) {
    const char* v = std::getenv(name);
    return v && std::strcmp(v, value) == 0;
}

int render_snapshot(int argc, char** argv) {
    if (argc != 4) return usage();
    const fs::path snapshot_dir = argv[2];
    const fs::path output = argv[3];
    const fs::path cancel = output / ".cancel";
    auto cancelled = [&] { return fs::exists(cancel); };
    std::error_code ec;
    fs::create_directories(output, ec);

    say("status", "Reading the snapshot");
    Snapshot snapshot;
    std::string error;
    if (!read_snapshot(snapshot_dir.string(), &snapshot, &error)) {
        std::cerr << "Storm (Hydra): " << error << "\n";
        return 1;
    }
    say("status", "Building the USD stage");
    BuildOptions options;
    if (const char* cache = std::getenv("OPERANDI_KIT_CACHE")) options.cache_dir = cache;
    BuiltScene scene;
    if (!build_stage(snapshot, options, &scene, &error)) {
        std::cerr << "Storm (Hydra): the snapshot couldn't be read: " << error << "\n";
        return 1;
    }
    say("progress", "0.1");
    for (const std::string& note : scene.notes) say("note", note);
    if (env_is("OPERANDI_HYDRA_DUMP_USDA", "1")) {
        // For opening in usdview: the exact stage Storm gets.
        const fs::path dump = output / "scene.usda";
        if (scene.stage->GetRootLayer()->Export(dump.string())) {
            std::string where = dump.string();
            // The output folder goes when the render ends, unless Operandi
            // keeps it; then the copy in the kit cache is the one to open.
            if (!env_is("OPERANDI_KEEP_RENDER_SNAPSHOT", "1") && !options.cache_dir.empty()) {
                const fs::path kept = fs::path(options.cache_dir) / "last-scene.usda";
                fs::create_directories(options.cache_dir, ec);
                fs::copy_file(dump, kept, fs::copy_options::overwrite_existing, ec);
                if (!ec) where = kept.string();
            }
            say("note", "USD stage written to " + where);
        } else {
            say("note", "The USD stage couldn't be written to " + dump.string());
        }
    }
    if (cancelled()) {
        std::cerr << "Cancelled before rendering\n";
        return 0;
    }

    say("status", "Rendering with Storm");
    RenderRequest request;
    request.stage = scene.stage;
    request.camera = scene.camera;
    request.width = scene.width;
    request.height = scene.height;
    request.clear = scene.clear;
    request.dome_visible = scene.dome_visible;
    request.cancelled = cancelled;
    request.progress = [](float p) {
        std::ostringstream text;
        text << 0.1f + 0.8f * p;
        say("progress", text.str());
    };
    Picture picture;
    if (!render_with_storm(request, &picture, &error)) {
        std::cerr << "Storm (Hydra): " << error << "\n";
        return 1;
    }
    say("status", "Writing the picture");
    // Written under another name, then renamed: Operandi never sees half a
    // file.
    const fs::path partial = output / "combined.partial.exr";
    if (!write_picture(picture, partial.string(), &error)) {
        std::cerr << "Storm (Hydra): " << error << "\n";
        return 1;
    }
    fs::rename(partial, output / "combined.exr", ec);
    if (ec) {
        std::cerr << "Storm (Hydra): couldn't save combined.exr: " << ec.message() << "\n";
        return 1;
    }
    say("picture", "combined");
    say("progress", "1");
    return 0;
}

int image_stats(int argc, char** argv) {
    if (argc != 3) return usage();
    HioImageSharedPtr image = HioImage::OpenForReading(argv[2]);
    if (!image) {
        std::cerr << "Couldn't read " << argv[2] << "\n";
        return 1;
    }
    const int width = image->GetWidth(), height = image->GetHeight();
    const HioFormat format = image->GetFormat();
    const bool is_float = format == HioFormatFloat32Vec4;
    const bool is_byte = format == HioFormatUNorm8Vec4 || format == HioFormatUNorm8Vec4srgb;
    if (!is_float && !is_byte) {
        std::cerr << "stats reads RGBA float or 8-bit pictures only\n";
        return 1;
    }
    std::vector<uint8_t> bytes(size_t(width) * height * (is_float ? 16 : 4));
    HioImage::StorageSpec spec;
    spec.width = width;
    spec.height = height;
    spec.format = format;
    spec.data = bytes.data();
    if (!image->Read(spec)) {
        std::cerr << "Couldn't read " << argv[2] << "\n";
        return 1;
    }
    auto value = [&](size_t i) {
        return is_float ? reinterpret_cast<const float*>(bytes.data())[i] : bytes[i] / 255.0f;
    };
    double sum[3] = {0, 0, 0};
    size_t covered = 0;
    const size_t pixels = size_t(width) * height;
    for (size_t p = 0; p < pixels; ++p) {
        for (int c = 0; c < 3; ++c) sum[c] += value(p * 4 + c);
        if (value(p * 4 + 3) > 0.5f) ++covered;
    }
    const size_t centre = (size_t(height / 2) * width + width / 2) * 4;
    std::printf("size %d %d covered %.4f mean %.5f %.5f %.5f centre %.5f %.5f %.5f %.5f\n", width,
                height, double(covered) / pixels, sum[0] / pixels, sum[1] / pixels,
                sum[2] / pixels, value(centre), value(centre + 1), value(centre + 2),
                value(centre + 3));
    return 0;
}

}  // namespace

int main(int argc, char** argv) {
    if (argc < 2) return usage();
    setup_plugins(argv[0]);
    const std::string mode = argv[1];
    if (mode == "render") return render_snapshot(argc, argv);
    if (mode == "usd") return render_usd_file(argc, argv);
    if (mode == "stats") return image_stats(argc, argv);
    return usage();
}
