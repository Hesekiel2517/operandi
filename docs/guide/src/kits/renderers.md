<!-- help-ids: ; template: concept ; since: 0.1.0 -->
# Renderers and helper protocol 2

A renderer kit (API 3) adds an outside renderer. Once the kit is on, the
renderer appears in the Render item's **Renderer** choice beside Cycles,
and **Render** (F9), **Render Range**, `operandi.render.*` and the MCP
bridge render through it. The pictures come back into the Render window
and are saved exactly as a Cycles render's are.

As with importers, Operandi never loads the kit's code. The kit ships a
**helper program**; for each frame Operandi writes a **render snapshot**
of the evaluated scene, runs the helper on it, and reads the pictures it
writes. The helper may use any language and any licence, and a crash in
it never takes Operandi down.

The snapshot format is on its own page: [The render snapshot
(ORS)](ors.md). The example is
[`examples/kits/snapshot_preview`](https://github.com/operandi3d/operandi/tree/main/examples/kits/snapshot_preview),
a small Rust ray caster that reads ORS and writes EXR with no
dependencies but `serde_json`. Copy it to start a renderer of your own.
The code is `crates/operandi-core/src/kits/kit_render.rs` (the table and
the protocol), `crates/operandi-core/src/kits/render_snapshot.rs` (the
format) and `crates/operandi-cycles/src/snapshot.rs` (building it).

## The `[[renderer]]` table

```toml
[kit]
id = "moonray"
name = "MoonRay for Operandi"
version = "0.1.0"
api_version = 3
licence = "Apache-2.0"

[[renderer]]
name = "moonray"
label = "MoonRay"
outputs = ["depth", "normal", "albedo"]
timeout_seconds = 86400
cancel_grace_seconds = 5

[renderer.helper]
macos-aarch64 = "bin/macos-aarch64/moonray-helper"
linux-x86_64 = "bin/linux-x86_64/moonray-helper"
windows-x86_64 = "bin/windows-x86_64/moonray-helper.exe"
```

A table's plain fields come before its sub-tables (a TOML rule):
`helper` goes last.

| Field | | Meaning |
|---|---|---|
| `name` | required | The renderer's id within the kit: lower-case letters, digits and `_`, starting with a letter. Its full id is `<kit id>.<name>` (`moonray.moonray`); scenes store that. |
| `label` | required | What the Renderer choice shows. |
| `snapshot` | `"ors"` | The scene form the helper reads. Only `ors` exists; `usd` is reserved and refused for now ("snapshot = "usd" isn't available yet; use "ors""). |
| `outputs` | `["combined"]` | The pictures it can make, from the [output names](ors.md#outputs). `combined` is always implied. |
| `timeout_seconds` | 86400 | How long one frame may take before the helper is stopped; at most 7 days. |
| `cancel_grace_seconds` | 5 | How long a cancelled helper gets to write what it has; at most 60. |
| `helper` | required | The helper per platform, with the same keys and path rules as an importer's (`any` for a script with a `#!` line). |

The checks, each naming the field: `[[renderer]]` in an API 1 or 2
manifest is refused ("renderers need kit API 3"); unknown fields are
errors; an output name not in the list is refused; two renderers in one
kit can't share a name. Two kits can't clash, because the full id holds
the kit id. `cycles` is built in and no kit can take it.

**Bundled kits** ship inside the app and are on until the user turns
them off (`operandi.kit.disable id:<id>`); `operandi.kit.list` shows them
as "on, bundled". Operandi bundles one, **hydra**, whose renderer
`hydra.storm` ("Storm (Hydra)") renders with OpenUSD's Storm: see
[Rendering with Storm (Hydra)](../rendering/hydra.md). Installing a kit
with a bundled kit's id replaces the bundled one.

A kit with no helper for this computer still loads. Its renderer shows in
the choice as "MoonRay (not available on this computer)" and Render
refuses with "MoonRay has no helper for macos-aarch64".

## Helper protocol 2

For each frame Operandi runs:

```
<helper> render <snapshot folder> <output folder>
```

- **Environment.** The working folder is the kit's folder. Set:
  `OPERANDI_KIT_PROTOCOL=2`, `OPERANDI_KIT_DIR=<kit folder>`,
  `OPERANDI_RENDER_FRAME=<frame number>` and `OPERANDI_KIT_CACHE=<a
  folder the kit keeps between renders>`. Stdin is closed.
- **Input.** `<snapshot folder>` holds `scene.json`, `scene.bin` and
  `materials/*.mtlx` ([ORS](ors.md)). Image files are named by absolute
  path, not copied: read them where they are.
- **Output.** `<output folder>` is new and empty. Write `combined.exr`
  (required), and `<name>.exr` for each other output in the snapshot's
  `render.outputs`. A first prototype may write `combined.png` (8-bit
  sRGB) instead.
- **EXR rules.** Linear, scene-referred, in the snapshot's
  `render.colour_space`. One layer. Colour outputs RGB or RGBA (`R`, `G`,
  `B`, `A`); scalar outputs (`depth`, `ao`, `incidence`, `sample_count`)
  one channel named `Y` or `R`. Every picture is the full
  `render.width` × `render.height`, top row first. With a
  `render.region`, only the pixels inside it are used.
- **Stdout.** Lines Operandi reads, the rest ignored:
  - `note: <text>`: shown with the render's notes when it ends;
  - `progress: <0..1>`: the Render window's progress bar;
  - `status: <text>`: the Render window's status (`Building BVH`,
    `Pass 12/64`);
  - `picture: <output name>`: that output is written and complete.
- **Stderr.** Free text. When a frame fails the user sees its last five
  non-empty lines, so make the last one say what went wrong.
- **Success.** Exit 0 with `combined.*` written. Anything else (a
  non-zero exit, a crash, no `combined`, the time limit) fails the frame
  with the stderr tail; Operandi and the scene are untouched. An output
  that was asked for and not written is left empty, with a note.
- **Cancel.** When the user cancels (the Render window's Cancel or
  Finish, `operandi.render.cancelRange`), Operandi creates
  `<output folder>/.cancel`, waits `cancel_grace_seconds`, then stops the
  process. Poll for `.cancel` (once a tile or a pass), write what you
  have, and exit 0: whatever is written is kept, marked "(cancelled)".
- **Render Range** runs the helper once per frame, in order, each time
  with a fresh snapshot. A failed frame stops the range and says which
  frame.
- **Stay in your lane.** Don't write outside the output folder (and your
  cache folder). Read only the snapshot and the files it names. Don't
  reach the network unless your kit's description says it does.

The render runs off Operandi's main thread, so the window stays live.
The snapshot and output folders are deleted afterwards; set
`OPERANDI_KEEP_RENDER_SNAPSHOT=1` in Operandi's environment to keep them
while you debug (the render's notes say where they are).

### Textures stay cheap

Textures are where outside renderers lose time, so the hand-off is built
to never copy or re-encode one:

- Materials and the world name each image by **absolute file path**. No
  pixels are in the snapshot.
- `images[]` lists every image the snapshot names, once, with a
  **fingerprint** that changes whenever the file does (its size and
  modification time). Keep what you make of an image (a mip-mapped `.tx`,
  a converted texture, a GPU upload) in `OPERANDI_KIT_CACHE`, keyed by
  path and fingerprint, and skip the work while the fingerprint stays
  the same, across frames, renders and sessions.
- A Render Range sends the same paths and fingerprints every frame for
  images that didn't change.

## What the user sees

The Render item's **Settings** tab starts with the **Renderer** choice.
With a kit's renderer chosen, the rows only Cycles reads (Noise
Threshold, the ray depths, Maximum Radiance, the Global Illumination tab)
stay where they are but grey out, with the tooltip "Used by Cycles".
Frame size, camera, samples, the frame range and the Render Outputs list
stay live: they go into the snapshot.

Render Outputs the renderer doesn't declare are left out with one note:
"MoonRay doesn't make: Cryptomatte, Diffuse Shading (Total)". The
pictures that come back go through the same output processing and saving
as Cycles' (file names, formats, OpenEXR Multilayer).

**The Preview keeps using Cycles** in this version. With a kit's renderer
chosen it says "Preview uses Cycles; MoonRay previews come in a later
update."

A scene whose renderer's kit is missing or off still opens. The choice
shows the stored id in red, it saves back unchanged, and Render says:
"This scene renders with moonray.moonray, from a kit that isn't installed
or is turned off. Turn the kit on, or pick another renderer."

## Commands

| Command | Does |
|---|---|
| `operandi.render.renderer name:<id>` | Sets the renderer (one undo step); `name:?` reads it. Any well-formed id is kept, installed or not. |
| `operandi.render.renderers` | Lists the Renderer choice as JSON: id, label, kit, available, missing, outputs. |
| `operandi.render.snapshot path:<folder> [frame:<n>]` | Writes the snapshot the scene's renderer would read, without rendering. Needs a render camera. Works headless and over the MCP bridge. |

`operandi.render.snapshot` is the kit author's best friend: write
snapshots of real scenes and develop your reader against them without
going through Render each time.

## Writing and testing a helper

1. Start from `examples/kits/snapshot_preview`: its `kit.toml`,
   `build-kit.sh` and `helper/src/main.rs` (the reader, the protocol
   lines, the cancel check and a tiny EXR writer are all there).
2. Write snapshots with `operandi.render.snapshot path:/tmp/snap` and run
   your helper by hand:
   `OPERANDI_KIT_PROTOCOL=2 ./my-helper render /tmp/snap /tmp/out`.
3. Package it (`scripts/package-kit.sh <kit folder>`), install it
   (`operandi.kit.install path:<zip>`), turn it on, pick it in the
   Renderer choice and press F9.

## Coming later

Live, progressive frames into the Preview, a change feed instead of a
whole snapshot per frame, renderer settings declared as data,
renderer-owned materials, items and nodes, and USD snapshots.

## Related

- [Rendering with Storm (Hydra)](../rendering/hydra.md)
- [The render snapshot (ORS)](ors.md)
- [kit.toml reference](manifest.md)
- [Packaging and shipping](packaging.md)
