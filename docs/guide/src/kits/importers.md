<!-- help-ids: ; template: concept ; since: 0.1.0 -->
# Importers and helper protocol 1

An importer kit (API 1) adds file types to **File > Import** and to
drag-and-drop. Operandi never loads the kit's code into itself: the kit
ships a **helper program**, Operandi runs it once per import, and the
helper converts the user's file into a format Operandi reads itself. That
keeps a crashing or slow helper from taking Operandi down, and lets the
helper use any language and any licence.

The fields are in the [manifest reference](manifest.md#importer). The
examples are [`examples/kits/off_import`](https://github.com/operandi3d/operandi/tree/main/examples/kits/off_import)
(a Rust helper, no dependencies) and
[`examples/kits/tri_import`](https://github.com/operandi3d/operandi/tree/main/examples/kits/tri_import) (a Python
script, built in the [tutorial](getting-started.md)). The code is
`crates/operandi-core/src/kits/kit_import.rs`.

## Helper protocol 1

For each import Operandi runs:

```
<helper> import <input file> <output file>
```

- **Environment.** The working folder is the kit's folder.
  `OPERANDI_KIT_PROTOCOL=1` and `OPERANDI_KIT_DIR=<kit folder>` are set.
  Check the protocol and exit with an error if it isn't one you know; a
  later protocol may add new first words besides `import`.
- **Input.** `<input file>` is an absolute path to the user's file. Read
  it; never change it.
- **Output.** `<output file>` is in a new, empty scratch folder, ends in
  the manifest's `output` extension, and is named after the input
  (Operandi names the imported items from it). You may write other files
  next to it (a glTF's `.bin` and textures); the whole folder is deleted
  afterwards.
- **Success.** Write the scene to `<output file>` and exit 0. Operandi
  reads it with its own reader, so what comes in is exactly what that
  reader takes from the format.
- **Notes for the user.** Print lines starting `note:` on stdout
  (`note: 3 faces could not be meshed`). They're shown with the import's
  other notes, the leading `note:` removed. Other stdout lines are
  ignored, so you can leave debug output there.
- **Errors.** Print a plain message on stderr and exit non-zero. The user
  sees the last few non-empty stderr lines, so make the last one say what
  went wrong, in words a user understands (`line 3: expected 9 numbers,
  found 8`, not a stack trace alone).
- **Failure cases.** A helper that crashes, exits non-zero, writes no
  file, or runs past `timeout_seconds` fails the import, and is stopped
  if it's still running. Operandi and the open scene are untouched.
- **Stdin is closed.** Never wait for input or show a window.
- **Stay in your lane.** Don't touch any file except the output folder,
  and don't reach the network.

The import runs while the user waits, with no progress bar or Cancel.
Keep the timeout realistic for big files.

## Choosing the output format

`output` must be a format that carries its own units and axes:

| Output | Good for |
|---|---|
| `glb` / `gltf` | Most importers: metres, Y up, meshes, hierarchy, UVs, basic materials. The best default. |
| `ply` | Plain meshes (points and polygons), the simplest to write by hand. |
| `fbx` | Hierarchies with transforms, when your source library already writes FBX. |
| `usd` / `usda` / `usdc` / `usdz` | Rich scenes, when your library writes USD. |

OBJ and STL aren't allowed: they carry no units, so Operandi would scale
them by the user's File I/O preferences and the same file would import
at different sizes on different machines.

## Writing a helper

**Any language works**: the helper is just a program. Some choices:

- **Rust, C or C++**, compiled per platform. Fast, no runtime for the user
  to install. `off_import` shows a Rust helper in its own Cargo workspace
  (so it doesn't build with Operandi), and a `build-kit.sh` that puts the
  binary where `kit.toml` expects it (`bin/<os>-<arch>/`).
- **Python or another script** with `any` as the platform: quick to write,
  but the user needs the interpreter, and Windows can't run `#!` scripts.
- **A library you wrap**, such as OpenCascade for STEP: ship its shared
  libraries next to the helper and its licence texts with the kit.

Tips:

- Test the helper on its own first, the way Operandi runs it:
  `OPERANDI_KIT_PROTOCOL=1 ./helper import in.ext /tmp/out.glb`.
- Make errors specific (which line, which entity) and put the reason last.
- Write points in metres. If the source format has units, convert; if it
  has none, say in a `note:` what you assumed.
- Large files: stream rather than load everything, and print one
  summary `note:` at the end rather than a line per item.
- Don't print `note:` lines for every warning; sum them up
  (`note: 12 faces skipped (fewer than 3 points)`).

## How kit file types fit in

- A kit adds new extensions only. It can't take over a type Operandi reads
  itself (`obj`, `fbx`, `usd`, `lxo`, `opscene` ...); the manifest is
  refused with ".ext files are read by Operandi itself".
- If two kits that are on claim the same extension, the kit whose folder
  comes first by name keeps it, and the other is reported ("is already
  imported by another kit").
- Turning a kit off removes its file types from **File > Import** at
  once.

## Testing an importer

- Unit-test the helper on its own (`off_import` has `cargo test` tests in
  `helper/`).
- In a QA build, install the kit, turn it on, and import a few real
  files, including a broken one and a big one.
- In Operandi's tests, `crates/operandi-core/tests/kits.rs` drives a kit
  without the app (`kit_folder::install`, `kit_import::load`,
  `kit_import::run`). Its ignored test `the_example_kit_imports_its_cube`
  packs and installs `off_import` end to end:
  `cargo test --locked --workspace -- kits::the_example_kit --ignored`.
  `kit_commands::the_tutorial_kit_imports_and_welds` does the same for
  the tutorial kit.
