# Plasticity Link for Operandi

Brings the file open in [Plasticity](https://www.plasticity.xyz) into
Operandi and sends meshes back, through Plasticity's own connection server.
A port of [plasticity_link](https://github.com/Hesekiel2517/plasticity_link)
(the Modo bridge).

Two ways to use it:

- **The kit** (kit API 2): a lasting connection with a live link, as in
  Modo. Needs an Operandi with kit API 2.
- **Two scripts** (`plasticity_refresh.py`, `plasticity_push.py`) for any
  Operandi with Python scripting: one refresh or push per run.

Both need Python scripting on: Preferences > Defaults > Application >
Experimental > Python scripting (preview). In Plasticity choose File >
Run connection server first.

## The kit

```
operandi.kit.install path:{<this folder or its zip>}
operandi.kit.enable id:plasticity_link
plasticity_link.connect                  (server:host:port, default localhost:8980)
plasticity_link.refresh                  (visible:true for the visible objects only)
plasticity_link.liveLink on:true         every change in Plasticity comes over
plasticity_link.push                     the active mesh goes to Plasticity
plasticity_link.refacet facets:quad      ngon, quad or tri
plasticity_link.status
plasticity_link.disconnect
```

The file arrives under a group `Plasticity <file>`, Plasticity's groups as
group locators and each solid or sheet as a mesh. CAD faces stay ngons
(Plasticity facets them again for this), materials come in as
`Plasticity_Mat_<id>` tags, and objects hidden in Plasticity arrive
hidden. Items carry tags (`PLKD`, `PLID`, `PLFN`), so a refresh, a live
update or a saved and reopened scene updates the same items. Each refresh,
live update, refacet and push is its own undo step. A pushed mesh keeps its
Plasticity id in `PLOUT`, so pushing again updates the same object.

## The scripts

Copy this folder into Operandi's `Scripts` folder and run
`plasticity_refresh.py` or `plasticity_push.py` with System > Run Script….
They do what `refresh` and `push` do, in one go. On an Operandi without
item tags they remember the items only while Operandi runs.

## Settings

Put a `plasticity_settings.json` in this folder with any of these keys
(`python/plink/config.py`):

| Key | Default | |
|---|---|---|
| `server` | `localhost:8980` | Plasticity's connection server |
| `only_visible` | `false` | Bring only what is visible in Plasticity |
| `unit_scale` | `1.0` | Scale on the way in (and back out on push) |
| `z_up_to_y_up` | `false` | Turn Z-up into Y-up |
| `facets` | `ngon` | `ngon`, `quad` or `tri` (`tri` skips the refacet) |
| `tolerance`, `angle` | `0.01`, `0.35` | Facet tolerance and angle (radians) |
| `materials` | `true` | Material tags per Plasticity material |

## Not ported yet

- Exact normals and hard edges (`mesh_set` writes points and polygons;
  smoothing follows Operandi's smoothing angle).
- The panel (kit panels come later in kit API 2), Outbox folders,
  Refresh Selected, Auto-Refresh on Save, instance and replicator
  detection, Preview mode and the CAD utilities (parts, borders, bevel,
  auto UV).

## Test without Plasticity

`tests/fake_plasticity.py [port]` plays Plasticity's server with a group
and two cubes, and one live edit after the live link turns on. Point
`server` at it (`127.0.0.1:<port>`). Operandi's test
`the_plasticity_kit_refreshes_lives_and_pushes_with_a_fake_server`
(`cargo test -p operandi-python --features python -- plasticity --ignored`)
drives the whole kit against it.

## Licence

MIT, (c) 2026 Leonard Billeke (`LICENSE`); third-party notices in
`THIRD_PARTY_NOTICES.md`.
