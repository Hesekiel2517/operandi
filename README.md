# After Effects Export for Operandi

Takes cameras, lights and locators from Operandi to After Effects with
their animation. Put them in an item group called **AE_Export** (Groups
panel), export, and run the written `.jsx` in After Effects
(File > Scripts > Run Script File...). It builds a new comp with:

- each **camera** as an After Effects camera: position and rotation keyed
  on every frame, Zoom from the field of view Operandi renders (focal
  length, film back and Film Fit), focus distance and aperture when depth
  of field is on;
- each **light** as an After Effects light: directional as Parallel, spot
  as Spot (cone and feather), point and the rest as Point, dome as
  Ambient, with its colour;
- every **other item** (Group Locators, locators, meshes) as a 3D null
  with position, rotation and scale keyed: something to parent layers to
  in After Effects.

The render camera goes on top. Without an AE_Export group, the selected
items go. With **Also Write .glb** the scene goes beside the `.jsx` as a
`.glb`, for After Effects' own 3D model import (File > Import), so the
geometry can be lined up against the same camera.

Needs an Operandi with Python scripting on (Preferences > Defaults >
Application > Experimental > Python scripting (preview)) and the kit
parts it reads: `operandi.item.list` with `groups` and
`operandi.scene.sample`. They come with the kit core branch
(operandi3d/operandi#179) plus the `ae-export-kit` change; until those are
merged, build Operandi from that branch.

## Using it

```
operandi.kit.install path:{<this folder or its zip>}
operandi.kit.enable id:ae_export
ae_export.export                                  the AE_Export group, the scene's range
ae_export.export path:{~/shots/sh010.jsx} start:1001 end:1100
ae_export.export scale:10 centre:false gltf:true   10 px per metre, origin top-left, plus .glb
ae_export.options                                 prints the settings
```

The **After Effects Export** panel holds the same values (file, item
group, pixels per metre, frame step, origin at comp centre, .glb) and an
Export button; Kits > After Effects > Export to After Effects runs it with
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

Everything is baked in world space, so parenting in Operandi doesn't
carry over (nothing in After Effects is parented). Angles are kept
continuous from frame to frame.

## Tests

- `python3 -I tests/test_aejsx.py`: axes, rotations, lens, continuity, and
  (with Node.js) the written script run against a stand-in of After
  Effects' object model (`tests/fake_ae.js`).
- `python3 -I tests/test_kit.py`: which items go, files, settings.
- `tests/operandi_tests.rs`: the whole kit against a real Operandi editor
  (see the file for how to run it).

Nothing here was tried in After Effects itself yet.

## Licence

MIT, see `LICENSE`. No third-party code: the script uses After Effects'
public scripting interface (Adobe's scripting guide), and the axis and
rotation conversion is the kit's own.
