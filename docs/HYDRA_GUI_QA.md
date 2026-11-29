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
   camera. The status line's notes include "Storm can't draw shadows on
   macOS yet (an OpenUSD limit); use Cycles for shadows".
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

# Hydra H2 — GUI check (about 10 minutes)

QA build from branch `hydra-h2` (`OPERANDI_CYCLES=1 scripts/bundle-dev.sh`).
Mac only.

1. **Normal maps (imported USD).** Import Apple's toy biplane
   (`~/Developer/Operandi-Content/usd-samples/apple/toy_biplane_realistic.usdz`),
   F9 with Cycles: the paint shows its small dents and scratches. Pick
   **Storm (Hydra)**, F9: the same dents show. (Reference pictures:
   `development/hydra/qa/biplane-normal-{cycles,storm}.png` in the
   worktree.)
2. **The Renderer list.** Render item ▸ **Settings** ▸ **Renderer**: Storm
   (Hydra) is listed once, as before. (Another Hydra renderer, if you have
   one installed beside the kit, shows as "<name> (Hydra)".)
3. **Storm's settings.** With **Storm (Hydra)** chosen, a **Renderer
   Settings** section sits right under **Renderer** with six rows (Enable
   Tiny Prim Culling, Maximum Number of Lights, two volume Step Size rows,
   two memory rows, Enable Exposure Compensation). Labels are Title Case,
   right-aligned; long ones end in "…" and show in full in the tooltip.
   Switch to **Cycles**: the section goes away.
4. **A setting changes the render.** Back on Storm, set **Maximum Number of
   Lights** to 0, F9: the cube is black (no lights). Ctrl+Z puts 16 back
   (one undo step); F9 lights it again. The status circle shows a
   non-default value while it's 0.
5. **Saved with the scene.** Set Maximum Number of Lights to 4, save,
   reopen: still 4. Switch to Cycles and back to Storm: still 4.
6. **Outputs.** Add Render Outputs **Depth**, **Shading Normal**,
   **Segment ID** and **UV Coordinates**, render with Storm: Depth,
   Shading Normal and Segment ID come back filled (Depth dark near the
   camera, Segment flat colours per item); the notes say Storm doesn't
   make UV Coordinates, which stays empty.
7. **No shadows (known).** A cube over a plane under a directional light
   renders without a shadow in Storm; the notes still say "Storm draws no
   shadows in this version".
8. **Script.** `operandi.render.rendererSetting` (with Storm chosen) prints
   the settings as JSON; `operandi.render.rendererSetting key:maxLights
   value:8` sets one; with Cycles chosen it says Cycles has no renderer
   settings of its own.
