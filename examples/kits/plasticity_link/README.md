# Plasticity Link for Operandi

Brings the file open in [Plasticity](https://www.plasticity.xyz) into
Operandi and sends meshes back, through Plasticity's own connection server.
A port of [plasticity_link](https://github.com/Hesekiel2517/plasticity_link)
(the Modo bridge).

Two ways to use it:

- **The kit** (kit API 2): a lasting connection with a live link, as in
  Modo. Needs an Operandi with kit API 2 and the parts the kit uses there
  (`operandi.put_items` with instances, `operandi.groups.*`, panel
  sections and icons); until those are in Operandi's main branch, use the
  Operandi branch this kit was last tested with (`plasticity-on-km`).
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
plasticity_link.refresh                  the file comes in, the Outbox goes out
plasticity_link.refresh selected:true    only the selected meshes, nothing removed
plasticity_link.liveLink on:true         every change in Plasticity comes over
plasticity_link.liveLink on:true selected:true   only the selected meshes' changes
plasticity_link.push                     the active mesh goes to Plasticity
plasticity_link.pushOutbox               every mesh under Outbox goes to Plasticity
plasticity_link.refacet facets:quad preset:fine shape:convex
                                         the selected meshes (or all) faceted again
plasticity_link.selectFaces              the selected polygons grow to whole CAD faces
plasticity_link.selectFaces fillets:true    and the fillets next to them
plasticity_link.selectBorders            the edges between CAD faces
plasticity_link.bevelBorders             a live Edge Bevel on the CAD borders (Mesh Stack)
plasticity_link.autoUV                   an Unwrap with the sharp CAD borders as seams, packed
plasticity_link.mirror axis:x            a live Mesh Instance of each selected mesh, mirrored across X (y, z)
plasticity_link.mergeCoplanar            a live Merge Polygons on each selected mesh (Mesh Stack)
plasticity_link.bakePair                 <name>_high frozen in Bake, <name>_low live, low-poly, unwrapped
plasticity_link.tagParts                 a Part tag per CAD face (Face 0, Face 1 ...)
plasticity_link.selectionSets            a polygon selection set per CAD face
plasticity_link.option key:import_mode value:fast
plasticity_link.options                  every setting
plasticity_link.status
plasticity_link.disconnect
```

Each refresh, live update, refacet and push is one undo step, and the
whole file is written in one go (Operandi welds the meshes, so a large
assembly comes in in about a second). The scene looks like this:

```
Plasticity
└── <file>
    ├── Inbox      everything from Plasticity: its groups, a mesh per solid
    ├── Outbox     drop meshes here; Refresh and Push Outbox send them
    └── Bake       bake pairs' frozen <name>_high copies
```

Solids keep Plasticity's exact normals (a vertex normal map, in Full
mode) and their CAD creases as hard edges (the `HardEdges` edge set, which
Harden, Soften and Recalculate Normals use): an edge is hard where the
CAD normals disagree, or where two CAD faces meet at more than
`hard_edge_angle`. CAD faces stay ngons (Plasticity facets them again
right after a refresh unless `facets` is `tri`), materials come in as
`Plasticity_Mat_<id>` tags, and objects hidden in Plasticity arrive
hidden. Items carry tags (`PLKD`, `PLID`, `PLFN`), so a refresh, a live
update or a saved and reopened scene updates the same items; items
without a `PLID` are never touched. A pushed mesh keeps its Plasticity id
in `PLOUT`, so pushing again updates the same object. `PLFG` says which
CAD face each polygon is, for the CAD utilities (`operandi.groups.*`); it
holds until the mesh's polygons change, and a refresh writes it again.

**Import modes:** `full` (normals and materials), `fast` (neither; hard
edges still shade), `preview` (the whole file as one mesh, live edits
paused until the next Refresh).

**Menu and panel:** Kits > Plasticity has every command, and
Kits > Plasticity > Plasticity Panel opens the panel: every setting below
(except `tolerance` and `angle`, which `preset` sets) and a button per
command, in the Modo kit's sections (Connection, Import, Live Link,
Refacet, Refacet Advanced, Import Options, Utilities, Game Assets); fold
the ones you don't use. A button runs with what the panel shows, and the kit keeps it
(the `option` command and the panel always show the same settings).

## The scripts

Copy this folder into Operandi's `Scripts` folder and run
`plasticity_refresh.py` or `plasticity_push.py` with System > Run Script….
They do what `refresh` and `push` do, in one go.

## Settings

`plasticity_link.option key:<key> value:<value>` changes one and keeps it
in `plasticity_settings.json` in this folder (`python/plink/config.py`):

| Key | Default | |
|---|---|---|
| `server` | `localhost:8980` | Plasticity's connection server |
| `only_visible` | `false` | Bring only what is visible in Plasticity |
| `auto_refresh` | `false` | Refresh when Plasticity saves or opens a file (never pushes) |
| `import_mode` | `full` | `full`, `fast` or `preview` |
| `unit_scale` | `1.0` | Scale on the way in (and back out on push) |
| `z_up_to_y_up` | `true` | Turn Plasticity's Z-up into Y-up |
| `hard_edges` | `true` | Mark CAD creases as hard edges |
| `hard_edge_angle` | `25` | Degrees between CAD faces for a hard edge |
| `materials` | `true` | Material tags per Plasticity material |
| `center_pivots` | `false` | Each item's centre at its geometry's centre |
| `instances` | `false` | Copies of a part (turned, moved, scaled, mirrored) come in as Mesh Instances of the first |
| `facets` | `ngon` | `ngon`, `quad` or `tri` (`tri` skips the refacet after a refresh) |
| `preset` | `standard` | `draft`, `standard`, `fine`, `ultra`: sets `tolerance` and `angle` |
| `tolerance`, `angle` | `0.005`, `0.35` | Facet chord tolerance (m) and angle (radians) |
| `facet_shape` | `cut` | `cut`, `convex` (cleanest to model on) or `any` |
| `advanced` | `false` | Use the next six instead of `tolerance` and `angle` |
| `edge_tolerance`, `edge_angle` | `0.005`, `0.35` | Edge chord |
| `surface_tolerance`, `surface_angle` | `0.005`, `0.35` | Surface plane |
| `min_width`, `max_width` | `0`, `0` | Facet width limits (0: none) |
| `lp_tolerance`, `lp_angle` | `0.02`, `0.6` | Bake pairs: the low-poly's facet tolerance and angle |
| `uv_seam_angle` | `45` | Auto UV: only CAD borders sharper than this (degrees) are seams, so a tangent fillet unwraps with its face; 0 cuts at every border |

## Not ported yet

- Replicators for copies; QR guides, Deep Cleanup, Select Hidden,
  Defeature and Quad Layout Diagnose; Auto UV's curvature limit, sliver
  merge and pack gap; a Face ID to select with nothing selected.
- Mirror only mirrors a mesh that isn't turned or scaled (as in the Modo
  kit, where such sources aren't compensated either).
- A push sends the item's position, not its rotation or scale.

## Test without Plasticity

`python3 -I tests/test_panel.py` checks that the panel and the settings
stay one. `tests/fake_plasticity.py [port]` plays Plasticity's server with a group
and two cubes, and one live edit after the live link turns on. Point
`server` at it (`127.0.0.1:<port>`). Operandi's test
`the_plasticity_kit_refreshes_lives_and_pushes_with_a_fake_server`
(`cargo test -p operandi-python --features python -- plasticity --ignored`)
drives the whole kit against it.

## Licence

MIT, (c) 2026 Leonard Billeke (`LICENSE`); third-party notices in
`THIRD_PARTY_NOTICES.md`.
