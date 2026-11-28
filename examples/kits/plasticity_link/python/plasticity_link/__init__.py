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


# -- commands (kit.toml [[command]]) -----------------------------------------

def connect(server=None):
    _link.opts = _options()
    _link.connect(server or _settings.get("server", "localhost:8980"))


def disconnect():
    _link.disconnect()
    _show_status()


def refresh(visible=None):
    only = _settings.get("only_visible", False) if visible is None \
        else _flag(visible)
    _need_link().list(only_visible=only)
    _show_status()


def liveLink(on="true"):
    link = _need_link()
    link.subscribe(_flag(on))
    print("Plasticity: live link {}".format("on" if link.live else "off"))
    _show_status()


def push():
    link = _need_link()
    if not link.filename:
        raise operandi.CommandError("Refresh once first, so the kit knows "
                                    "which Plasticity file to push to")
    link.put(link.filename, [scene.outgoing(link.opts)])


def refacet(facets=None):
    link = _need_link()
    if facets:
        link.opts.facets = facets
    if not link.filename:
        raise operandi.CommandError("Refresh once first")
    store = scene.Store(link.filename)
    link.refacet(link.filename, sorted(store.items))


def status():
    _show_status()
    if _link is None or not _link.connected:
        print("Plasticity: not connected")
    else:
        print("Plasticity: connected to {}, file {}, live link {}".format(
            _link.server, _link.filename or "(not listed yet)",
            "on" if _link.live else "off"))
