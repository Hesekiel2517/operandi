// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// The graphics device Hydra draws with. On the Mac that is Metal, which
// needs nothing set up first. Elsewhere OpenUSD's default is OpenGL
// (HgiGL), which draws into whatever OpenGL context is current on the
// calling thread, so the helper makes one first: on Linux a headless EGL
// context (Mesa's "surfaceless" platform, so no window, X server or
// Wayland compositor is needed; just read/write access to a render node,
// /dev/dri/renderD*, which members of the `render` group have).
//
// libEGL is opened at run time with dlopen rather than linked, so the
// helper builds without EGL's development headers and still starts (and
// says why it can't draw) on a machine without EGL.
#include "helper.h"

#include <pxr/imaging/hgi/hgi.h>

#if defined(__linux__)
#include <dlfcn.h>
#endif

#include <cstdint>
#include <string>

PXR_NAMESPACE_USING_DIRECTIVE

namespace operandi_hydra {

namespace {

#if defined(__linux__)
// The few EGL types and values used here (EGL 1.5 and the
// EGL_MESA_platform_surfaceless / EGL_KHR_create_context extensions),
// declared locally so no EGL headers are needed to build.
using EGLDisplay = void*;
using EGLConfig = void*;
using EGLContext = void*;
using EGLSurface = void*;
using EGLint = int32_t;
using EGLBoolean = unsigned int;
using EGLenum = unsigned int;

constexpr EGLint EGL_NONE = 0x3038;
constexpr EGLint EGL_SURFACE_TYPE = 0x3033;
constexpr EGLint EGL_RENDERABLE_TYPE = 0x3040;
constexpr EGLint EGL_OPENGL_BIT = 0x0008;
constexpr EGLint EGL_PBUFFER_BIT = 0x0001;
constexpr EGLint EGL_WIDTH = 0x3057;
constexpr EGLint EGL_HEIGHT = 0x3056;
constexpr EGLenum EGL_OPENGL_API = 0x30A2;
constexpr EGLint EGL_CONTEXT_MAJOR_VERSION = 0x3098;
constexpr EGLint EGL_CONTEXT_MINOR_VERSION = 0x30FB;
constexpr EGLint EGL_CONTEXT_OPENGL_PROFILE_MASK = 0x30FD;
constexpr EGLint EGL_CONTEXT_OPENGL_COMPATIBILITY_PROFILE_BIT = 0x00000002;
constexpr EGLenum EGL_PLATFORM_SURFACELESS_MESA = 0x31DD;
constexpr EGLenum EGL_PLATFORM_DEVICE_EXT = 0x313F;
EGLDisplay const EGL_NO_DISPLAY = nullptr;
EGLContext const EGL_NO_CONTEXT = nullptr;
EGLSurface const EGL_NO_SURFACE = nullptr;

struct Egl {
    EGLDisplay (*GetPlatformDisplay)(EGLenum, void*, const intptr_t*) = nullptr;
    EGLDisplay (*GetDisplay)(void*) = nullptr;
    EGLBoolean (*Initialize)(EGLDisplay, EGLint*, EGLint*) = nullptr;
    EGLBoolean (*BindAPI)(EGLenum) = nullptr;
    EGLBoolean (*ChooseConfig)(EGLDisplay, const EGLint*, EGLConfig*, EGLint, EGLint*) = nullptr;
    EGLContext (*CreateContext)(EGLDisplay, EGLConfig, EGLContext, const EGLint*) = nullptr;
    EGLBoolean (*MakeCurrent)(EGLDisplay, EGLSurface, EGLSurface, EGLContext) = nullptr;
    EGLSurface (*CreatePbufferSurface)(EGLDisplay, EGLConfig, const EGLint*) = nullptr;
    EGLint (*GetError)() = nullptr;
};

template <typename F>
bool load(void* lib, const char* name, F* out) {
    *out = reinterpret_cast<F>(dlsym(lib, name));
    return *out != nullptr;
}

std::string hex(EGLint code) {
    char text[16];
    snprintf(text, sizeof text, "0x%04X", unsigned(code));
    return text;
}

// Make a headless OpenGL 4.5 compatibility context current on this
// thread (Storm's OpenGL path needs 4.5; usdview uses the compatibility
// profile too). The context lives as long as the process.
bool make_headless_gl_context(std::string* error) {
    void* lib = dlopen("libEGL.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!lib) {
        *error = "OpenGL can't start: libEGL.so.1 isn't installed (Mesa's EGL, e.g. the "
                 "libegl1 package)";
        return false;
    }
    Egl egl;
    if (!load(lib, "eglGetDisplay", &egl.GetDisplay) ||
        !load(lib, "eglInitialize", &egl.Initialize) || !load(lib, "eglBindAPI", &egl.BindAPI) ||
        !load(lib, "eglChooseConfig", &egl.ChooseConfig) ||
        !load(lib, "eglCreateContext", &egl.CreateContext) ||
        !load(lib, "eglMakeCurrent", &egl.MakeCurrent) ||
        !load(lib, "eglCreatePbufferSurface", &egl.CreatePbufferSurface) ||
        !load(lib, "eglGetError", &egl.GetError)) {
        *error = "OpenGL can't start: libEGL.so.1 lacks the EGL 1.4 calls";
        return false;
    }
    load(lib, "eglGetPlatformDisplay", &egl.GetPlatformDisplay);

    // Surfaceless first (Mesa: a GPU without a window system); then the
    // first EGL device (NVIDIA's driver); then the default display, which
    // needs a running X server or Wayland compositor.
    EGLDisplay display = EGL_NO_DISPLAY;
    EGLint major = 0;
    EGLint minor = 0;
    auto try_display = [&](EGLDisplay d) {
        if (d != EGL_NO_DISPLAY && egl.Initialize(d, &major, &minor)) display = d;
    };
    if (egl.GetPlatformDisplay) {
        try_display(egl.GetPlatformDisplay(EGL_PLATFORM_SURFACELESS_MESA, nullptr, nullptr));
        if (display == EGL_NO_DISPLAY) {
            using QueryDevices = EGLBoolean (*)(EGLint, void**, EGLint*);
            QueryDevices query = nullptr;
            void* devices[8] = {};
            EGLint count = 0;
            if (load(lib, "eglQueryDevicesEXT", &query) && query(8, devices, &count) &&
                count > 0) {
                try_display(egl.GetPlatformDisplay(EGL_PLATFORM_DEVICE_EXT, devices[0], nullptr));
            }
        }
    }
    if (display == EGL_NO_DISPLAY) try_display(egl.GetDisplay(nullptr));
    if (display == EGL_NO_DISPLAY) {
        *error = "OpenGL can't start: no EGL display (" + hex(egl.GetError()) +
                 "). Is this user in the `render` group (access to /dev/dri/renderD*)?";
        return false;
    }
    if (!egl.BindAPI(EGL_OPENGL_API)) {
        *error = "OpenGL can't start: this EGL has no desktop OpenGL (" + hex(egl.GetError()) +
                 ")";
        return false;
    }
    // Hydra draws into its own framebuffers, but a few of Storm's passes
    // touch the default framebuffer too, which is incomplete (a GL error)
    // without a surface: a 1x1 off-screen surface stands in for a window.
    const EGLint config_attributes[] = {EGL_RENDERABLE_TYPE, EGL_OPENGL_BIT, EGL_SURFACE_TYPE,
                                        EGL_PBUFFER_BIT, EGL_NONE};
    EGLConfig config = nullptr;
    EGLint configs = 0;
    if (!egl.ChooseConfig(display, config_attributes, &config, 1, &configs) || configs < 1) {
        const EGLint any[] = {EGL_RENDERABLE_TYPE, EGL_OPENGL_BIT, EGL_NONE};
        if (!egl.ChooseConfig(display, any, &config, 1, &configs) || configs < 1) {
            config = nullptr;  // EGL_KHR_no_config_context
        }
    }
    const EGLint context_attributes[] = {
        EGL_CONTEXT_MAJOR_VERSION, 4, EGL_CONTEXT_MINOR_VERSION, 5,
        EGL_CONTEXT_OPENGL_PROFILE_MASK, EGL_CONTEXT_OPENGL_COMPATIBILITY_PROFILE_BIT,
        EGL_NONE};
    EGLContext context = egl.CreateContext(display, config, EGL_NO_CONTEXT, context_attributes);
    if (context == EGL_NO_CONTEXT) {
        *error = "OpenGL can't start: this graphics driver has no OpenGL 4.5 (" +
                 hex(egl.GetError()) + ")";
        return false;
    }
    EGLSurface surface = EGL_NO_SURFACE;
    if (config) {
        const EGLint size[] = {EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE};
        surface = egl.CreatePbufferSurface(display, config, size);
    }
    if (!egl.MakeCurrent(display, surface, surface, context)) {
        *error = "OpenGL can't start: a context without a window isn't supported here (" +
                 hex(egl.GetError()) + ")";
        return false;
    }
    return true;
}
#endif

}  // namespace

HgiUniquePtr make_hgi(std::string* error) {
#if defined(__linux__)
    // One context per process, made on the first call's thread (the
    // helper draws on one thread).
    static std::string gl_error;
    static const bool gl = make_headless_gl_context(&gl_error);
    if (!gl) {
        *error = gl_error;
        return nullptr;
    }
#endif
    HgiUniquePtr hgi = Hgi::CreatePlatformDefaultHgi();
    if (!hgi || !hgi->IsBackendSupported()) {
        *error = "This computer's graphics card can't run Hydra (no supported Hgi backend)";
        return nullptr;
    }
    return hgi;
}

}  // namespace operandi_hydra
