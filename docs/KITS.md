# Operandi kit developer guide

A kit is an optional add-on for Operandi: a folder with a `kit.toml`
manifest and the files it needs. People install it from an `.opkit`
package (double-click, a drop on the window, or System > Install Kit…,
which shows what it adds first) and turn it on themselves; the Kit
Manager (System > Kits…) lists, turns on and off and removes kits. This guide is for kit authors, including contributors
working from a fork with their own AI assistant: everything you need is
here and in `examples/kits/`.

The user guide's page for people installing kits is
[guide/src/scripting/kits.md](guide/src/scripting/kits.md).

## What a kit can do

| Kit API | A kit can | Page |
|---|---|---|
| 1 | add file types to **File > Import**, read by a helper program the kit ships | [Importers](guide/src/kits/importers.md) |
| 2 | add commands made of command lines Operandi already runs | [Kit commands](guide/src/kits/commands.md) |
| 2 | run a Python part with its own commands, timers, mesh operations and declared permissions | "Kit API 2: a Python part" below |
| 2 | add entries to a Kits menu and panels with values and buttons (`[[menu]]`, `[[panel]]`) | [Kit menus and panels](guide/src/kits/ui.md) |
| 3 | add an outside renderer to the Render item's **Renderer** choice, run by a helper program that reads a render snapshot | [Renderers](guide/src/kits/renderers.md), [The render snapshot](guide/src/kits/ors.md) |

Kits written for an older API keep working unchanged: an
`api_version = 1` or `2` kit loads and behaves exactly as it always did.

## The guide

The pages live in the User Guide, so they are published with it at
operandi3d.org/guide/ under **Scripting and the test bridge > Making
kits** ([guide/src/kits/](guide/src/kits/README.md)). The web pages call
Modo "the reference app", as the whole User Guide does.

1. **[Getting started](guide/src/kits/getting-started.md)**: build a kit end to
   end, an importer and a command, in about half an hour.
2. **[kit.toml reference](guide/src/kits/manifest.md)**: every table and field,
   which API brought it, and the checks.
3. **[Importers and helper protocol 1](guide/src/kits/importers.md)**: how
   Operandi runs a helper, output formats, writing and testing helpers.
4. **[Kit commands](guide/src/kits/commands.md)**: arguments, undo, queries, names,
   and the `operandi.kit.*` commands that manage kits.
5. **[Kit menus and panels](guide/src/kits/ui.md)**: `[[menu]]`, `[[panel]]`,
   and reading and setting panel values.
6. **[Packaging, licences and shipping](guide/src/kits/packaging.md)**: the `.opkit` package and the install dialog,
   signing, licences, a checklist before you publish.
7. **[Troubleshooting](guide/src/kits/troubleshooting.md)**: every error message,
   what causes it, how to fix it.
8. **[Porting a Modo kit](guide/src/kits/porting.md)**: `operandi.kit.check` and
   its port report, what works today, porting by hand.
8. **[Renderers and helper protocol 2](guide/src/kits/renderers.md)**: the
   `[[renderer]]` table, protocol 2, cancel, outputs and cheap textures.
9. **[The render snapshot (ORS)](guide/src/kits/ors.md)**: the published
   scene format a renderer reads.

## Examples

| Folder | Shows |
|---|---|
| [`examples/kits/tri_import`](../examples/kits/tri_import) | The tutorial's kit: a Python helper importer plus a command (API 2). |
| [`examples/kits/off_import`](../examples/kits/off_import) | An importer with a compiled Rust helper and a `build-kit.sh` (API 1). |
| [`examples/kits/command_macro`](../examples/kits/command_macro) | Commands only, no helper (API 2). |
| [`examples/kits/snapshot_preview`](../examples/kits/snapshot_preview) | A renderer: a Rust helper that reads the render snapshot and writes EXR (API 3). |
| [`fixtures/kits/reference_demo`](../fixtures/kits/reference_demo) | A hand-written Modo-style kit for `operandi.kit.check`. |

## Where the old sections went

Code comments and older notes point at sections of this file by name.
They now live here:

| Old section | Now |
|---|---|
| Start from the example | [Getting started](guide/src/kits/getting-started.md) |
| The kit folder, Packaging, Licences | [Packaging](guide/src/kits/packaging.md) |
| kit.toml | [kit.toml reference](guide/src/kits/manifest.md) |
| Helper protocol 1, Testing your kit | [Importers](guide/src/kits/importers.md) |
| Kit commands, Names, Commands | [Kit commands](guide/src/kits/commands.md) |
| Reference-style kits | [Porting](guide/src/kits/porting.md) |

## Where it lives in the code

| File | What |
|---|---|
| `crates/operandi-core/src/kits/kit_manifest.rs` | `kit.toml`, `KIT_API_VERSION`, the checks |
| `crates/operandi-core/src/kits/kit_folder.rs` | Finding kits, `kits.toml` (on, and seen), packages (`.opkit`), installing, removing |
| `crates/operandi-core/src/kits/kit_panel.rs` | Kit panels' values (`operandi.kit.panelGet`) |
| `crates/operandi-core/src/kits/kit_import.rs` | The importer table, helper protocol 1 |
| `crates/operandi-core/src/kits/kit_reference.rs` | Modo-style kits: index.cfg, imports, conditions, `PART_RULES`, the port report |
| `crates/operandi-core/src/kits/kit_commands.rs` | `[[command]]` tables, their checks, the kit command table (one per editor, `Editor::added_commands`), running them headless |
| `crates/operandi-core/src/commands/command_runtime.rs` | `Registry::register_kit` / `unregister_kit`, the API 2 name rule |
| `crates/operandi-core/src/interchange/mod.rs` | `import` hands kit file types to the table |
| `crates/operandi-core/src/kits/kit_render.rs` | The renderer table (built-ins and kits), helper protocol 2 |
| `crates/operandi-core/src/kits/render_snapshot.rs` | The ORS snapshot format: writer, reader, output names |
| `crates/operandi-core/src/kits/render_renderer.rs` | `operandi.render.renderer`, `renderers`, `snapshot` |
| `crates/operandi-cycles/src/snapshot.rs` | Building a snapshot from the Cycles hand-off's own data (KIT-2) |
| `crates/operandi-cycles/src/kit_renderer.rs`, `kit_outputs.rs` | Running a kit renderer, its pictures back into Render Outputs |
| `crates/operandi-app/src/kits/kit_commands.rs` | `operandi.kit.*`, loading kits at start-up |
| `crates/operandi-app/src/kits/kit_command_run.rs` | Kit commands in the app's registry, running their lines |
| `crates/operandi-app/src/kits/kit_manager.rs` | The install dialog, the Kit Manager, new kits |
| `crates/operandi-app/src/kits/kit_ui.rs` | The Kits menu, kit panels as palettes |
| `assets/macos/opkit-document-type.plist` | The `.opkit` file type on macOS |
| `scripts/package-kit.sh` | Packaging |

Tests: `crates/operandi-core/tests/kits.rs` (manifest, folder, importers),
`kit_commands.rs` (commands, and the tutorial kit end to end),
`kit_reference.rs` (Modo-style kits); in the app,
`kit_command_run_tests.rs` runs `command_macro` typed, from a script and
over the MCP bridge; `kit_packages.rs` (core) and `kit_manager_tests.rs`
(app) cover packages, the install dialog, the Kit Manager, menus and
panels.
over the MCP bridge. Renderer kits: `kit_renderers.rs` in core (manifest,
table, protocol 2 with stand-in helpers), `snapshot_tests.rs` and the
opt-in `kit_renderer_tests.rs` (the example kit end to end) in
operandi-cycles, `render_kit_tests.rs` in the app.

## Rules that don't change (KIT-1..KIT-4, approved 2026-11-17)

- **KIT-1**: each new kind of thing (file formats, items, MeshOps, panels,
  render outputs) comes from one table that built-ins and kits share, and
  an unknown kind loads, shows as missing and saves back unchanged.
- **KIT-2**: renderers, the viewport and bridges read one evaluated scene.
- **KIT-3**: outside renderers connect only through a published protocol,
  in their own process.
- **KIT-4**: kits don't draw their own UI pixels; they describe forms.

Scene files never carry runnable code (D5).

## Kit API 2: a Python part

`api_version = 2` lets a kit carry Python that Operandi runs while the
kit is on. It needs Python scripting (Preferences > Defaults >
Application > Experimental); without it the kit reports that.

```toml
[kit]
id = "plasticity_link"
api_version = 2
...

[python]
path = "python"            # default; holds the module named like the id

[permissions]              # shown when the kit is turned on
network = ["localhost:8980"]
folders = ["{cache}/OctaneRender/bridge"]

[[python.command]]         # plasticity_link.liveLink on:true
name = "liveLink"
label = "Live Link"
description = "Streams every change made in Plasticity."
args = ["on"]

[[meshop]]                 # type id plasticity_link.cable.item
name = "cable"
label = "Cable"
folder = "Create"          # Add Operator folder (default Kits)
function = "cable"         # default: the name
selection = false          # a Selection input (polygons)
time = false               # the result depends on the scene time

[[meshop.field]]
key = "radius"
label = "Radius"
kind = "distance"          # distance angle percent number count choice
default = 0.01             #   check text item items
```

**Starting.** When the kit is turned on (or Operandi starts with it on),
Operandi puts `<kit>/<path>` on `sys.path`, imports the module named like
the kit's id and calls its `start(kit)` (`kit.id`, `kit.name`,
`kit.folder`). Turning it off calls `stop()` and ends its timers.
`operandi.kit.reload` and `operandi.kit.install replace:true` start it
again.

**Commands.** Each `[[python.command]]` is the line `<id>.<name> arg:value...`
(typed, or `operandi.run` from a script, where it runs once the script ends). It calls
the module's function of that name with the arguments as text, on
Operandi's turn, as one undo step named "<kit name> <label>". Unknown
arguments are refused before anything runs. (`[[command]]` tables are the
command-line commands above; a kit may have both, as long as the names
differ.)

**Jobs: the kit's own threads.** A kit may run threads (a socket, a
watcher). Only Operandi's turn may call Operandi, so a thread hands work
over:

```python
operandi.post(fn, "Plasticity Live Link", kit="plasticity_link")
t = operandi.every(0.1, tick, "Octane Sync", kit="octane_bridge")
t.stop()
```

`post` runs `fn()` when no script runs, as its own undo step with that
label, so the person's own steps in between stay theirs. `every` posts
`fn` every so many seconds (at least 0.05), skipping a tick while the last
one still waits. Inside the kit's own functions `kit=` can be left out.
What its threads print goes to the Script Console.

**Item tags.** Kits find their items by tags, which save with the scene
and follow undo: `item.channel item:<id> name:tag:PLID value:11` (an empty
value removes it; `value:?` reads it) and the query
`operandi.item.list [tag:<type>] [value:<v>]` (id, name, kind, parent,
visible, tags). In Python: `operandi.items(tag=, value=)`,
`operandi.tag(item, kind)`, `operandi.set_tag(item, kind, value)`.

**Polygon groups.** A bridge can keep which source face each polygon is
in an item tag (`put_items` weld `groups_tag`, runs `group:count`), and
`operandi.groups.select`, `.borders`, `.parts` and `.sets tag:<type>`
work with whole faces: grow the polygon selection to them, select the
edges between them, a Part tag or a selection set per face
(`polygon_groups.rs`). A mesh whose polygon count changed since is
refused.

**Mesh operations.** Each `[[meshop]]` is an op type in the same table as
the built-ins (KIT-1): Add Operator lists it, Properties shows its fields,
it saves its values, links items through `item`/`items` fields and runs
again when its input, values, links or (with `time`) the scene time
change. It is computed by the module's function:

```python
def cable(mesh, values, time):
    # mesh: {"points": [(x, y, z)], "polygons": [[i, ...]],
    #        "selection": [polygon, ...] or None,
    #        "links": [{"item", "name", "points", "polygons"}]}  (item space)
    # values: the fields by key; time: seconds
    return {"points": [...], "polygons": [...]}
```

The function must be pure: it gets data and returns data, and must not
call Operandi (evaluation runs in the background and at any time). A
failure makes the op pass its input through with the message, as any op
does. A scene with the op opens without the kit: the op loads as a
placeholder that keeps its values and runs once the kit is on.

**Permissions.** `network` names programs on this computer
(`localhost`, `127.0.0.1` or `[::1]` with a port); kit API 2 allows no
other host. `folders` start with `{cache}`, `{data}`, `{documents}`,
`{home}` or `{temp}`. Both are shown when the kit is turned on and in
`operandi.kit.list`. Python isn't sandboxed: this is the kit's promise,
which the person weighs when trusting it; a kit that reaches further
breaks the contract.

**Licences.** The Python part runs inside Operandi, so it must be
GPL-compatible (MIT, BSD, Apache-2.0, LGPL, GPL).

Where it lives: `kit_manifest.rs` (the fields), `kit_meshop.rs` (ops),
`item_query.rs` and `channels.rs` (`tag:`), `operandi-python/src/kit_jobs.rs`
and `operandi.py` (jobs, `post`, `every`), `operandi-app/src/kits/kit_commands.rs`
(starting, commands). Tests: `operandi-python/src/tests.rs`
(`a_kit_starts...`, `a_kit_mesh_operation...`, and the ignored
`the_plasticity_kit...` against `tests/fake_plasticity.py`).

Not in API 2 yet: kit panels (forms, KIT-4), a scene snapshot with
evaluated meshes, cameras and materials for bridges, change events,
`mesh_set` with normals and hard edges.

Kit panels' values from Python: `operandi.panel_set(panel, key, value)` and
`operandi.panel_get(panel, key=None)` (`"status"` is the status line;
inside the kit's own code `panel` may be just the panel's id). Menu entries
and panel buttons may run the kit's `[[python.command]]`s, passing the
panel's values for the command's `args`; an entry for one is greyed,
saying why, while the kit's Python isn't running.

## What's next

Later steps, each a small merge; API 1, 2 and 3 kits keep working
through all of them:

- a progress bar and **Cancel** for imports, and the import off the main
  thread;
- a Kits window (list, turn on with a trust prompt, install, remove)
  following the UI bible;
- exporters through the same helper route;
- Modo-style kits, step by step, each step flipping rows of `PART_RULES`
  (and the port report) to works: help, script aliases, key mappings and
  icons (step 3), forms such as menus, toolbars and pies (step 4), Python
  scripts (step 5), Python commands and user values (step 6), then scene
  access;
- renderer kits slice B (live, progressive frames in the Preview, a
  change feed, renderer settings declared as data) and slice C
  (renderer-owned materials, items, nodes and outputs), then USD
  snapshots;
- Python kit parts, then kit forms and panels, kit MeshOps and item kinds.

If your kit needs one of these sooner, say so in an issue: the order
follows what kit authors need.
