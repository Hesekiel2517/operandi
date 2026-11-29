# Making a kit

A kit is an optional add-on for Operandi: a folder with a `kit.toml`
manifest and the files it needs. People install it from a zip and turn it
on themselves. This page is the contract a kit is written against. It's
for kit authors, including contributors working from a fork with their own
AI assistant: everything you need is here and in `examples/kits/off_import`
and `examples/kits/command_macro`.

**What a kit can do today (kit API 2):**

- add file types to File > Import (API 1). The kit ships a *helper
  program* that converts the file into a format Operandi already reads.
  That's enough for importers such as STEP (with OpenCascade in the
  helper).
- add commands (API 2), each made of command lines Operandi already runs
  (see "Kit commands" below). No helper program is needed.
- run a Python part (API 2) with its own commands, timers, mesh
  operations in the Mesh Stack and declared permissions (see "Kit API 2:
  Python parts" below; `examples/kits/plasticity_link`).

More kinds of parts come in later API versions (see "What's next"). Kits
written for API 1 keep working unchanged: an `api_version = 1` kit loads
and behaves exactly as before.

The user guide's page for people installing kits is
[guide/src/scripting/kits.md](guide/src/scripting/kits.md). The longer
design notes behind this are in the kits plan (K1..K12) and the approved
rules KIT-1..KIT-4, summarised at the end.

**Kit API 2** adds a Python part that keeps running while the kit is
on: commands, mesh operations in the Mesh Stack, a lasting connection to
another program, timers (see "Kit API 2" below and
`examples/kits/plasticity_link`). Kits for API 1 keep working.

## Start from the example

```bash
cp -R examples/kits/off_import ~/my_kit      # then rename it to your kit's id
scripts/package-kit.sh examples/kits/off_import
```

`examples/kits/command_macro` is a kit with two commands and no helper:
install the folder itself (`operandi.kit.install path:{examples/kits/command_macro}`).

The importer example imports OFF files (a simple text mesh format). Its helper is
about 150 lines of Rust with no dependencies. `package-kit.sh` builds it
(through the kit's `build-kit.sh`) and writes
`development/kits/off_import-1.0.0-<os>-<arch>.zip`. Install that in
Operandi with `operandi.kit.install path:{<zip>}`, turn it on with
`operandi.kit.enable id:off_import`, and import `cube.off`.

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
Which kits are on is kept in `kits.toml` next to it. Nothing in a kit runs
until the user turns it on.

## kit.toml

```toml
[kit]
id = "step_import"            # required
name = "STEP Import"          # required
version = "1.0.0"             # required, your own version
api_version = 1               # required, the kit API you wrote for (2 for [[command]])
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
  letter. It can't be one of Operandi's own command namespaces (`poly`,
  `operandi`, `scene` ...), so it is always free as a namespace for the
  kit's commands (`step_import.remesh`). The kit's folder must have this
  name.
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

- The working folder is the kit's folder. `OPERANDI_KIT_PROTOCOL=1`,
  `OPERANDI_KIT_DIR=<kit folder>` and `OPERANDI_KIT_OPTIONS=<file>` are
  set. The options file is JSON with the import's option values (see
  "Import options"); it is `{}` for an importer without options. Check the protocol and exit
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
- **Progress**: while you work, print `progress: <fraction> <stage>` on
  stdout and flush it ("progress: 0.4 Meshing: 6 of 14 parts"). The
  fraction runs from 0 to 1 (values outside are clamped); the stage is
  shown under the bar. A helper that prints none gets a moving bar with
  no fraction. Older Operandi builds ignore these lines.
- **Errors**: print a plain message on stderr and exit non-zero. The user
  sees the last few stderr lines, so make the last one say what went
  wrong.
- A helper that crashes, exits non-zero, writes no file, or runs past
  `timeout_seconds` fails the import; Operandi and the open scene are
  untouched. Stdin is closed: never wait for input.
- **Cancel**: the helper runs as the leader of its own process group.
  Cancel (and the timeout) send SIGTERM to the whole group, then SIGKILL
  two seconds later, so worker processes you start go too. On Windows
  the helper is killed. Nothing you wrote is read.
- Don't touch any file except the output folder, and don't reach the
  network.

File > Import (the menu, the file panel) runs the helper off the main
thread behind a progress window: bar, stage, seconds and **Cancel** (Esc).
Operandi stays drawn; the scene changes only when the import finishes,
as one undo step. `scene.importReference` from scripts and the MCP bridge
waits for the helper instead, so its items are there when the line
returns.

### Import options

An importer may declare values the Import dialog asks for before the
helper runs. They're written like `[[meshop.field]]` (Kit API 2), with
the kinds `distance`, `angle`, `percent`, `number`, `count`, `choice`,
`check` and `text`:

```toml
[[importer.option]]
key = "subd"                 # letters, digits, _; the JSON key
label = "SubD"               # Title Case, no colon (UIC-86)
kind = "check"
default = false              # the kind's own default when left out
hint = "A Catmull-Clark cage, creased on hard edges."   # the tooltip
# count: min, max (default 0..1000); choice: choices = ["A", "B"]
```

- Values arrive in `OPERANDI_KIT_OPTIONS` in Operandi's units, as for mesh
  operations: distances in metres, angles in radians, percentages as
  fractions (0.5), counts as whole numbers, choices as the index, checks
  as true/false. The dialog shows them in the user's units.
- Operandi keeps each importer's last OK'd values per user, in the dialog
  memory (`dialog-values.json` in Operandi's data folder) under the key
  `kit:<kit id>:<importer label>`, one entry per importer with a value
  per option key. Every key starting `kit:<kit id>:` belongs to that kit,
  and this format stays stable: a Kits window's "Reset Import Options"
  removes them (`forget_kit_import_options` in
  `crates/operandi-app/src/files/kit_import_ui.rs`). Changing the label starts it over; a
  remembered value that no longer fits its option is dropped.
- Scripts give them as JSON: `scene.importReference filename:part.step
  options:{"subd":true}`. Keys left out take their defaults; an unknown key
  or a value that doesn't fit is refused before the helper runs.
- An importer without options imports straight away, as before. Older
  Operandi builds refuse a manifest with `[[importer.option]]` (unknown
  fields are errors), so put `api_version = 2` on a kit that uses them.

### Choosing parts

An importer whose file holds an assembly can let the person pick parts
before anything is imported. The STEP kit
([operandi3d/operandi-kit-step](https://github.com/operandi3d/operandi-kit-step),
its own repository) is a full example: options, progress, `structure`
and `include`. Put `structure = true` on the `[[importer]]`
table; the helper then answers a second verb:

```text
<helper> structure <input file> <output.json>
```

with the same environment and options file as `import`. It should be
quick (read the tree, don't mesh) and may print `progress:` lines. The
JSON:

```json
{"version": 1, "name": "rig", "nodes": [
  {"id": "a:1", "parent": null, "name": "Leg", "kind": "assembly"},
  {"id": "p:7", "parent": "a:1", "name": "Foot", "kind": "part",
   "copies": 2, "faces": 46}
]}
```

- One node per assembly and per placed part, depth first, a parent
  before its children. `kind` is `assembly` or `part`; `copies` (how
  often the same part is placed, default 1) and `faces` (a rough size,
  default 0) are shown as columns. Other keys are ignored.
- `id` is yours: unique in the file, and the same for the same file in
  `structure` and `import` (don't make it depend on the options).
- File > Import then runs the options dialog, `structure` behind the
  progress window, and shows the tree in the **Import Structure** panel
  (Operandi's own panel; it opens or comes to the front). Each row has a
  check box; an assembly's box turns everything under it on or off and
  shows a dash when its parts differ. Each placed part is its own row, so
  the copies of a repeated part are picked one by one.
- **Import** runs `import` with the option `include`: the ids of the
  checked parts, in file order. It is left out when every part is
  checked. Bring in only those parts; leave out assemblies with nothing
  left in them. `include` is Operandi's key when `structure` is on: a
  `[[importer.option]]` may not use it.
- Scripts: `scene.importReference filename:rig.step
  options:{"include":["p:7"]}` imports the same way without the panel.

## Kit commands

Kit API 2 (`api_version = 2`) adds `[[command]]` tables. Each declares
one command made of command lines Operandi already runs:

```toml
[[command]]
name = "bevelKit.insetFlip"          # required, see "Names"
help = "Insets the selected polygons, then flips them."   # required, one line
example = "bevelKit.insetFlip inset:0.05"                 # optional
undo = true                          # optional, default true: one undo step
run = ["poly.bevel inset:{inset}", "poly.flip"]           # required

[[command.arg]]                      # optional, in order (positional order too)
name = "inset"
type = "distance"                    # text integer float percent distance angle boolean choice
default = "0.1"                      # optional; no default = required
label = "Inset"                      # optional, shown in help
# choices = ["a", "b"]               # only for type = "choice"
```

Put `run` (and every other key of the command) **before** its
`[[command.arg]]` tables: in TOML, a key after a table header belongs to
that table, so a `run` below an argument is read as the argument's field
and refused as unknown.

Once the kit is on, the command works everywhere a built-in one does:
typed on the command line, in menus, pies and toolbars (a form control
naming the command), key maps, Python `operandi.run`, and the MCP
bridge's `command_run` when every line it runs has a headless form.
`help <name>` and `command.list` show it, marked with the kit's name.
Turning the kit off removes its commands at once; a menu, pie or toolbar
entry naming one shows as missing (red, UIC-221) rather than vanishing.

How a command runs:

- **run** is a list of command lines, run in order. `{argname}` becomes
  the argument's value as typed, in braces when it holds spaces
  (`{Road Sign}`). `{{` and `}}` are literal braces. Each line must start
  with a command name, not an argument.
- **Arguments** are given by name (`inset:0.05`) or by position, in the
  order the `[[command.arg]]` tables list them. A value is checked against
  its type: `integer` a whole number, `float` a number, `percent`,
  `distance` and `angle` a number with or without a unit (`50%`, `10cm`,
  `30deg`), `boolean` true/false/on/off/yes/no/1/0, `choice` one of
  `choices` (any case), `text` anything. A missing argument with no
  default is refused: "`<name>`: Missing required argument `<arg>`".
- A line that fails stops the rest and the **whole command is undone**;
  its message is the command's error.
- **undo = true** (the default): the lines make one undo step named after
  the command. Use `undo = false` only for commands whose lines change
  nothing undoable.
- A command given a `?` value is a **query**, whether the caller passes
  it as a bare word (`mykit.thing ?`) or by name (`value:?`): allowed
  only when `run` is a single line (a multi-line command is refused with
  "can't answer ?"), and the answer is that line's answer
  (`run = ["item.channel intensity {value}"]` with `value:?`). An
  argument whose default is `?` makes the bare command a query, so it
  needs a single line too.
- A kit command may call **another command of the same kit**. One that
  calls itself, directly or through others, is refused when the kit
  loads, naming the chain (`a.x calls itself: a.x → a.y → a.x`).
- The MCP bridge (`command_run`) and headless Python run a kit command
  only when every line names a command with a headless form (or another
  such kit command). Otherwise it needs the running app.

### Names

Kit API 2 commands are named freely, not after the kit's id
(`mcpBridge.start` is fine):

- A name is `space.rest`: letters, digits and `_` in `space`, starting
  with a letter; `rest` any non-empty mix of letters, digits, `_` and `.`.
- `space` may be anything **except** Operandi's own namespaces: the first
  part of every built-in dotted name (`poly`, `item`, `scene` ...) plus
  `operandi`, `app`, `kit`, `plugin`, `cmds` and `command`. The refusal
  names the namespace. The kit's own id is always allowed.
- The name can't be an old spelling of a built-in command.
- Names compare ignoring case, like every other command.
- If two kits that are on claim the same name, the first by folder name
  keeps it; the other kit loads without that command, and
  `operandi.kit.list` reports "`<name>` is already `<other kit>`'s
  command".

An `api_version = 1` manifest with a `[[command]]` table is refused with
"commands need kit API 2". Unknown fields are errors, as everywhere in the
manifest.

## Reference-style kits

A kit written for the reference app is a folder with an `index.cfg` at
its top. Operandi reads such folders **without running anything**
(`crates/operandi-core/src/kits/kit_reference.rs`):

```
operandi.kit.check path:<folder or .zip>             the port report, as text
operandi.kit.check path:<folder or .zip> format:json the same, as JSON (MCP command_run)
```

The report lists every part, each **works**, **partly**, **not yet** (with
the step that makes it work) or **never** (with why), with the file and
line it came from, notes (imports refused or missing, version tests), and
the command names the kit uses: how many, how many Operandi knows, and
the unknown ones with their count and where each was first seen, most
used first. The same kit gives the same report every time.

```
DemoTools (demotools 1.2), reference-style kit
  works     index.cfg, 3 imports
  not yet   2 key mappings (InputRemapping) ............ step 3
  not yet   1 mouse mappings (InputRemapping) .......... step 3
  not yet   2 forms (Attributes) ....................... step 4
  not yet   1 embedded views in forms (Attributes) ..... later
  not yet   1 scripts (.py) ............................ step 5
  never     2 compiled plug-ins (Configs/more/keys.cfg:15, bin/demo.lx) ... compiled for the reference app; rewrite as a helper or in Python
  note      index.cfg:7: import ../outside.cfg is outside the kit folder (refused)
  Commands: 9 used, 4 known, 5 unknown:
    demo.missing (4, Configs/forms.cfg:7)
    ...
  Tools: 1 unknown:
    demo.noSuchTool (1, Configs/forms.cfg:12)
```

(Shortened; `fixtures/kits/reference_demo` is the hand-written kit it comes from.) The JSON form
is `{kit, name, version, platform_ok, parts: [{kind, status, count, files,
step}], notes, commands: {known, unknown: [{name, count, first_seen}],
unknown_tools: [...]}}`.

Such a folder installs (`operandi.kit.install`) and turns on like any kit.
In this step it adds nothing when on; `operandi.kit.list` shows
"reference-style kit: N parts work, M not yet (run operandi.kit.check)".

How the folder is read:

- **Recognising it.** A kit folder has `kit.toml`, `index.cfg`, or both.
  With both, `kit.toml` gives the id, name, version, licence and the
  Operandi parts, and `index.cfg` adds the reference-style parts. With
  only `index.cfg`, the id is its `kit` value in lower case (`MyKit` ->
  `mykit`, under the usual id rules), the name is the value as written,
  the version is the optional `version` attribute, the licence shows as
  "not stated", and the folder may have any name.
- **index.cfg** is XML with root `configuration`. Its `and` and `or`
  attributes are load conditions, read in document order, left to right
  from true with no grouping (an attribute may repeat, so the root tag is
  read by hand). Keys: `mac`/`osx`, `win`/`nt`, `unix` (Linux), `app64`
  (true), `app32`/`x86` (false); `!` means "not". Version tests (`ver]N`,
  `rel=N`, `major=N`) count as true and are noted. A kit whose conditions
  are false here is listed as "not for this platform" and not loaded.
- **Imports.** `<import>` text is a path relative to the file holding it,
  or starting `kit_<name>:` for the kit's top. A file is read as a config
  file; a folder reads every `.cfg` under it, sorted by path. Each file is
  read once. A path outside the kit folder is refused and noted.
- **Unreadable XML** names the file and line; the kit lists as "can't
  load" with that message.
- **Parts.** What counts as one, by atom type: a form is a
  `hash type="Sheet"` (Attributes), a key mapping a `hash type="Region"`
  and a mouse mapping a `hash type="Event"` (InputRemapping), a help
  entry a `hash type="Command"` (CommandHelp), an alias a
  `hash type="ScriptAlias"` (ScriptSystem), an icon a `hash type="Icon"`
  and an image a `hash type="Image"` (UIElements), a user value a
  `hash type="Definition"` (UserValues). Other atom types count their
  entries. Files: `.py` inside an `lxserv` folder, other `.py`,
  `.pl`/`.lua`, and compiled files (`.lx`, `.dll`, `.dylib`, `.so`).
- **Form controls** are `list type="Control"` elements in a Sheet; their
  `val` says what they hold: `cmd <command line>` a command, `sub <form
  key>` another form, `div <title>` a divider. Any other first word (`ref`,
  `vt`, `vp`, `vpgroup`, `attrform`, `layer`, `presetbrowserview` ...)
  embeds a view: counted as "embedded views in forms", not yet.
- **Command names** come from form controls' `cmd` lines, key mappings'
  Region text (Event entries hold mouse words, not commands), and string
  literals passed to `lx.eval`, `lx.eval1` and `lx.evalN` in `.py` files
  (a plain text scan). A line's leading `!`, `!!` or `+` is dropped, then
  its first word counts (a trailing `?+` or `?-` doesn't matter). A
  leading `@` is a script, known when the kit has that alias
  (ScriptAlias keys) or file. Other names are looked up in the registry:
  built-ins, aliases (`tool.doApply` is `tool.apply`), old spellings and
  kit commands (the kit's own `[[command]]`s, and with
  `operandi.kit.check` those of the kits the session has on). For `tool.set <id>` lines the id is checked against
  Operandi's tool ids (and old ids it renames); unknown tools get their
  own list.

The classifier is one table, `PART_RULES` in `kit_reference.rs`; later
steps flip its rows to "works":

| Part | Now |
|---|---|
| index.cfg, imports, conditions | works |
| CommandHelp, ScriptSystem, InputRemapping (keys and mouse), UIElements (icons and images) | not yet, step 3 |
| Attributes (forms: menus, toolbars, pies, popovers) | not yet, step 4 |
| views embedded in forms (`ref`, `vt`, `vp` ... controls) | not yet, later |
| `.py` scripts outside `lxserv` | not yet, step 5 |
| `.py` in `lxserv` (commands loaded at start), UserValues | not yet, step 6 |
| `.pl`, `.lua` | never: Operandi runs Python only |
| Extensions32/64 atoms, `.lx` `.dll` `.dylib` `.so` | never: compiled for the reference app; rewrite as a helper or in Python |
| any other atom type | not yet, listed by name |

## Packaging

```bash
scripts/package-kit.sh <kit folder> [output folder]
```

It runs the kit's `build-kit.sh` if there is one, checks `kit.toml`, and
zips the folder (leaving out dot files and `target/` folders) as
`<id>-<version>-<os>-<arch>.zip`, one per platform. The kit can sit at
the top of the zip or inside one folder; both install. Users install with
`operandi.kit.install path:{<zip>}`; `replace:true` installs over an older
version. Operandi marks the declared helpers runnable when it installs.

Shipping kits:

- **macOS** blocks programs from the internet that aren't signed and
  notarized. Sign and notarize your helper (and any libraries next to it)
  before zipping, or users get a "can't be opened" message the first time
  they import. Signing is the kit author's job.
- **Windows**: an unsigned helper may get a SmartScreen warning.
- **Where to publish**: for now, a release on your own GitHub repository
  or website. There is no in-app kit list yet.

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
- `crates/operandi-core/tests/kit_commands.rs` loads command kits and
  runs their commands without the app; `kit_command_run_tests.rs` in the
  app runs `command_macro` typed, from a script and over the MCP bridge.

## Commands

| Command | Does |
|---|---|
| `operandi.kit.check path:<folder or zip> [format:json]` | Port report of a reference-style kit, read without running anything |
| `operandi.kit.list` | Each kit: id, version, on or off, file types, commands (and any another kit has), or why it can't load |
| `operandi.kit.install path:<zip or folder> [replace:true]` | Installs, left off |
| `operandi.kit.enable id:<id>` | Turns a kit on (the user's "I trust this kit" step) |
| `operandi.kit.disable id:<id>` | Turns it off |
| `operandi.kit.reload` | Reads the Kits folder again |
| `operandi.kit.openFolder` | Shows the Kits folder |

## Where it lives in the code

| File | What |
|---|---|
| `crates/operandi-core/src/kits/kit_manifest.rs` | `kit.toml`, `KIT_API_VERSION`, the checks |
| `crates/operandi-core/src/kits/kit_folder.rs` | Finding kits, `kits.toml`, installing |
| `crates/operandi-core/src/kits/kit_import.rs` | The importer table, helper protocol 1, options |
| `crates/operandi-core/src/kits/kit_progress.rs` | `progress:` lines, Cancel |
| `crates/operandi-app/src/files/kit_import_ui.rs` | The options dialog and progress window |
| `crates/operandi-core/src/kits/kit_structure.rs` | `structure` files, the check-box logic (`Picks`) |
| `crates/operandi-app/src/files/kit_structure_ui.rs` | The Import Structure panel |
| `crates/operandi-core/src/kits/kit_reference.rs` | Reference-style kits: index.cfg, imports, conditions, `PART_RULES`, the port report |
| `crates/operandi-core/src/kits/kit_commands.rs` | `[[command]]` tables, their checks, the kit command table (one per editor, `Editor::added_commands`), running them headless |
| `crates/operandi-core/src/commands/command_runtime.rs` | `Registry::register_kit` / `unregister_kit`, the API 2 name rule |
| `crates/operandi-core/src/interchange/mod.rs` | `import` hands kit file types to the table |
| `crates/operandi-app/src/kits/kit_commands.rs` | `operandi.kit.*`, loading kits at start-up |
| `crates/operandi-app/src/kits/kit_command_run.rs` | Kit commands in the app's registry, running their lines |
| `examples/kits/off_import/` | The example importer kit |
| `examples/kits/command_macro/` | The example command kit |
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

## What's next

Later slices, each a small merge; API 1 kits keep working through all of
them:

- a Kits window (list, turn on with a trust prompt, install, remove)
  following the UI bible;
- exporters through the same helper route;
- kit forms and panels (KIT-4), a scene snapshot for bridges, kit item
  kinds.

If your kit needs one of these sooner, say so in an issue: the order
follows what kit authors need.
