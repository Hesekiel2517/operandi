// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// The ORS reader (docs/guide/src/kits/ors.md).
#include "ors.h"

#include <pxr/base/js/json.h>

#include <cstring>
#include <fstream>
#include <sstream>

PXR_NAMESPACE_USING_DIRECTIVE

namespace operandi_hydra {

namespace {

bool read_file(const std::string& path, std::vector<uint8_t>* out) {
    std::ifstream in(path, std::ios::binary);
    if (!in) return false;
    in.seekg(0, std::ios::end);
    const std::streamoff size = in.tellg();
    if (size < 0) return false;
    in.seekg(0);
    out->resize(size_t(size));
    return size == 0 || bool(in.read(reinterpret_cast<char*>(out->data()), size));
}

// The bytes a descriptor names, after checking it.
const uint8_t* locate(const Snapshot& s, const JsValue& descriptor, const char* type,
                      size_t element_bytes, size_t* count, std::string* error) {
    if (!descriptor.IsObject()) {
        *error = "an array descriptor isn't an object";
        return nullptr;
    }
    const JsObject& d = descriptor.GetJsObject();
    const std::string actual = string_at(d, "type");
    if (actual != type) {
        *error = "expected a " + std::string(type) + " array, found " + actual;
        return nullptr;
    }
    const double offset = number_at(d, "offset", -1);
    const double n = number_at(d, "count", -1);
    if (offset < 0 || n < 0) {
        *error = "an array descriptor has no offset or count";
        return nullptr;
    }
    const uint64_t start = uint64_t(offset);
    const uint64_t bytes = uint64_t(n) * element_bytes;
    if (start > s.bin.size() || bytes > s.bin.size() - start) {
        *error = "an array runs past the end of scene.bin";
        return nullptr;
    }
    *count = size_t(n);
    return s.bin.data() + start;
}

}  // namespace

bool read_snapshot(const std::string& folder, Snapshot* out, std::string* error) {
    out->folder = folder;
    std::vector<uint8_t> text;
    if (!read_file(folder + "/scene.json", &text)) {
        *error = "No scene.json in " + folder + " (not a render snapshot)";
        return false;
    }
    JsParseError parse;
    JsValue root = JsParseString(std::string(text.begin(), text.end()), &parse);
    if (!root.IsObject()) {
        std::ostringstream m;
        m << "scene.json isn't valid JSON (line " << parse.line << ", column " << parse.column
          << ": " << parse.reason << ")";
        *error = m.str();
        return false;
    }
    out->json = root.GetJsObject();
    if (string_at(out->json, "format") != "operandi-render-snapshot") {
        *error = "scene.json isn't an Operandi render snapshot";
        return false;
    }
    const double version = number_at(out->json, "version", 0);
    if (version != 1) {
        *error = "This helper reads render snapshot version 1, not " +
                 std::to_string(int(version));
        return false;
    }
    if (!read_file(folder + "/scene.bin", &out->bin)) {
        // A snapshot with nothing in it may have no arrays at all.
        out->bin.clear();
    }
    return true;
}

const JsObject* object_at(const JsObject& o, const char* key) {
    auto it = o.find(key);
    return it != o.end() && it->second.IsObject() ? &it->second.GetJsObject() : nullptr;
}

const JsArray* array_at(const JsObject& o, const char* key) {
    auto it = o.find(key);
    return it != o.end() && it->second.IsArray() ? &it->second.GetJsArray() : nullptr;
}

bool has(const JsObject& o, const char* key) {
    auto it = o.find(key);
    return it != o.end() && !it->second.IsNull();
}

double number(const JsValue& v, double fallback) {
    if (v.IsReal()) return v.GetReal();
    if (v.IsInt()) return double(v.GetInt64());
    if (v.IsUInt64()) return double(v.GetUInt64());
    return fallback;
}

double number_at(const JsObject& o, const char* key, double fallback) {
    auto it = o.find(key);
    return it == o.end() ? fallback : number(it->second, fallback);
}

bool flag_at(const JsObject& o, const char* key, bool fallback) {
    auto it = o.find(key);
    return it != o.end() && it->second.IsBool() ? it->second.GetBool() : fallback;
}

std::string string_at(const JsObject& o, const char* key, const std::string& fallback) {
    auto it = o.find(key);
    return it != o.end() && it->second.IsString() ? it->second.GetString() : fallback;
}

std::vector<double> numbers_at(const JsObject& o, const char* key) {
    std::vector<double> out;
    if (const JsArray* a = array_at(o, key)) {
        for (const JsValue& v : *a) out.push_back(number(v));
    }
    return out;
}

GfVec3f vec3_at(const JsObject& o, const char* key, GfVec3f fallback) {
    const std::vector<double> v = numbers_at(o, key);
    return v.size() == 3 ? GfVec3f(float(v[0]), float(v[1]), float(v[2])) : fallback;
}

GfMatrix4d ors_matrix(const double* m) {
    // ORS columns are OpenUSD's rows; ORS's last column is the translation.
    return GfMatrix4d(m[0], m[4], m[8], 0.0,
                      m[1], m[5], m[9], 0.0,
                      m[2], m[6], m[10], 0.0,
                      m[3], m[7], m[11], 1.0);
}

GfMatrix4d transform_at(const JsObject& o, const char* key) {
    const std::vector<double> m = numbers_at(o, key);
    return m.size() == 12 ? ors_matrix(m.data()) : GfMatrix4d(1.0);
}

bool floats(const Snapshot& s, const JsValue& descriptor, const char* type, int width,
            std::vector<float>* out, std::string* error) {
    size_t count = 0;
    const uint8_t* p = locate(s, descriptor, type, size_t(width) * 4, &count, error);
    if (!p) return false;
    out->resize(count * width);
    if (!out->empty()) std::memcpy(out->data(), p, out->size() * 4);
    return true;
}

bool uints(const Snapshot& s, const JsValue& descriptor, const char* type, int width,
           std::vector<uint32_t>* out, std::string* error) {
    size_t count = 0;
    const uint8_t* p = locate(s, descriptor, type, size_t(width) * 4, &count, error);
    if (!p) return false;
    out->resize(count * width);
    if (!out->empty()) std::memcpy(out->data(), p, out->size() * 4);
    return true;
}

}  // namespace operandi_hydra
