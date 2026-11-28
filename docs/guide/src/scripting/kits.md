<!-- help-ids: operandi.kit.list, operandi.kit.install, operandi.kit.enable, operandi.kit.disable, operandi.kit.reload, operandi.kit.openFolder ; template: concept ; since: 0.1.0 -->
# Kits and extensions

A kit is an add-on that extends Operandi. In this version a kit can add
file types to **File > Import**, read by a small program that comes with
the kit. This page shows how to install and turn on a kit, what else you
can extend today, and what isn't there yet.

## Install a kit

Kits come as a `.zip` file, one per kind of computer (Mac, Windows,
Linux). There is no Kits window yet, so you install and turn kits on by
typing commands in the command line.

1. Type `operandi.kit.install path:{/Users/me/Downloads/step_import-1.0.0-macos-aarch64.zip}`.
   Put your own file's path between the braces. The kit is copied into the
   **Kits** folder and left off.
2. Type `operandi.kit.list` to check it's there. The status line lists each
   kit with its version, whether it's on, and the file types it adds.
3. Type `operandi.kit.enable id:step_import`, using the kit's id from the
   list. The status line says which file types **File > Import** now reads.

A kit runs a program of its own on your computer when you import with it.
Only turn on kits from people you trust. Installing a kit never turns it
on; Operandi remembers which kits you turned on for next time.

- `operandi.kit.disable id:<id>` turns a kit off. Its file types leave
  **File > Import**; nothing else changes.
- `operandi.kit.openFolder` shows the **Kits** folder, inside Operandi's
  data folder. To remove a kit, quit Operandi and delete its folder there.
- `operandi.kit.reload` reads the folder again after you change a kit by
  hand.
- To update a kit, install the new zip with `replace:true` added.

Importing with a kit works like any other import, from **File > Import**
or by dropping the file on the window. A kit may ask a few options first
in an **Import** dialog; it opens with the values you last chose. Click
**OK** (Return) to import or **Cancel** (Esc) to leave things as they are.

While the kit reads the file, a progress window shows a bar, what the kit
is doing ("Meshing: 6 of 14 parts") and how long it has taken. Operandi
stays responsive. **Cancel** (or Esc) stops the kit at once; your scene
is left as it was. The imported items arrive together when the kit
finishes, as one step you can undo. A kit that reports no progress shows
a moving bar instead.

If the kit fails, the import stops with the kit's own error message and
your scene is left as it was. A kit that takes longer than its time limit
is stopped.

## Import STEP files with the STEP kit

The STEP kit (`step_import`) reads `.step` and `.stp` files from CAD
programs. Install and turn it on as above, then import a STEP file from
**File > Import**.

- The assembly comes in as it was built: a group for each assembly, named
  as in the CAD file, and a mesh for each part, with its pivot on the part.
- A part used several times (screws, brackets) comes in once as a mesh;
  every other copy is a **Mesh Instance** of it, so editing the first one
  changes them all.
- Colours from the file become materials.
- The status line reports how many parts and unique parts came in, and
  how long each step took. A large assembly can take minutes; the
  progress window shows how far it is, and **Cancel** stops it.

The **Import STEP files** dialog asks:

- **Content**: **Geometry** meshes every part. **Structure Only** brings
  in the assembly (groups, names, placements and repeated parts as Mesh
  Instances) without meshing: each part arrives as its bounding box, in
  seconds, so you can look through a large assembly before meshing it.
- **Tolerance** (0.05 mm) and **Angle** (11.5°) set how closely the mesh
  follows the curved surfaces. Smaller numbers give more polygons.
- **SubD** brings each part in as a subdivision surface (Catmull-Clark)
  whose smooth surface lies on the CAD surface, with the sharp edges as
  creases at 100 %. It takes longer than polygons.
- **Instances** (on): repeated parts come in once, the others as Mesh
  Instances. Off: every part gets its own mesh.
- **Repeat Tolerance** (0.05 mm): how much two parts may differ and still
  count as the same part.

Operandi remembers these values. Rarer settings (the pivot of each part,
the support edges of the SubD cage, UVs, how many processes mesh at once)
are in `settings.toml` in the kit's folder (`operandi.kit.openFolder`,
then the `step_import` folder); the dialog's values win over the same
settings there. Installing a newer version of the kit with `replace:true`
replaces its `settings.toml`, but not the dialog's values.

## Put a script on a menu or button

Every menu and toolbox tab is a form, and a form's buttons run command
lines. Add a button whose line runs your script, and it works like a
built-in command.

This line adds a button to the **System** menu that runs a script file:

```python
import operandi

operandi.run("operandi.form.add",
             line="operandi.python.run file:{/Users/me/Scripts/wave.py}",
             form="menu.system")
```

You can type the same thing as a command line:
`operandi.form.add {operandi.python.run file:{/Users/me/Scripts/wave.py}} form:menu.system`.

- Open **System > Form Editor** to give the button a label, an icon, or a
  different place. You can also make a form of your own there, for a
  toolbox tab full of your scripts.
- Your changes are saved as your own copy of the form in the **Forms**
  folder, inside **Layouts** in Operandi's data folder. The shipped form
  stays as it was.
- `operandi.form.revert menu.system` puts the menu back the way it
  shipped and drops your copy.
- A script can't have a key of its own yet: the **Input Map** binds
  Operandi's own actions, not command lines.

## Scenes made with kits

A scene can hold items of a kind that comes from a kit, such as a point
cloud. This version has no kits installed, so it treats such items with
care instead of refusing the file:

- the scene opens, and the item shows in the **Items** list marked as
  needing its kit;
- the viewport draws it as a dashed box where it sits;
- it is saved back exactly as it came, so a later build with the kit gets
  it back whole;
- a script can read its values with
  `item.channel name:<value> value:? item:<id>`, but not change them.

Mesh operations of an unknown kind are kept the same way.

## Make a kit

[docs/KITS.md](https://github.com/operandi3d/operandi/blob/main/docs/KITS.md)
explains how to make a kit, and `examples/kits/off_import` in the source
is a small one to copy.

## For developers building Operandi

If you build Operandi from source, two entry points already take additions
from outside Operandi's own tables. Both are Rust, compiled into your own
build; nothing is loaded while Operandi runs.

| Entry point | Adds | Rules it checks |
|---|---|---|
| `Registry::register` (`crates/operandi-core/src/commands/command_runtime.rs`) | Commands under a namespace of your own, such as `mykit.cable.make` | Every name starts with the namespace; no namespace or name of Operandi's own; something to run it |
| `meshop_types::register` (`crates/operandi-core/src/meshops/meshop_types.rs`) | A mesh operation type, with its form and default values | A dotted id such as `mykit.cable.item`; every value has a form field; the defaults read back |

Read [CONTRIBUTING.md](https://github.com/operandi3d/operandi/blob/main/CONTRIBUTING.md)
before you start; it covers licences and how changes get in.

## What isn't there yet

This version has none of the following:

- a **Kits** window or menu (kits are managed with the commands above);
- kits that export, add commands, panels or mesh operations, or draw and
  edit kit items;
- commands, panels or mesh operations written in Python;
- compiled modules loaded while Operandi runs.

Until then, Python scripts and forms are the other way to extend Operandi
without rebuilding it.

## Related

- [Python scripting](python.md)
- [Python reference](python-reference.md)
