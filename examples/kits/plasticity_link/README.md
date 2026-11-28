# Plasticity Link for Operandi

Brings the file open in [Plasticity](https://www.plasticity.xyz) into
Operandi and sends meshes back, through Plasticity's own connection server.
A port of [plasticity_link](https://github.com/Hesekiel2517/plasticity_link)
(the Modo bridge).

**Stage 1 (now): two scripts**, for Operandi's Python scripting (preview).
They need no change to Operandi. The live link, an Outbox and a panel
follow with kit API 2 (see "What's next").

## Use

1. Turn on Python scripting: Preferences > Defaults > Application >
   Experimental > Python scripting (preview).
2. Copy this folder into Operandi's `Scripts` folder (System > Run
   Script… opens there).
3. In Plasticity: File > Run connection server.
4. System > Run Script… > `plasticity_refresh.py`.

The file arrives under a group named `Plasticity <file>`, with
Plasticity's groups as group locators and each solid or sheet as a mesh.
CAD faces stay ngons (Plasticity facets them again for this), materials
come in as `Plasticity_Mat_<id>` tags, and objects hidden in Plasticity
arrive hidden. Run it again to update the same items; what was deleted in
Plasticity goes here too. The whole refresh is one undo step.

`plasticity_push.py` sends the active mesh to Plasticity; pushing the same
mesh again updates the same Plasticity object.

## Settings

Put a `plasticity_settings.json` next to the scripts with any of these
keys (`plink/config.py`):

| Key | Default | |
|---|---|---|
| `server` | `localhost:8980` | Plasticity's connection server |
| `only_visible` | `false` | Bring only what is visible in Plasticity |
| `unit_scale` | `1.0` | Scale on the way in (and back out on push) |
| `z_up_to_y_up` | `false` | Turn Z-up into Y-up |
| `facets` | `ngon` | `ngon`, `quad` or `tri` (`tri` skips the refacet) |
| `tolerance`, `angle` | `0.01`, `0.35` | Facet tolerance and angle (radians) |
| `materials` | `true` | Material tags per Plasticity material |

## Limits of stage 1

- Which item belongs to which Plasticity object is remembered while
  Operandi runs. After a restart, Refresh makes new items (delete the old
  group first). Item tags come with kit API 2.
- No exact normals and no hard edges yet: `mesh_set` writes points and
  polygons only. Smoothing follows Operandi's smoothing angle.
- No live link, Outbox, refacet presets or CAD utilities yet.
- No instance detection yet (`instancing.py` of the Modo bridge).

## Test without Plasticity

`tests/fake_plasticity.py [port]` plays Plasticity's server with a group
and two cubes. Point `server` at it (`127.0.0.1:<port>`).

## What's next (kit API 2)

A Python kit part with a background session (each Plasticity update its
own undo step), kit commands and a panel from `kit.toml`, a network
permission for `localhost:8980`, item tags and `mesh_set` with normals and
hard edges. Then the live link, Outbox, Refresh Selected and Refacet move
over from the Modo bridge.

## Licence

MIT, (c) 2026 Leonard Billeke (`LICENSE`); third-party notices in
`THIRD_PARTY_NOTICES.md`.
