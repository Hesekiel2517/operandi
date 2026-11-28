# plasticity_link for Operandi: Plasticity objects into the scene.
#
# Same flow as the Modo bridge's handler.py (list -> groups -> meshes ->
# parent -> delete what is gone), written against Operandi's `operandi`
# Python module. Operandi has no item tags yet, so which Operandi item
# belongs to which Plasticity id is kept in MAP below; Operandi keeps the
# interpreter between scripts, so the map lives as long as the app.
#
# MIT, (c) 2026 Leonard Billeke. See LICENSE.

import re

import operandi

from . import codec
from .codec import ObjectType

# filename -> {"root": item id, "items": {pid: id}, "groups": {pid: id}}
MAP = {}

_ITEM_IN_ANSWER = re.compile(r"\(item (\d+)\)")


class Options:
    def __init__(self, **kw):
        self.only_visible = kw.get("only_visible", False)
        self.unit_scale = float(kw.get("unit_scale", 1.0))
        self.z_up_to_y_up = bool(kw.get("z_up_to_y_up", False))
        self.facets = kw.get("facets", "ngon")   # ngon | quad | tri
        self.tolerance = float(kw.get("tolerance", 0.01))
        self.angle = float(kw.get("angle", 0.35))
        self.materials = bool(kw.get("materials", True))


# -- small operandi helpers ------------------------------------------

def active_item():
    """The active item's id (transform.channel answers name and id)."""
    answer = operandi.query("transform.channel", name="pos.X", value="?")
    m = _ITEM_IN_ANSWER.search(str(answer))
    if not m:
        raise operandi.CommandError("No active item")
    return int(m.group(1))


def item_exists(item_id):
    try:
        operandi.query("transform.channel", name="pos.X", value="?",
                       item=item_id)
        return True
    except operandi.CommandError:
        return False


def _select(item_id):
    operandi.run("select.item", item=item_id)


def _rename(item_id, name):
    _select(item_id)
    operandi.run("item.name", name=name or "Plasticity")


def _parent(item_id, parent_id):
    operandi.run("item.parent", item=item_id, parent=parent_id,
                 keep_position=False)


def _delete(item_id):
    _select(item_id)
    operandi.run("item.delete")


def _new_group(name):
    operandi.run("item.create", type="locator.group")
    gid = active_item()
    _rename(gid, name)
    return gid


# -- geometry ----------------------------------------------------------

def _points(unique_positions, opts):
    s = opts.unit_scale
    if opts.z_up_to_y_up:
        return [(x * s, z * s, -y * s) for (x, y, z) in unique_positions]
    return [(x * s, y * s, z * s) for (x, y, z) in unique_positions]


def welded(positions, indices, faces, opts):
    """Plasticity's per-face vertices welded into shared points; with
    per-loop `faces` (a refacet) CAD faces stay ngons."""
    unique, polygons, _, _ = codec.build_ngon_polygons(
        positions, indices, faces)
    return _points(unique, opts), polygons


def _material(item_id, material_id):
    if material_id is None or material_id < 0:
        return
    _select(item_id)
    operandi.run("poly.setMaterial",
                 name="Plasticity_Mat_{}".format(material_id), check=False)


def _write_mesh(state, data, opts, report):
    pid = data["id"]
    points, polygons = welded(data["vertices"], data["faces"], [], opts)
    item_id = state["items"].get(pid)
    if item_id is not None and not item_exists(item_id):
        item_id = None
    if item_id is None:
        operandi.run("mesh.new", name=data["name"] or "Solid")
        item_id = operandi.mesh_get()["item"]
        state["items"][pid] = item_id
        report["added"] += 1
        hidden = bool(data["flags"] & 1) or not bool(data["flags"] & 2)
    else:
        _rename(item_id, data["name"])
        report["updated"] += 1
        hidden = False
    if polygons:
        operandi.mesh_set(points, polygons, item=item_id)
    if opts.materials:
        _material(item_id, data.get("material_id", -1))
    return item_id, hidden


# -- the refresh -------------------------------------------------------

def refresh(session, opts):
    """Brings the open Plasticity file into the scene. Returns a report
    dict (filename, added, updated, removed, refaceted)."""
    listing = session.list(only_visible=opts.only_visible)
    filename = listing["filename"]
    objects = listing["add"]
    report = {"filename": filename, "added": 0, "updated": 0,
              "removed": 0, "refaceted": 0, "failed": []}

    state = MAP.setdefault(filename, {"root": None, "items": {},
                                      "groups": {}})
    if state["root"] is None or not item_exists(state["root"]):
        state["root"] = _new_group("Plasticity {}".format(
            filename.rsplit("/", 1)[-1] or filename))

    with operandi.undo_group("Plasticity Refresh"):
        # groups first, so meshes can be parented to them
        seen_groups = set()
        for data in objects:
            if data["type"] != ObjectType.GROUP.value or data["id"] <= 0:
                continue
            seen_groups.add(data["id"])
            gid = state["groups"].get(data["id"])
            if gid is None or not item_exists(gid):
                state["groups"][data["id"]] = _new_group(data["name"])
            else:
                _rename(gid, data["name"])

        seen_items = set()
        hide = []
        for data in objects:
            if data["type"] not in (ObjectType.SOLID.value,
                                    ObjectType.SHEET.value):
                continue
            seen_items.add(data["id"])
            try:
                item_id, hidden = _write_mesh(state, data, opts, report)
                if hidden:
                    hide.append(item_id)
            except operandi.CommandError as e:
                report["failed"].append("{}: {}".format(data["name"], e))

        # hierarchy
        for data in objects:
            pid = data["id"]
            if pid <= 0:
                continue
            scope = "groups" if data["type"] == ObjectType.GROUP.value \
                else "items"
            item_id = state[scope].get(pid)
            if item_id is None:
                continue
            parent = state["groups"].get(data["parent_id"], state["root"])
            _parent(item_id, parent)

        for item_id in hide:
            operandi.run("item.visibility", item=item_id, check=False)

        # what Plasticity no longer has
        for scope, seen in (("items", seen_items), ("groups", seen_groups)):
            for pid in [p for p in state[scope] if p not in seen]:
                item_id = state[scope].pop(pid)
                if item_exists(item_id):
                    _delete(item_id)
                    report["removed"] += 1

        # ngons / quads: ask Plasticity to facet again
        if opts.facets in ("ngon", "quad") and seen_items:
            max_sides = 128 if opts.facets == "ngon" else 4
            items = session.refacet(filename, sorted(seen_items),
                                    max_sides=max_sides,
                                    tolerance=opts.tolerance,
                                    angle=opts.angle)
            materials = {d["id"]: d.get("material_id", -1) for d in objects}
            for it in items:
                item_id = state["items"].get(it["plasticity_id"])
                if item_id is None:
                    continue
                points, polygons = welded(it["positions"], it["indices"],
                                          it["faces"], opts)
                if not polygons:
                    continue
                operandi.mesh_set(points, polygons, item=item_id)
                if opts.materials:
                    _material(item_id, materials.get(it["plasticity_id"]))
                report["refaceted"] += 1
    return report


# -- push --------------------------------------------------------------

def push_active(session, opts, filename=None):
    """Sends the active mesh to Plasticity; pushing again updates the same
    Plasticity object. Returns its stable id."""
    mesh = operandi.mesh_get()
    item_id = mesh["item"]
    filename = filename or session.list(only_visible=True)["filename"]
    pushed = MAP.setdefault("__pushed__", {})
    inv = 1.0 / opts.unit_scale if opts.unit_scale else 1.0
    positions = []
    for (x, y, z) in mesh["points"]:
        if opts.z_up_to_y_up:
            x, y, z = x, -z, y
        positions.extend((x * inv, y * inv, z * inv))
    indices, sizes = [], []
    for poly in mesh["polygons"]:
        if len(poly) < 3:
            continue
        indices.extend(poly)
        sizes.append(len(poly))
    if not sizes:
        raise operandi.CommandError("The active mesh has no polygons")
    key = "operandi:{}".format(item_id)
    result = session.put(filename, [{
        "key": key, "name": "Operandi {}".format(item_id),
        "existing_stable_id": pushed.get(item_id, 0), "options": 0,
        "positions": positions, "indices": indices, "sizes": sizes}])
    stable = result.get(key, 0)
    if stable:
        pushed[item_id] = stable
    return stable
