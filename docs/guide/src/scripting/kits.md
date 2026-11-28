<!-- help-ids: operandi.kit.list, operandi.kit.install, operandi.kit.enable, operandi.kit.disable, operandi.kit.reload, operandi.kit.openFolder, operandi.kit.remove, operandi.kit.manager, operandi.kit.resetImportOptions, operandi.kit.panelSet, operandi.kit.panelGet ; template: concept ; since: 0.1.0 -->
# Kits and extensions

A kit is an add-on that extends Operandi. A kit can add file types to
**File > Import**, commands, mesh operations, entries in a **Kits** menu
and panels of its own. This page shows how to install, turn on and manage
kits, what else you can extend today, and what isn't there yet.

## Install a kit

Kits come as an `.opkit` package (some older ones as a `.zip`), one per
kind of computer (Mac, Windows, Linux). To install one, do any of these:

- double-click the `.opkit` file in the Finder;
- drop it on Operandi's window;
- choose **System > Install Kit…** and pick it.

Operandi first shows what the kit is: its name, version, authors and
licence, what it adds (file types, commands, mesh operations, menu
entries, panels), what it reaches outside its own folder (a program on
this computer, a folder), and whether it replaces a version you already
have. Nothing is installed yet.

- **Install and Turn On** (Return) installs the kit and turns it on at
  once. This is where you decide to trust it.
- **Install Only** installs it and leaves it off.
- **Cancel** (Escape) changes nothing.

A kit runs programs of its own on your computer. Only turn on kits from
people you trust. Operandi remembers which kits you turned on for next
time, and kits that are on start by themselves when Operandi starts. A
package Operandi can't use (a broken `kit.toml`, or a kit for a newer
Operandi) says why, and nothing is installed.

## The Kit Manager

**System > Kits…** opens the Kit Manager, a window you can keep open
beside your work (it is listed under **Layout > Windows/Palettes** too).
It lists every kit in the **Kits** folder, each with:

- **On**: turns the kit on or off. Turning one on shows what it adds and
  reaches first, and asks.
- its version, licence, what it adds and what it reaches;
- any problem, such as a kit that needs Python scripting while it is off
  (**Preferences > Defaults > Application > Experimental**);
- **Show Folder**, **Remove…** (asks first, then deletes the kit's folder
  and stops it), and **Reset Import Options** for kits that import files
  (their Import dialogs open at the kit's own defaults again).

At the top, **Install Kit…**, **Reload** (reads the folder again after
you changed a kit by hand) and **Show Kits Folder**.

A kit you copied into the **Kits** folder yourself shows as **New**, with
a **Turn On…** button. Operandi never turns such a kit on by itself; when
it starts with new kits there, the status line says so.

## Kit menus and panels

A kit that is on can add entries to a **Kits** menu (next to **Help**)
and panels of its own, listed under **Layout > Windows/Palettes**. A
panel shows the kit's values, buttons and a status line the kit keeps up
to date, such as "Connected". The **Plasticity Link** and **Octane Live
Bridge** examples have both. Turn the kit off and its menu entries and
panels go away.

## Commands for kits

Everything above is a command too, for scripts:

- `operandi.kit.install path:{<package>}` installs without asking
  (`replace:true` installs over the same kit); with no path it shows the
  install dialog.
- `operandi.kit.enable id:<id>` and `operandi.kit.disable id:<id>` turn a
  kit on and off.
- `operandi.kit.remove id:<id>` removes it.
- `operandi.kit.list` lists the kits in the status line.
- `operandi.kit.manager` shows or hides the Kit Manager.
- `operandi.kit.resetImportOptions id:<id>`, `operandi.kit.reload` and
  `operandi.kit.openFolder` do what their buttons do.

Importing with a kit works like any other import, from **File > Import**
or by dropping the file on the window. Operandi waits while the kit reads
the file. If the kit fails, the import stops with the kit's own error
message and your scene is left as it was. A kit that takes longer than its
time limit is stopped.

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

- a list of kits to download from inside Operandi;
- a progress bar or **Cancel** while a kit imports;
- kit panels docked into a layout (they open as their own windows);
- kits that export, or draw and edit kit items;
- compiled modules loaded while Operandi runs.

Until then, Python scripts and forms are the other way to extend Operandi
without rebuilding it.

## Related

- [Python scripting](python.md)
- [Python reference](python-reference.md)
