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


def _flag(value):
    return str(value).lower() in ("1", "true", "on", "yes")


# -- commands (kit.toml [[python.command]]) ---------------------------------

def connect(server=None):
    _link.opts = _options()
    _link.connect(server or _settings.get("server", "localhost:8980"))


def disconnect():
    _link.disconnect()
    _show_status()


def refresh(visible=None, selected="false"):
    """Brings the open Plasticity file in. selected:true refreshes only
    the selected Plasticity meshes and removes nothing."""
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
    link = _need_link()
    if not link.filename:
        raise operandi.CommandError("Refresh once first, so the kit knows "
                                    "which Plasticity file to push to")
    link.put(link.filename, [scene.outgoing(link.opts)])


def pushOutbox():
    """Sends every mesh under the file's Outbox group."""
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
    link = _need_link()
    s = dict(_settings)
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
        v = config.parse(key, value)
    except (KeyError, ValueError) as e:
        raise operandi.CommandError(str(e))
    trial = dict(_settings)
    trial[key] = v
    if key == "preset" and v in scene.PRESETS:
        trial["tolerance"], trial["angle"] = scene.PRESETS[v]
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
    print("Plasticity: {} = {}".format(key, v))


def options():
    """Prints every setting."""
    for k in sorted(_settings):
        print("  {} = {}".format(k, _settings[k]))


def status():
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
