# Hydra H0 + H1 — GUI check (about 5 minutes)

QA build from branch `hydra-h0-h1` (`OPERANDI_CYCLES=1 scripts/bundle-dev.sh`).
Mac only.

1. New scene (it has a camera, a directional light and the Environment),
   add a cube. Select **Render** at the top of the Shader Tree; in
   **Settings**, open **Renderer**: it offers **Storm (Hydra)** beside
   Cycles, with no "(not available …)" after it.
2. Pick **Storm (Hydra)** and press F9. Within a few seconds the Render
   window shows the cube lit by the light, the Environment's grey
   gradient behind it, framed exactly as a Cycles render of the same
   camera. The status line's notes include "Storm draws no shadows in
   this version".
3. Give the cube a red material with an image map on its colour (any
   PNG) and render again: the cube is red with the image on it.
4. Turn on Render Range over 3 frames with the cube keyed moving: three
   pictures, the cube in its place in each.
5. Run `operandi.kit.list`: `hydra 0.1.0 (on, bundled, renderers
   hydra.storm)`. Run `operandi.kit.disable id:hydra`: the Renderer shows
   `hydra.storm (missing)` in red and F9 says the kit isn't installed or
   is turned off. `operandi.kit.enable id:hydra` brings it back.
6. Quit, start Operandi with `OPERANDI_HYDRA_DUMP_USDA=1` in its
   environment, render with Storm: a note names `last-scene.usda` in the
   kit cache folder; it opens in a USD viewer and shows the same scene.
