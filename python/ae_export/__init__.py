"""After Effects Export, the kit (kit API 2).

Collects the items of an item group (AE_Export by default; the Groups
panel makes it), samples them over the scene's frame range with
`operandi.scene.sample`, and writes a .jsx that After Effects runs to
rebuild them: cameras as cameras, lights as lights, everything else
(locators, Group Locators, meshes) as 3D nulls, keyed on every frame.
With gltf:true a .glb of the scene goes next to it, for After Effects'
own 3D model import.

MIT, (c) 2026 Leonard Billeke. See LICENSE.
"""
import json
import os

import operandi

from ae_export import aejsx

GROUP = "AE_Export"
SETTINGS = "ae_export_settings.json"
DEFAULTS = {
    "path": "~/Desktop/AE_Export.jsx",
    "group": GROUP,
    "scale": 100.0,
    "centre": True,
    "gltf": False,
    "step": 1,
}

_kit = None
_settings = dict(DEFAULTS)


def _flag(v):
    if isinstance(v, bool):
        return v
    return str(v).strip().lower() in ("1", "true", "yes", "on")


def _settings_file():
    return os.path.join(_kit.folder, SETTINGS) if _kit is not None else None


def _load():
    s = dict(DEFAULTS)
    path = _settings_file()
    if path and os.path.exists(path):
        try:
            with open(path) as f:
                s.update({k: v for k, v in json.load(f).items() if k in DEFAULTS})
        except (OSError, ValueError):
            pass
    return s


def _keep():
    path = _settings_file()
    if path:
        try:
            with open(path, "w") as f:
                json.dump(_settings, f, indent=1)
        except OSError:
            pass


def _panel(key, value):
    panel_set = getattr(operandi, "panel_set", None)
    if panel_set is None:
        return
    try:
        panel_set("export", key, value)
    except Exception:   # older Operandi builds have no kit panels
        pass


def _fill_panel():
    for k, v in _settings.items():
        _panel(k, v)


def _read_panel():
    panel_get = getattr(operandi, "panel_get", None)
    if panel_get is None:
        return
    try:
        values = panel_get("export")
    except Exception:
        return
    for k in DEFAULTS:
        if k in values and values[k] is not None:
            _settings[k] = values[k]


def start(kit):
    global _kit, _settings
    _kit = kit
    _settings = _load()
    _fill_panel()


def stop():
    pass


# -- which items -------------------------------------------------------------

EXPORTABLE = ("camera", "light", "locator", "groupLocator", "mesh")


def collect(group=GROUP):
    """The items of item group `group` that After Effects can take, in
    Items-list order; without such a group, the selected items."""
    every = operandi.items()
    members = [i for i in every if group in (i.get("groups") or [])]
    source = "group " + group
    if not members:
        members = [i for i in every if i.get("selected")]
        source = "the selection"
    if not members:
        raise operandi.CommandError(
            "Nothing to export: put the cameras and locators in an item group "
            "called {} (Groups panel), or select them".format(group))
    kept = [i for i in members if i.get("kind") in EXPORTABLE]
    if not kept:
        raise operandi.CommandError(
            "{} holds no camera, light, locator or mesh".format(source))
    return kept, source


def _frame(v):
    if v is None or str(v).strip() in ("", "?"):
        return None
    return int(round(float(v)))


def export(path=None, group=None, start=None, end=None, step=None,
           scale=None, centre=None, gltf=None, comp=None):
    """Writes the .jsx (and with gltf:true a .glb beside it)."""
    _read_panel()
    for key, value in (("path", path), ("group", group), ("step", step),
                       ("scale", scale), ("centre", centre), ("gltf", gltf)):
        if value is not None and str(value) != "":
            _settings[key] = value
    _keep()
    target = os.path.abspath(os.path.expanduser(str(_settings["path"])))
    if not target.lower().endswith(".jsx"):
        target += ".jsx"
    items, source = collect(str(_settings["group"]) or GROUP)
    args = {"items": ",".join(str(i["id"]) for i in items),
            "step": max(1, int(float(_settings["step"])))}
    if _frame(start) is not None:
        args["start"] = _frame(start)
    if _frame(end) is not None:
        args["end"] = _frame(end)
    sample = operandi.query("operandi.scene.sample", **args)
    try:
        opts = aejsx.Options(scale=_settings["scale"], centre=_flag(_settings["centre"]),
                             comp=comp or os.path.splitext(os.path.basename(target))[0])
    except ValueError as e:
        raise operandi.CommandError(str(e))
    text, notes = aejsx.build(sample, opts, source=source)
    folder = os.path.dirname(target)
    if folder and not os.path.isdir(folder):
        raise operandi.CommandError("No folder {}".format(folder))
    with open(target, "w", encoding="utf-8") as f:
        f.write(text)
    print("After Effects: {} items from {}, frames {}-{} -> {}".format(
        len(items), source, sample["start"], sample["end"], target))
    for n in notes:
        print("  " + n)
    status = "Wrote " + os.path.basename(target)
    if _flag(_settings["gltf"]):
        glb = os.path.splitext(target)[0] + ".glb"
        try:
            operandi.run("scene.saveAs", filename=glb, format="glb", export=True)
            print("  and the scene as {} (After Effects: File > Import)".format(glb))
            status += " and " + os.path.basename(glb)
        except operandi.CommandError as e:
            # The .jsx is written; a scene glTF can't take is no reason to
            # lose it.
            print("  no .glb: {}".format(e))
            status += "; no .glb: {}".format(e)
    _panel("status", status)
    return target


def options():
    """Prints every setting."""
    _read_panel()
    for k in sorted(_settings):
        print("  {} = {}".format(k, _settings[k]))
