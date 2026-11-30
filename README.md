# After Effects Export for Operandi

Takes cameras, lights and locators from Operandi to After Effects with
their animation. Put them in an item group called **AE_Export**
(Kits > After Effects > Add Selected to AE_Export, or the Groups panel),
export, and run the written `.jsx` in After Effects
(File > Scripts > Run Script File...). It builds a comp with:

- each **camera** as an After Effects camera: position and rotation keyed
  on every frame, Zoom from the field of view Operandi renders (focal
  length, film back and Film Fit), focus distance and aperture when depth
  of field is on;
- each **light** as an After Effects light: directional as Parallel, spot
  as Spot (cone and feather), point and the rest as Point, dome as
  Ambient, with intensity (Operandi's 3 is 100 %, `light_percent:`
  changes it; a hidden light is 0 %) and colour keyed;
- every **other item** (Group Locators, locators, meshes) as a 3D null
  with position, rotation and scale keyed: something to parent layers to
  in After Effects.

Layers are parented as the items are in Operandi (to the nearest
exported ancestor), so a null parented in Operandi carries its children
in After Effects too; `hierarchy:false` bakes everything in world space.
The render camera goes on top; its **lens shift** (film offset) becomes
an adjustment layer "Operandi Lens Shift" with a Transform effect that
shifts everything under it, which is what a shifted film does.

**Where it goes** (`into:`): a new comp (default), the comp open in After
Effects (`active`), or the project's comp called `comp:` (`name`; a new
one when there is none). In a comp of another size the layers are
centred there and Zoom keeps the field of view. Running an export into
the same comp again updates its layers (found by their comment
`operandi:<id>:<kind>`) instead of adding copies, so what you parented
to them in After Effects stays; layers of items no longer exported go.

Without an AE_Export group, the selected items go. With **Also Write .glb** the scene goes beside the `.jsx` as a
`.glb`, for After Effects' own 3D model import (File > Import), so the
geometry can be lined up against the same camera.

Needs an Operandi with Python scripting on (Preferences > Defaults >
Application > Experimental > Python scripting (preview)) and the kit
parts it uses: `operandi.item.list` with `groups`,
`operandi.scene.sample` and `operandi.itemGroup.add/remove`. They come with the kit core branch
(operandi3d/operandi#179) plus the `ae-export-kit` change; until those are
merged, build Operandi from that branch.

## Using it

```
operandi.kit.install path:{<this folder or its zip>}
operandi.kit.enable id:ae_export
ae_export.export                                  the AE_Export group, the scene's range
ae_export.export path:{~/shots/sh010.jsx} start:1001 end:1100
ae_export.export scale:10 centre:false gltf:true   10 px per metre, origin top-left, plus .glb
ae_export.export into:name comp:{SH010}           into (or updating) the comp SH010
ae_export.export into:active hierarchy:false      into the open comp, all in world space
ae_export.addToGroup                              the selected items into AE_Export
ae_export.removeFromGroup                         and out again
ae_export.options                                 prints the settings
```

The **After Effects Export** panel holds the same values (file, item
group, pixels per metre, frame step, origin at comp centre, into, comp
name, hierarchy, light %, .glb) with Add Selected and Export buttons; Kits > After Effects > Export to After Effects runs it with
the panel's values. Settings are kept in `ae_export_settings.json` in the
kit folder.

## How Operandi's scene lands in After Effects

| Operandi | After Effects |
|---|---|
| Y up, metres, right-handed | Y down, pixels; X right, Z into the screen |
| a point (x, y, z) | (x, -y, -z) x pixels per metre, + the comp's centre |
| a camera looks down -Z, +Y up | a camera looks down +Z, -Y up (no auto-orient) |
| world rotation M | C M C with C = diag(1, -1, -1), keyed as X/Y/Z Rotation (R = Rx Ry Rz), Orientation 0 |
| horizontal field of view after Film Fit | Zoom = comp width / 2 / tan(fov / 2) |
| frames start..end | comp starts at `start` (Start Timecode), one key per sampled frame |

A parented layer gets its transform relative to its parent (nulls'
anchor point is 0, so After Effects composes them exactly). Angles are
kept continuous from frame to frame.

## Tests

- `python3 -I tests/test_aejsx.py`: axes, rotations, lens, continuity,
  hierarchy (parent x local gives the world back), lights, and (with
  Node.js) the written script run against a stand-in of After Effects'
  object model (`tests/fake_ae.js`): a new comp, an update of it, an open
  comp of another size.
- `python3 -I tests/test_kit.py`: which items go, files, settings.
- `tests/operandi_tests.rs`: the whole kit against a real Operandi editor
  (see the file for how to run it).

Nothing here was tried in After Effects itself yet.

## Licence

MIT, see `LICENSE`. No third-party code: the script uses After Effects'
public scripting interface (Adobe's scripting guide), and the axis and
rotation conversion is the kit's own.
