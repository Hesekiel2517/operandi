"""Plasticity Link, the kit (kit API 2): Operandi's half of the bridge.

Operandi imports this module when the kit is turned on and calls
start(kit); each [[command]] in kit.toml calls the function of the same
name here, on Operandi's turn (one undo step each). Settings come from
plasticity_settings.json in the kit folder (see plink/config.py).

MIT, (c) 2026 Leonard Billeke. See LICENSE.
"""
import os

import operandi

from plink import config, scene
from plink.live import Link

_kit = None
_link = None
_settings = {}


def start(kit):
    global _kit, _link, _settings
    _kit = kit
    _settings = config.load(kit.folder)
    _link = Link(kit.id, _options())
    _link.on_change = _show_status
    _fill_panel()
    _show_status()


def stop():
    if _link is not None:
        _link.disconnect()


def _options():
    s = dict(_settings)
    s.pop("server", None)
    return scene.Options(**s)


def _need_link():
    if _link is None or not _link.connected:
        raise operandi.CommandError(
            "Not connected to Plasticity: run plasticity_link.connect first")
    return _link


def _status_text():
    if _link is None or not _link.connected:
        return "Not connected"
    return "Connected to {}{}{}".format(
        _link.server,
        ", file " + _link.filename if _link.filename else "",
        ", live link on" if _link.live else "")


def _show_status():
    """The kit panel's status line ([[panel]] link in kit.toml). Older
    Operandi builds have no kit panels; the kit works without it."""
    panel_set = getattr(operandi, "panel_set", None)
    if panel_set is None:
        return
    try:
        panel_set("link", "status", _status_text())
    except Exception:   # a status line must never break the kit
        pass


# -- the panel ([[panel]] link): its fields are named like the settings -----

CHOICES = {
    "import_mode": ["full", "fast", "preview"],
    "facets": ["ngon", "quad", "tri"],
    "preset": ["draft", "standard", "fine", "ultra"],
    "facet_shape": ["cut", "convex", "any"],
}
PANEL_KEYS = [
    "server", "import_mode", "only_visible", "auto_refresh", "hard_edges",
    "hard_edge_angle", "materials", "center_pivots", "instances",
    "z_up_to_y_up",
    "unit_scale", "facets", "preset", "facet_shape", "advanced",
    "edge_tolerance", "edge_angle", "surface_tolerance", "surface_angle",
    "min_width", "max_width", "lp_tolerance", "lp_angle", "uv_seam_angle",
]
_panel_filled = False


def _choice(key, value):
    """A choice's name; the panel gives its index ("1" or 1)."""
    names = CHOICES.get(key)
    text = str(value).strip()
    if names and text.isdigit() and int(text) < len(names):
        return names[int(text)]
    return text


def _fill_panel():
    """Shows the settings in the panel (the settings win over what the
    panel had)."""
    global _panel_filled
    panel_set = getattr(operandi, "panel_set", None)
    if panel_set is None:
        return
    try:
        for k in PANEL_KEYS:
            v = _settings.get(k, config.DEFAULTS[k])
            if k in CHOICES:
                v = CHOICES[k].index(v) if v in CHOICES[k] else 0
            panel_set("link", k, v)
        _panel_filled = True
    except Exception:   # no panel (yet): the commands work without it
        pass


def _read_panel():
    """Takes the panel's values as settings and keeps them, before every
    command, so a button runs with what the panel shows."""
    if not _panel_filled:
        _fill_panel()
        return
    panel_get = getattr(operandi, "panel_get", None)
    if panel_get is None:
        return
    try:
        vals = panel_get("link")
    except Exception:
        return
    if not isinstance(vals, dict):
        return
    trial = dict(_settings)
    for k in PANEL_KEYS:
        if k not in vals or vals[k] is None:
            continue
        v = vals[k]
        d = config.DEFAULTS[k]
        if k in CHOICES:
            v = _choice(k, v)
        elif isinstance(d, bool):
            v = bool(v)
        elif isinstance(d, float):
            v = float(v)
        else:
            v = str(v)
        trial[k] = v
    if trial.get("preset") != _settings.get("preset") and \
            trial["preset"] in scene.PRESETS:
        trial["tolerance"], trial["angle"] = scene.PRESETS[trial["preset"]]
    if trial != _settings:
        _keep(trial)


def _keep(trial):
    """Checks settings, then makes them the kit's and saves them."""
    o = dict(trial)
    o.pop("server", None)
    try:
        scene.Options(**o)
    except ValueError as e:
        raise operandi.CommandError(str(e))
    _settings.clear()
    _settings.update(trial)
    config.save(_kit.folder, _settings)
    if _link is not None:
        _link.opts = _options()


def _flag(value):
    return str(value).lower() in ("1", "true", "on", "yes")


# -- commands (kit.toml [[python.command]]) ---------------------------------

def connect(server=None):
    _read_panel()
    _link.opts = _options()
    _link.connect(server or _settings.get("server", "localhost:8980"))


def disconnect():
    _read_panel()
    _link.disconnect()
    _show_status()


def refresh(visible=None, selected="false"):
    """Brings the open Plasticity file in. selected:true refreshes only
    the selected Plasticity meshes and removes nothing."""
    _read_panel()
    link = _need_link()
    link.opts = _options()
    only = _settings.get("only_visible", False) if visible is None \
        else _flag(visible)
    if _flag(selected):
        ids = [p for ids in scene.selected_solids().values() for p in ids]
        if not ids:
            raise operandi.CommandError(
                "Select the Plasticity meshes to refresh")
        link.list(only_visible=only, only=ids)
    else:
        link.list(only_visible=only)
    _show_status()


def liveLink(on="true", selected="false"):
    """on:true streams Plasticity's changes; selected:true only those of
    the selected meshes."""
    _read_panel()
    link = _need_link()
    link.opts = _options()
    if _flag(on) and _flag(selected):
        by_file = scene.selected_solids()
        if not by_file:
            raise operandi.CommandError(
                "Select the Plasticity meshes to follow")
        filename, ids = next(iter(by_file.items()))
        link.subscribe(True, filename, ids)
        print("Plasticity: live link on for {} mesh(es)".format(len(ids)))
        return
    link.subscribe(_flag(on))
    print("Plasticity: live link {}".format("on" if link.live else "off"))
    _show_status()


def push():
    """Sends the active mesh to Plasticity."""
    _read_panel()
    link = _need_link()
    if not link.filename:
        raise operandi.CommandError("Refresh once first, so the kit knows "
                                    "which Plasticity file to push to")
    link.put(link.filename, [scene.outgoing(link.opts)])


def pushOutbox():
    """Sends every mesh under the file's Outbox group."""
    _read_panel()
    link = _need_link()
    if not link.filename:
        raise operandi.CommandError("Refresh once first")
    n = link.push_outbox(link.filename)
    if not n:
        print("Plasticity: the Outbox is empty")


def refacet(facets=None, preset=None, shape=None):
    """Facets the selected Plasticity meshes again (all of the file's when
    none is selected): facets:ngon, quad or tri; preset:draft, standard,
    fine or ultra; shape:cut, convex or any."""
    _read_panel()
    link = _need_link()
    s = dict(_settings)
    facets = facets and _choice("facets", facets)
    preset = preset and _choice("preset", preset)
    shape = shape and _choice("facet_shape", shape)
    if facets:
        s["facets"] = facets
    if preset:
        if preset not in scene.PRESETS:
            raise operandi.CommandError("preset is one of " +
                                        ", ".join(scene.PRESETS))
        s["preset"] = preset
        s["tolerance"], s["angle"] = scene.PRESETS[preset]
    if shape:
        s["facet_shape"] = shape
    s.pop("server", None)
    try:
        link.opts = scene.Options(**s)
    except ValueError as e:
        raise operandi.CommandError(str(e))
    if not link.filename:
        raise operandi.CommandError("Refresh once first")
    picked = scene.selected_solids().get(link.filename)
    ids = picked or sorted(scene.Store(link.filename).items)
    link.refacet(link.filename, ids, force=True)


def option(key, value):
    """Changes a setting (plink/config.py) and keeps it for next time."""
    try:
        v = config.parse(key, _choice(key, value))
    except (KeyError, ValueError) as e:
        raise operandi.CommandError(str(e))
    trial = dict(_settings)
    trial[key] = v
    if key == "preset" and v in scene.PRESETS:
        trial["tolerance"], trial["angle"] = scene.PRESETS[v]
    _keep(trial)
    _fill_panel()
    print("Plasticity: {} = {}".format(key, v))


def options():
    """Prints every setting."""
    _read_panel()
    for k in sorted(_settings):
        print("  {} = {}".format(k, _settings[k]))


def status():
    _read_panel()
    _show_status()
    if _link is None or not _link.connected:
        print("Plasticity: not connected")
    else:
        live = "off"
        if _link.live:
            live = "on" if _link.live_only is None else \
                "on for {} mesh(es)".format(len(_link.live_only[1]))
        print("Plasticity: connected to {}, file {}, live link {}, "
              "import {}".format(
                  _link.server, _link.filename or "(not listed yet)", live,
                  _link.opts.import_mode))


# -- CAD utilities: whole CAD faces (the PLFG tag a refresh writes) ---------

def _groups(command, label, **args):
    _read_panel()
    try:
        operandi.run(command, tag=scene.TAG_FACES, **args)
    except operandi.CommandError as e:
        raise operandi.CommandError("{}: {}".format(label, e))


def selectFaces(fillets="false"):
    """Grows the polygon selection to the whole CAD faces it touches;
    fillets:true adds the fillets next to them."""
    if _flag(fillets):
        _groups("operandi.groups.select", "Select CAD Faces", fillets="true")
    else:
        _groups("operandi.groups.select", "Select CAD Faces")


def selectBorders():
    """Selects the edges between CAD faces."""
    _groups("operandi.groups.borders", "Select CAD Borders")


def tagParts():
    """A Part tag per CAD face (Face 0, Face 1 ...)."""
    _groups("operandi.groups.parts", "Tag Parts")


def selectionSets():
    """A polygon selection set per CAD face."""
    _groups("operandi.groups.sets", "Selection Sets")


def bevelBorders():
    """A live Edge Bevel on the CAD borders: the borders are selected and
    an Edge Bevel goes on the mesh's stack (its Properties set the width)."""
    _groups("operandi.groups.borders", "Bevel CAD Borders")
    operandi.run("meshop.create", type="edge.bevel.item")


def autoUV():
    """UVs from the CAD borders: they are the seams of an Unwrap of the
    active mesh, then the islands are packed."""
    _read_panel()
    picked = [i["id"] for i in operandi.items() if i.get("selected")]
    if not picked:
        raise operandi.CommandError("Auto UV: select a Plasticity mesh")
    try:
        scene.auto_uv(picked[0], _options().uv_seam_angle)
    except operandi.CommandError as e:
        raise operandi.CommandError("Auto UV: {}".format(e))


def _picked_meshes(label):
    picked = [i["id"] for i in operandi.items()
              if i.get("selected") and i.get("kind") == "mesh"]
    if not picked:
        raise operandi.CommandError("{}: select a mesh".format(label))
    return picked


def mirror(axis="x"):
    """Mirrors the selected meshes across the world X, Y or Z plane as
    live Mesh Instances: Plasticity's changes to a source reach its
    mirror too."""
    axis = str(axis).strip().lower()
    if axis not in scene.AXES:
        raise operandi.CommandError("Mirror: axis is x, y or z")
    picked = _picked_meshes("Mirror")
    try:
        ids = scene.mirror(picked, axis)
    except operandi.CommandError as e:
        raise operandi.CommandError("Mirror: {}".format(e))
    print("Plasticity: {} mirror(s) across {}".format(len(ids), axis.upper()))


def mergeCoplanar():
    """A live Merge Polygons on each selected mesh: flat CAD faces become
    single polygons (the operation's Properties set the angle)."""
    scene.merge_coplanar(_picked_meshes("Merge Coplanar"))


def bakePair():
    """Each selected Plasticity mesh becomes a bake pair: <name>_high, its
    mesh now, frozen in the file's Bake group; <name>_low, the solid
    itself, faceted again from the CAD surface as triangles with the
    low-poly quality (lp_tolerance, lp_angle) and unwrapped. The low-poly
    stays live: Plasticity's changes still reach it."""
    link = _need_link()
    _read_panel()
    by_file = scene.selected_solids()
    if not by_file:
        raise operandi.CommandError(
            "Bake Pair: select the Plasticity meshes to pair")
    s = dict(_settings)
    s.pop("server", None)
    s.update(facets="tri", advanced=False,
             tolerance=_settings["lp_tolerance"],
             angle=_settings["lp_angle"])
    low = scene.Options(**s)
    for filename, pids in by_file.items():
        done = scene.make_bake_pairs(filename, pids)
        link.pending_bake_uv.update((filename, p) for p in done)
        link.refacet(filename, done, force=True, opts=low)
        print("Plasticity: {} bake pair(s), low-poly faceting from "
              "Plasticity...".format(len(done)))
