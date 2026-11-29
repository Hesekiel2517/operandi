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
| [`kits/hydra`](../kits/hydra) | The bundled Hydra renderer (Storm): a C++ helper on OpenUSD, Apache-2.0, built by `scripts/build-hydra-helper.sh` (API 3). |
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
