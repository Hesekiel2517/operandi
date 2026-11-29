// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// Reading an Operandi render snapshot (ORS version 1): scene.json plus the
// binary arrays in scene.bin. The format is described in full in
// docs/guide/src/kits/ors.md; this reader follows that page alone.
#pragma once

#include <pxr/base/gf/matrix4d.h>
#include <pxr/base/gf/vec3f.h>
#include <pxr/base/js/value.h>
#include <pxr/pxr.h>

#include <cstdint>
#include <string>
#include <vector>

namespace operandi_hydra {

struct Snapshot {
    std::string folder;
    pxr::JsObject json;
    std::vector<uint8_t> bin;
};

// Read <folder>/scene.json and scene.bin. False with `error` set when the
// folder isn't a version-1 snapshot.
bool read_snapshot(const std::string& folder, Snapshot* out, std::string* error);

// Small accessors that tolerate missing keys and nulls (readers must
// ignore what they don't know, and optional keys may be absent).
const pxr::JsObject* object_at(const pxr::JsObject& o, const char* key);
const pxr::JsArray* array_at(const pxr::JsObject& o, const char* key);
bool has(const pxr::JsObject& o, const char* key);
double number(const pxr::JsValue& v, double fallback = 0.0);
double number_at(const pxr::JsObject& o, const char* key, double fallback = 0.0);
bool flag_at(const pxr::JsObject& o, const char* key, bool fallback = false);
std::string string_at(const pxr::JsObject& o, const char* key, const std::string& fallback = "");
pxr::GfVec3f vec3_at(const pxr::JsObject& o, const char* key, pxr::GfVec3f fallback);
std::vector<double> numbers_at(const pxr::JsObject& o, const char* key);

// A row-major 3x4 transform (p' = M · (p, 1)) as OpenUSD's row-vector
// matrix (p' = p · M). `m` holds 12 numbers.
pxr::GfMatrix4d ors_matrix(const double* m);
// The transform under `key`, identity when absent or malformed.
pxr::GfMatrix4d transform_at(const pxr::JsObject& o, const char* key);

// The array a descriptor names ({"offset", "count", "type"}), checked
// against `type` and the size of scene.bin. `count` elements of `width`
// values each. False with `error` set when it doesn't fit.
bool floats(const Snapshot& s, const pxr::JsValue& descriptor, const char* type, int width,
            std::vector<float>* out, std::string* error);
bool uints(const Snapshot& s, const pxr::JsValue& descriptor, const char* type, int width,
           std::vector<uint32_t>* out, std::string* error);

}  // namespace operandi_hydra
