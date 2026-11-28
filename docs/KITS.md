# Making a kit

A kit is an optional add-on for Operandi: a folder with a `kit.toml`
manifest and the files it needs. People install it from an `.opkit`
package (double-click, drop on the window or System > Install Kit…) and
turn it on themselves. This page is the contract a kit is written against. It's
for kit authors, including contributors working from a fork with their own
AI assistant: everything you need is here and in `examples/kits/off_import`.

**What a kit can do (kit API 1):** add file types to File > Import.
The kit ships a *helper program* that converts the file into a format
Operandi already reads. That's enough for importers such as STEP (with
OpenCascade in the helper). More kinds of parts come in later API
versions (see "What's next"); kits written for API 1 keep working.

The user guide's page for people installing kits is
[guide/src/scripting/kits.md](guide/src/scripting/kits.md). The longer
design notes behind this are in the kits plan (K1..K12) and the approved
rules KIT-1..KIT-4, summarised at the end.

**Kit API 2** adds a Python part that keeps running while the kit is
on: commands, mesh operations in the Mesh Stack, a lasting connection to
another program, timers, and UI described as data: entries in a Kits
menu and panels (see "Kit API 2" and "Kit UI" below and
`examples/kits/plasticity_link`). Kits for API 1 keep working.

## Start from the example

```bash
cp -R examples/kits/off_import ~/my_kit      # then rename it to your kit's id
scripts/package-kit.sh examples/kits/off_import
```

The example imports OFF files (a simple text mesh format). Its helper is
about 150 lines of Rust with no dependencies. `package-kit.sh` builds it
(through the kit's `build-kit.sh`) and writes
`development/kits/off_import-1.0.0-<os>-<arch>.opkit`. Double-click it
(or drop it on Operandi's window), choose Install and Turn On, and import
`cube.off`. From a script: `operandi.kit.install path:{<package>}` then
`operandi.kit.enable id:off_import`.

## The kit folder

```
step_import/                 the folder is named after the kit's id
  kit.toml                   the manifest (required)
  bin/macos-aarch64/step-helper
  bin/windows-x86_64/step-helper.exe
  ...                        anything else the helper needs (libraries, data)
```

Installed kits live in the **Kits** folder inside Operandi's data folder
(`operandi.kit.openFolder` shows it; QA builds use `OPERANDI_DEV_DATA`).
Which kits are on is kept in `kits.toml` next to it, with the kits
Operandi has seen (`known`: installed through it, or turned on or off
once). A kit folder in neither list was copied in by hand: the Kit
Manager shows it as New and the status line says so at start-up; it is
never turned on by itself. Nothing in a kit runs until the user turns it
on; kits that are on load at start-up.

## kit.toml

```toml
[kit]
id = "step_import"            # required
name = "STEP Import"          # required
version = "1.0.0"             # required, your own version
api_version = 1               # required, the kit API you wrote for
licence = "GPL-3.0-or-later"  # required, SPDX expression
authors = ["Your Name"]
description = "Reads STEP and STP files with OpenCascade."
homepage = "https://example.org/step-kit"

[[importer]]                  # one per group of file types
label = "STEP files"          # shown in the Import dialog
extensions = ["step", "stp"]  # lower case, no dot
output = "glb"                # what the helper writes (see below)
timeout_seconds = 600         # default 600, at most a day

[importer.helper]             # the helper per platform, inside the kit
macos-aarch64 = "bin/macos-aarch64/step-helper"
macos-x86_64 = "bin/macos-x86_64/step-helper"
windows-x86_64 = "bin/windows-x86_64/step-helper.exe"
linux-x86_64 = "bin/linux-x86_64/step-helper"
```

Rules Operandi checks when it reads the manifest (each failure names the
field):

- **id**: 1 to 32 lower-case letters, digits or `_`, starting with a
  letter. It is also the kit's command namespace for later API versions
  (`step_import.remesh`), so it can't be one of Operandi's own namespaces
  (`poly`, `operandi`, `scene` ...). The kit's folder must have this name.
- **api_version**: a kit for a newer API than the running Operandi is
  refused with "This kit needs kit API N", never half-loaded.
- **Unknown fields are errors.** A typo shows up straight away instead of
  a part that silently does nothing.
- **extensions**: not one Operandi reads itself (obj, fbx, usd ... and
  lxo, opscene); a kit adds file types, it can't take one over. If two
  kits that are on claim the same extension, the first by folder name
  keeps it and the other is reported.
- **output**: one of `glb`, `gltf`, `ply`, `fbx`, `usd`, `usda`, `usdc`,
  `usdz`. These carry their own units and axes. OBJ and STL aren't
  allowed, because Operandi would rescale them by the user's File I/O
  preferences. glTF/GLB is the best choice for most importers: metres,
  Y up, materials, hierarchy.
- **helper**: platform keys are `<os>-<arch>` as Rust names them
  (`macos-aarch64`, `macos-x86_64`, `linux-x86_64`, `linux-aarch64`,
  `windows-x86_64`, `windows-aarch64`), or `any` for a helper that runs
  everywhere (a script with a `#!` line). Paths are relative, use `/`, and
  stay inside the kit folder. A zip needs only the helper for its own
  platform; a platform with no helper reports "has no helper for ...".

## Helper protocol 1

For each import Operandi runs the helper as a separate program:

```
<helper> import <input file> <output file>
```

- The working folder is the kit's folder. `OPERANDI_KIT_PROTOCOL=1` and
  `OPERANDI_KIT_DIR=<kit folder>` are set. Check the protocol and exit
  with an error if it isn't one you know.
- `<input file>` is an absolute path. `<output file>` is in a new, empty
  scratch folder, ends in the manifest's `output` extension, and is named
  after the input (Operandi names the imported items from it). You may
  write other files next to it (a glTF's `.bin` and textures); the
  folder is deleted afterwards.
- Write the scene to `<output file>` and exit 0. Operandi reads it with
  its own reader, so what comes in is exactly what that reader takes from
  the format (for glTF: meshes, hierarchy, UVs, basic materials).
- **Notes for the user**: print lines starting `note:` on stdout
  ("note: 3 faces could not be meshed"). They're shown with the import's
  other notes. Other stdout lines are ignored.
- **Errors**: print a plain message on stderr and exit non-zero. The user
  sees the last few stderr lines, so make the last one say what went
  wrong.
- A helper that crashes, exits non-zero, writes no file, or runs past
  `timeout_seconds` fails the import; Operandi and the open scene are
  untouched. Stdin is closed: never wait for input.
- Don't touch any file except the output folder, and don't reach the
  network.

Today the import runs while the user waits, with no progress bar or Cancel
(coming in a later slice). Keep the timeout realistic and print progress
notes only as `note:` lines at the end.

## Packaging

```bash
scripts/package-kit.sh <kit folder> [output folder]
```

It runs the kit's `build-kit.sh` if there is one, checks `kit.toml`, and
zips the folder (leaving out dot files and `target/` folders) as
`<id>-<version>-<os>-<arch>.opkit`, one per platform. An `.opkit` is a
plain zip; the kit can sit at its top or inside one folder, and `.zip`
files and kit folders install the same way. On macOS the app owns the
`.opkit` type (`assets/macos/opkit-document-type.plist`,
`org.operandi3d.opkit`), so a double-click opens it in Operandi.

However a package arrives (Finder, a drop on the window, System >
Install Kit…), Operandi reads it first and shows one install dialog: name,
version, authors, licence, description, what it adds (file types,
commands, mesh operations, menu entries, panels, a Python part), what it
reaches (`[permissions]`) and whether it replaces an installed version.
**Install and Turn On** is the trust step (it is written to `kits.toml`
as on); **Install Only** leaves it off; Cancel changes nothing. A bad
manifest or a newer `api_version` is reported there and nothing is
written. The kit's parts take effect at once, no restart. Scripts install
with `operandi.kit.install path:{<package>}` (`replace:true` installs
over an older version), which never turns a kit on. Operandi marks the
declared helpers runnable when it installs. `kit_folder::write_package`
writes a package from Rust (tests use it).

Shipping kits:

- **macOS** blocks programs from the internet that aren't signed and
  notarized. Sign and notarize your helper (and any libraries next to it)
  before zipping, or users get a "can't be opened" message the first time
  they import. Signing is the kit author's job.
- **Windows**: an unsigned helper may get a SmartScreen warning.
- **Where to publish**: for now, a release on your own GitHub repository
  or website (attach the `.opkit` files). There is no in-app kit list yet.

## Licences

Operandi is GPL-3.0-or-later. A helper program is a separate program that
Operandi only runs and exchanges files with, so it may use any licence
(decision D2 in the extensibility plan). Say which in `licence`, and ship
the licence texts of what's inside (OpenCascade is LGPL-2.1 with an
exception; check the exact text of the version you use). Later kit parts
that run *inside* Operandi (Python, WebAssembly) must be GPL-compatible.

Clean room: kits for Operandi follow the same Modo rule as the rest of the
project ([CLEAN_ROOM.md](CLEAN_ROOM.md)): nothing from reverse engineering
Modo, nothing copied from it.

## Testing your kit

- Unit-test your helper on its own (the example has `cargo test` tests in
  `helper/`).
- In a QA build, install the zip, turn it on, import a few real files,
  including a broken one and a big one.
- In Operandi's own tests, `crates/operandi-core/tests/kits.rs` shows how
  to drive a kit without the app (`kit_folder::install`,
  `kit_import::load`, `kit_import::run`). Its ignored test
  `the_example_kit_imports_its_cube` packs and installs the example kit
  end to end:
  `cargo test --locked --workspace -- kits::the_example_kit --ignored`.

## Commands

| Command | Does |
|---|---|
| `operandi.kit.list` | Each kit: id, version, on or off, file types, or why it can't load |
| `operandi.kit.install path:<package or folder> [replace:true]` | Installs, left off; with no path, Install Kit… (choose a package, then the install dialog) |
| `operandi.kit.enable id:<id>` | Turns a kit on (the user's "I trust this kit" step) |
| `operandi.kit.disable id:<id>` | Turns it off |
| `operandi.kit.remove id:<id>` | Turns it off, deletes its folder, forgets it in `kits.toml` |
| `operandi.kit.reload` | Reads the Kits folder again |
| `operandi.kit.openFolder` | Shows the Kits folder |
| `operandi.kit.manager` | Shows or hides the Kit Manager (System > Kits…) |
| `operandi.kit.resetImportOptions id:<id>` | Forgets the import options remembered for the kit's importers (dialog memory keys `kit:<id>:`) |
| `operandi.kit.panelSet panel:<kit>.<panel> key: value:` | Sets a kit panel's value; `key:status` its status line |
| `operandi.kit.panelGet panel:<kit>.<panel> [key:]` | Reads them, as JSON (a query) |

## The Kit Manager

System > Kits… (`operandi.kit.manager`, also Layout > Windows/Palettes)
is a palette drawn with the shared form panel. Its top row has Install
Kit…, Reload and Show Kits Folder. Each kit has a section: an **On**
switch (turning it on shows the same summary as the install dialog and
asks), version and licence, what it adds and reaches, problems (a manifest
that can't load, "needs Python scripting"), its folder, **Show Folder**,
**Remove…** (asks, then runs `operandi.kit.remove`) and, for kits with
importers, **Reset Import Options**. A New kit (copied in by hand) has
**Turn On…** instead of the switch. Every button runs one of the commands
above, so the Command History shows it.

## Where it lives in the code

| File | What |
|---|---|
| `crates/operandi-core/src/kits/kit_manifest.rs` | `kit.toml`, `KIT_API_VERSION`, the checks |
| `crates/operandi-core/src/kits/kit_folder.rs` | Finding kits, `kits.toml`, packages (`.opkit`), installing, removing |
| `crates/operandi-core/src/kits/kit_panel.rs` | Kit panels' values (`operandi.kit.panelGet`) |
| `crates/operandi-core/src/kits/kit_import.rs` | The importer table, helper protocol 1 |
| `crates/operandi-core/src/interchange/mod.rs` | `import` hands kit file types to the table |
| `crates/operandi-app/src/kits/kit_commands.rs` | `operandi.kit.*`, loading kits at start-up |
| `crates/operandi-app/src/kits/kit_manager.rs` | The install dialog, the Kit Manager |
| `crates/operandi-app/src/kits/kit_ui.rs` | The Kits menu, kit panels as palettes |
| `examples/kits/off_import/` | The example kit |
| `scripts/package-kit.sh` | Packaging |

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

[[command]]                # plasticity_link.liveLink on:true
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

**Commands.** Each `[[command]]` is the line `<id>.<name> arg:value...`
(typed, or `operandi.run` from a script, where it runs once the script ends). It calls
the module's function of that name with the arguments as text, on
Operandi's turn, as one undo step named "<kit name> <label>". Unknown
arguments are refused before anything runs.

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

**Scene snapshot for bridges.** A kit that hands the scene to an
outside renderer (KIT-2, KIT-3) reads it with the query
`operandi.scene.snapshot [geometry:<ids>|all]`, in Python
`operandi.scene_snapshot(geometry=None)`: render size, the render camera
(world rows, horizontal field of view, lens shift, depth of field),
materials by tag (main values and image files), the first environment
image and every mesh with id, visible, world matrix and `revision`.
Geometry (points, polygons, tag per polygon, UVs and normals per polygon
corner, subdivision at its render level) comes only for the meshes named,
so a bridge polling with `operandi.every` asks again only when a
`revision` changed. `examples/kits/octane_bridge` uses it. Code:
`operandi-core/src/kits/scene_snapshot.rs`.

## Kit UI: `[[menu]]` and `[[panel]]` (API 2)

Kits describe their UI as data and Operandi draws it (KIT-4); both parts
are optional and checked as strictly as the rest.

```toml
[[menu]]                          # an entry in the Kits menu
path = "Kits/Plasticity/Live Link"  # submenus, then the label; "Kits/" may be left out
command = "plasticity_link.liveLink on:true"
separator_before = true           # a separator above it
key = "Ctrl+Shift+L"              # optional, not used yet (see below)

[[panel]]                         # a panel, palette hash kit.<kit>.<id>
id = "link"                       # lowerCamelCase; full id plasticity_link.link
label = "Plasticity Link"         # the window's title
status = "Not connected"          # optional status line, set by the kit

[[panel.field]]                   # the kinds of [[meshop.field]] but item/items
key = "server"
label = "Server"
kind = "text"
default = "localhost:8980"

[[panel.button]]
label = "Connect"
command = "plasticity_link.connect"
```

- **Menus.** Entries of every kit that is on make one **Kits** menu,
  before Help; it is there only while some kit adds entries, and entries
  come and go as kits turn on and off. Kit API 2 adds nothing to
  Operandi's own menus: a path starting `File/`, `Render/` ... is refused
  (a kit's importers already join File > Import). At most three submenus
  deep; the same path twice is refused. An entry for one of the kit's own
  commands is greyed, saying why, while the kit's Python isn't running.
  `key` is checked and kept but not used yet (shortcuts come from the
  Input Map, and kits can't bind keys there yet).
- **Panels.** Each panel is a palette listed under Layout >
  Windows/Palettes while its kit is on (it opens as its own window; it
  can't be docked into a layout yet). It shows the status line, the fields
  and the buttons, drawn by the shared form panel. A button runs its line,
  adding `key:value` for each panel value whose key is an argument of that
  command (the kit's `[[command]] args`, or an Operandi command's own
  arguments) and isn't on the line already. Angles are in degrees,
  percentages as shown, choices by index. A panel needs a field, a button
  or a status; `status` can't be a field's key.
- **Commands they run** must be the kit's own `[[command]]`s or Operandi
  commands; another kit's commands are refused.
- **Python.** `operandi.panel_set(panel, key, value)` and
  `operandi.panel_get(panel, key=None)` read and set the values
  (`"status"` is the status line); inside the kit's own code `panel` may
  be just the panel's id. They run `operandi.kit.panelSet` and the query
  `operandi.kit.panelGet`. Values start at the defaults when the kit is
  turned on, survive a reload, and aren't saved. Call them on Operandi's
  turn (in a command, a `post` or `every` function), never from your own
  thread.

Not in API 2 yet: docked kit panels, lights and instances in the
snapshot, change events, `mesh_set` with normals and hard edges.

## What's next

Later slices, each a small merge; API 1 kits keep working through all of
them:

- a progress bar and **Cancel** for imports, and the import off the main
  thread;
- exporters through the same helper route;
- kit panels docked into layouts, kit entries in Operandi's own menus
  where the UI bible allows them, keys kits bind themselves, kit item
  kinds;
- an in-app list of kits to download.

If your kit needs one of these sooner, say so in an issue: the order
follows what kit authors need.
