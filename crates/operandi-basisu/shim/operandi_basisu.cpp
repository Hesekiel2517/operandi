// Operandi's C shim over the Basis Universal KTX2 transcoder: one call
// that turns a KTX2 file's first image (level 0, layer 0, face 0) into
// plain pixels. SPDX-License-Identifier: GPL-3.0-or-later
#include "basisu_transcoder.h"
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <mutex>

extern "C" {

// Pixels of a KTX2 picture. `hdr` 0: `pixels` holds width × height RGBA
// bytes; 1: RGBA half floats (8 bytes a pixel). `srgb` 1 when the file
// says its colours are sRGB-encoded. Returns 0 on success, else an error
// code (1 not KTX2 / unreadable, 2 can't start, 3 transcode failed, 4 out
// of memory). Free `pixels` with operandi_basisu_free.
int operandi_basisu_ktx2(const uint8_t *data, size_t len, uint32_t *width, uint32_t *height,
                         int *hdr, int *srgb, uint8_t **pixels, size_t *size) {
    static std::once_flag once;
    std::call_once(once, [] { basist::basisu_transcoder_init(); });
    *pixels = nullptr;
    *size = 0;
    if (len > 0xFFFFFFFFu) return 1;
    basist::ktx2_transcoder t;
    if (!t.init(data, static_cast<uint32_t>(len))) return 1;
    if (!t.start_transcoding()) return 2;
    basist::ktx2_image_level_info info;
    if (!t.get_image_level_info(info, 0, 0, 0)) return 2;
    const uint32_t w = info.m_orig_width, h = info.m_orig_height;
    const bool is_hdr = t.is_hdr();
    const size_t bytes = size_t(w) * h * (is_hdr ? 8 : 4);
    uint8_t *out = static_cast<uint8_t *>(std::malloc(bytes ? bytes : 1));
    if (!out) return 4;
    const auto fmt = is_hdr ? basist::transcoder_texture_format::cTFRGBA_HALF
                            : basist::transcoder_texture_format::cTFRGBA32;
    if (!t.transcode_image_level(0, 0, 0, out, w * h, fmt)) {
        std::free(out);
        return 3;
    }
    *width = w;
    *height = h;
    *hdr = is_hdr ? 1 : 0;
    *srgb = t.is_srgb() ? 1 : 0;
    *pixels = out;
    *size = bytes;
    return 0;
}

void operandi_basisu_free(uint8_t *pixels) { std::free(pixels); }
}
