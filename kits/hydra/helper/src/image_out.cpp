// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// Writing pictures with OpenUSD's own image writers (Hio): EXR as 32-bit
// float RGBA, PNG as 8-bit sRGB.
#include "helper.h"

#include <pxr/imaging/hio/image.h>

#include <algorithm>
#include <cmath>
#include <cstdint>

PXR_NAMESPACE_USING_DIRECTIVE

namespace operandi_hydra {

namespace {

uint8_t to_srgb8(float linear) {
    float v = std::clamp(linear, 0.0f, 1.0f);
    v = v <= 0.0031308f ? v * 12.92f : 1.055f * std::pow(v, 1.0f / 2.4f) - 0.055f;
    return uint8_t(std::lround(v * 255.0f));
}

bool ends_with(const std::string& s, const std::string& tail) {
    return s.size() >= tail.size() && s.compare(s.size() - tail.size(), tail.size(), tail) == 0;
}

}  // namespace

bool write_picture(const Picture& picture, const std::string& path, std::string* error) {
    HioImageSharedPtr image = HioImage::OpenForWriting(path);
    if (!image) {
        *error = "No image writer for " + path + " (Hio's image plugins weren't found)";
        return false;
    }
    HioImage::StorageSpec spec;
    spec.width = picture.width;
    spec.height = picture.height;
    spec.depth = 1;
    spec.flipped = false;
    std::vector<uint8_t> bytes;
    if (ends_with(path, ".png")) {
        bytes.resize(picture.rgba.size());
        for (size_t i = 0; i < picture.rgba.size(); ++i) {
            bytes[i] = (i % 4 == 3) ? uint8_t(std::lround(std::clamp(picture.rgba[i], 0.0f, 1.0f) * 255.0f))
                                    : to_srgb8(picture.rgba[i]);
        }
        spec.format = HioFormatUNorm8Vec4srgb;
        spec.data = bytes.data();
    } else {
        spec.format = HioFormatFloat32Vec4;
        spec.data = const_cast<float*>(picture.rgba.data());
    }
    if (!image->Write(spec)) {
        *error = "Couldn't write " + path;
        return false;
    }
    return true;
}

}  // namespace operandi_hydra
