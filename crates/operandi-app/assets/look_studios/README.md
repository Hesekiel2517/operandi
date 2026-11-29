# glTF Look studios

The two built-in environments of Viewport Properties > Advanced Options >
glTF Look > Environment are HDRIs from Poly Haven (polyhaven.com), CC0 /
public domain; thanks to Poly Haven and their photographers. Both are the
1k (1024×512) Radiance `.hdr` downloads, unchanged, as Leonard Billeke's
glTF kit ships them:

- `studio_small_09_1k.hdr`: Studio
- `brown_photostudio_02_1k.hdr`: Warm Studio

`src/graphics/environment_gpu.rs` (`look_studio`) builds them in; the
licence note is in `docs/licenses/polyhaven-hdris/license.txt`.
