// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// Finding OpenUSD's plugin descriptions at run time. OpenUSD looks for
// plugInfo.json files to learn which renderers, file formats and image
// readers exist; libusd_ms finds the ones in usd/ next to itself, and the
// rest (Storm itself, the EXR/PNG image plugins) the kit carries in
// usd-plugins/. Nothing comes from the environment unless it is set, so
// the helper is self-contained wherever the kit is.
#include "helper.h"

#include <pxr/base/plug/registry.h>

#include <cstdlib>
#include <filesystem>
#include <iterator>

#ifdef __APPLE__
#include <mach-o/dyld.h>
#endif
#ifdef _WIN32
#ifndef NOMINMAX
#define NOMINMAX
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#endif

namespace fs = std::filesystem;
PXR_NAMESPACE_USING_DIRECTIVE

namespace operandi_hydra {

namespace {

fs::path executable_path(const std::string& argv0) {
#ifdef __APPLE__
    char buffer[4096];
    uint32_t size = sizeof buffer;
    if (_NSGetExecutablePath(buffer, &size) == 0) {
        std::error_code ec;
        fs::path p = fs::canonical(buffer, ec);
        if (!ec) return p;
    }
#elif defined(_WIN32)
    wchar_t buffer[32768];
    const DWORD size = GetModuleFileNameW(nullptr, buffer, DWORD(std::size(buffer)));
    if (size > 0 && size < std::size(buffer)) {
        std::error_code ec;
        fs::path p = fs::canonical(fs::path(buffer), ec);
        if (!ec) return p;
    }
#endif
    std::error_code ec;
    fs::path p = fs::canonical(argv0, ec);
    return ec ? fs::path(argv0) : p;
}

}  // namespace

std::string kit_dir(const std::string& exe) {
    if (const char* dir = std::getenv("OPERANDI_KIT_DIR"); dir && *dir) return dir;
    // <kit>/bin/<platform>/operandi-hydra
    return executable_path(exe).parent_path().parent_path().parent_path().string();
}

void setup_plugins(const std::string& exe) {
    const fs::path kit = kit_dir(exe);
    // MaterialX's standard library (node definitions Storm compiles
    // MaterialX materials with). Must be set before OpenUSD reads it.
    const fs::path mtlx = kit / "materialx" / "libraries";
    if (!std::getenv("PXR_MTLX_STDLIB_SEARCH_PATHS") && fs::is_directory(mtlx)) {
#ifdef _WIN32
        _putenv_s("PXR_MTLX_STDLIB_SEARCH_PATHS", mtlx.string().c_str());
#else
        setenv("PXR_MTLX_STDLIB_SEARCH_PATHS", mtlx.c_str(), 1);
#endif
    }
    std::vector<std::string> folders;
    // Storm, Hio's image plugins and the shader registries.
    if (fs::is_directory(kit / "usd-plugins")) folders.push_back((kit / "usd-plugins").string());
    // Inside Operandi.app the app's own OpenUSD descriptions are in
    // Contents/Resources/usd, two folders above the kit.
    const fs::path app_usd = kit.parent_path().parent_path() / "usd";
    if (fs::is_regular_file(app_usd / "plugInfo.json")) folders.push_back(app_usd.string());
    // A standalone kit carries them in lib/usd (found by libusd_ms
    // itself; registering twice is harmless).
    if (fs::is_regular_file(kit / "lib" / "usd" / "plugInfo.json")) {
        folders.push_back((kit / "lib" / "usd").string());
    }
    // On Windows the DLLs sit beside the helper, and their usd/ with them.
    const fs::path beside = executable_path(exe).parent_path() / "usd";
    if (fs::is_regular_file(beside / "plugInfo.json")) folders.push_back(beside.string());
    if (!folders.empty()) PlugRegistry::GetInstance().RegisterPlugins(folders);
}

}  // namespace operandi_hydra
