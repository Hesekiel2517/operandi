<!-- help-ids: operandi.view3d.lookEnvironment operandi.view3d.toneMapping operandi.view3d.exposure ; template: concept ; since: 0.1.0 -->
# Seeing a glTF model as it will look

The **Advanced** shading style draws a material the way glTF viewers and game engines show it, so what you see in the viewport is what the exported file looks like. Pick **Advanced** in the view header's shading menu, then set the light in **Viewport Properties** (**O**) > **Advanced Options** > **glTF Look**.

## What the Advanced style shows

Besides colour, metal, roughness, normal maps, clearcoat and emission, the Advanced style draws the extras glTF materials use:

- **Glass and refraction.** See-through materials bend what is behind them by their IOR. Rough glass blurs it, and **Dispersion** splits it into colours at the edges. Turn on **Show Material Transparency** in Preferences > Display to see through them.
- **Thin film** (iridescence): a soap-bubble shimmer that changes colour with the angle, from **Thin Film Thickness** and **Thin Film IOR**.
- **Sheen** for cloth and velvet, in its own colour and roughness.
- **Clearcoat** with its own IOR.
- **Anisotropy**: highlights stretched along the texture's U direction, as on brushed metal.
- **Vertex colours** tint the base colour where the material has a **Vertex Colors** layer, as glTF's colour attribute does.
- **Texture offsets**: an Image Map's **Tile Offset** moves the picture in the view as it does in a render.

## glTF Look settings

All of them are off by default, so the Advanced style looks as it always has until you change them. Each view keeps its own.

| Setting | What it does |
|---|---|
| **Environment** | **Scene** lights the view with the scene's environment. **Studio** (neutral) and **Warm Studio** light it with a built-in photo studio instead. With **Background** set to **Environment** the studio also shows behind the model. |
| **Tone Mapping** | **None** clips light brighter than white. **PBR Neutral** keeps colours true and only eases the brightest parts, as most glTF viewers do. **ACES** gives a filmic curve with more contrast. |
| **Exposure** | Brighter or darker in stops (EV): +1 doubles the light, −1 halves it. |

The same settings can be set from scripts: `operandi.view3d.lookEnvironment Studio`, `operandi.view3d.toneMapping {PBR Neutral}` and `operandi.view3d.exposure 0.5`; add `?` to read one.

## Tips

- For a quick check before export, choose **Studio** and **PBR Neutral**: that is close to how online glTF viewers show a model.
- The studio pictures are lit from above, so turn the model rather than the view to see a highlight move across it.
- Rendering doesn't use the glTF Look; it only changes the viewport.

## Related

- [glTF files](gltf-files.md)
- [View menu](../menus/view.md)
