# plasticity_link for Operandi: Plasticity objects into the scene.
#
# Same flow as the Modo bridge's handler.py (groups -> meshes -> parent ->
# delete what is gone), written against Operandi's `operandi` module.
#
# Which Operandi item belongs to which Plasticity object: with kit API 2
# the items carry tags (PLKD kind, PLID id, PLFN file), so a saved scene
# finds its items again and undo can't confuse the map. Without it (an
# older Operandi) the map lives in MEMORY while Operandi runs.
#
# MIT, (c) 2026 Leonard Billeke. See LICENSE.

import re
from array import array

import operandi

from . import codec
from .codec import ObjectType

TAG_KIND = "PLKD"      # root | group | item
TAG_ID = "PLID"        # Plasticity id
TAG_FILE = "PLFN"      # Plasticity file name
TAG_PUSHED = "PLOUT"   # stable id an Operandi mesh was pushed as

HAS_TAGS = hasattr(operandi, "items")
# One undo step for a whole file (operandi.put_items): without it every
# solid costs several commands, and each command checks the whole scene.
HAS_PUT = HAS_TAGS and hasattr(operandi, "put_items")

# filename -> {"root": id, "items": {pid: id}, "groups": {pid: id}}
MEMORY = {}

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

    @property
    def max_sides(self):
        return {"ngon": 128, "quad": 4}.get(self.facets, 3)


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


# -- where the items are -----------------------------------------------

class Store:
    """The items of one Plasticity file: root group, groups and meshes by
    Plasticity id."""

    def __init__(self, filename):
        self.filename = filename
        self.root = None
        self.items = {}
        self.groups = {}
        if HAS_TAGS:
            for it in operandi.items(tag=TAG_FILE, value=filename):
                kind = it["tags"].get(TAG_KIND)
                if kind == "root":
                    self.root = it["id"]
                    continue
                try:
                    pid = int(it["tags"].get(TAG_ID, ""))
                except ValueError:
                    continue  # a hand-edited tag: leave the item alone
                if kind == "group":
                    self.groups[pid] = it["id"]
                elif kind == "item":
                    self.items[pid] = it["id"]
        else:
            m = MEMORY.get(filename, {})
            self.root = m.get("root")
            self.items = {p: i for p, i in m.get("items", {}).items()
                          if item_exists(i)}
            self.groups = {p: i for p, i in m.get("groups", {}).items()
                           if item_exists(i)}
            if self.root is not None and not item_exists(self.root):
                self.root = None

    def save(self):
        if not HAS_TAGS:
            MEMORY[self.filename] = {"root": self.root,
                                     "items": dict(self.items),
                                     "groups": dict(self.groups)}

    def mark(self, item_id, kind, pid=None):
        if not HAS_TAGS:
            return
        operandi.set_tag(item_id, TAG_FILE, self.filename)
        operandi.set_tag(item_id, TAG_KIND, kind)
        if pid is not None:
            operandi.set_tag(item_id, TAG_ID, pid)

    def ensure_root(self):
        if self.root is None:
            short = self.filename.replace("\\", "/").rsplit("/", 1)[-1]
            self.root = _new_group("Plasticity {}".format(short or "file"))
            self.mark(self.root, "root")
        return self.root

    def all_ids(self):
        return list(self.items.values()) + list(self.groups.values())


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


def _write_mesh(store, data, opts, report):
    pid = data["id"]
    points, polygons = welded(data["vertices"], data["faces"], [], opts)
    item_id = store.items.get(pid)
    if item_id is None:
        operandi.run("mesh.new", name=data["name"] or "Solid")
        item_id = operandi.mesh_get()["item"]
        store.items[pid] = item_id
        store.mark(item_id, "item", pid)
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


def new_report(filename):
    return {"filename": filename, "added": 0, "updated": 0, "removed": 0,
            "refaceted": 0, "failed": [], "solids": []}


def _weld(positions, indices, faces, opts):
    return {"positions": positions, "indices": indices, "faces": faces,
            "scale": opts.unit_scale, "z_up_to_y_up": opts.z_up_to_y_up}


def _material_tag(material_id):
    if material_id is None or material_id < 0:
        return None
    return "Plasticity_Mat_{}".format(material_id)


def _tags(filename, kind, pid=None):
    t = {TAG_FILE: filename, TAG_KIND: kind}
    if pid is not None:
        t[TAG_ID] = str(pid)
    return t


def _apply_batch(filename, objects, opts, deleted, full):
    """apply with one operandi.put_items call for every new and changed
    item."""
    report = new_report(filename)
    store = Store(filename)
    entries, owners, index = [], [], {}

    def add(entry, owner):
        index[owner] = len(entries)
        entries.append(entry)
        owners.append(owner)

    if store.root is None:
        short = filename.replace("\\", "/").rsplit("/", 1)[-1]
        add({"kind": "group", "name": "Plasticity {}".format(short or "file"),
             "tags": _tags(filename, "root")}, ("root", None))

    seen_groups, seen_items = set(), set()
    for data in objects:
        if data["type"] != ObjectType.GROUP.value or data["id"] <= 0:
            continue
        pid = data["id"]
        seen_groups.add(pid)
        entry = {"kind": "group", "name": data["name"] or "Plasticity"}
        if pid in store.groups:
            entry["item"] = store.groups[pid]
        else:
            entry["tags"] = _tags(filename, "group", pid)
        add(entry, ("groups", pid))

    for data in objects:
        if data["type"] not in (ObjectType.SOLID.value,
                                ObjectType.SHEET.value):
            continue
        pid = data["id"]
        seen_items.add(pid)
        entry = {"name": data["name"] or "Solid"}
        if data["vertices"] is not None and data["faces"] is not None:
            # Operandi welds the per-face points (codec.build_ngon_polygons
            # in Rust): much faster than in Python.
            entry["weld"] = _weld(data["vertices"], data["faces"], None, opts)
            if opts.materials:
                entry["material"] = _material_tag(data.get("material_id", -1))
        if pid in store.items:
            entry["item"] = store.items[pid]
            report["updated"] += 1
        else:
            entry["tags"] = _tags(filename, "item", pid)
            if bool(data["flags"] & 1) or not bool(data["flags"] & 2):
                entry["visible"] = False
            report["added"] += 1
        add(entry, ("items", pid))
    report["solids"] = sorted(seen_items)

    for data in objects:
        pid = data["id"]
        table = "groups" if data["type"] == ObjectType.GROUP.value \
            else "items"
        at = index.get((table, pid))
        if pid <= 0 or at is None:
            continue
        parent = data["parent_id"]
        if ("groups", parent) in index:
            entries[at]["parent_entry"] = index[("groups", parent)]
        elif parent in store.groups:
            entries[at]["parent"] = store.groups[parent]
        elif store.root is not None:
            entries[at]["parent"] = store.root
        else:
            entries[at]["parent_entry"] = index[("root", None)]

    if entries:
        ids = operandi.put_items(entries, label="Plasticity")
        for (table, pid), item_id in zip(owners, ids):
            if table == "root":
                store.root = item_id
            else:
                getattr(store, table)[pid] = item_id

    gone = [("items", pid) for pid in deleted if pid in store.items]
    gone += [("groups", pid) for pid in deleted if pid in store.groups]
    if full:
        gone += [("items", p) for p in store.items if p not in seen_items]
        gone += [("groups", p) for p in store.groups if p not in seen_groups]
    for table, pid in gone:
        item_id = getattr(store, table).pop(pid, None)
        if item_id is not None and item_exists(item_id):
            _delete(item_id)
            report["removed"] += 1
    return report


def apply(filename, objects, opts, deleted=(), full=False):
    """Brings `objects` (a list, or a live transaction's adds and updates)
    into the scene. With full, what the file no longer has goes too.
    Returns a report; report["solids"] are the Plasticity ids written."""
    if HAS_PUT:
        return _apply_batch(filename, objects, opts, deleted, full)
    report = new_report(filename)
    store = Store(filename)
    store.ensure_root()

    seen_groups, seen_items = set(), set()
    for data in objects:
        if data["type"] != ObjectType.GROUP.value or data["id"] <= 0:
            continue
        seen_groups.add(data["id"])
        gid = store.groups.get(data["id"])
        if gid is None:
            gid = _new_group(data["name"])
            store.groups[data["id"]] = gid
            store.mark(gid, "group", data["id"])
        else:
            _rename(gid, data["name"])

    hide = []
    for data in objects:
        if data["type"] not in (ObjectType.SOLID.value,
                                ObjectType.SHEET.value):
            continue
        seen_items.add(data["id"])
        try:
            item_id, hidden = _write_mesh(store, data, opts, report)
            if hidden:
                hide.append(item_id)
        except operandi.CommandError as e:
            report["failed"].append("{}: {}".format(data["name"], e))
    report["solids"] = sorted(seen_items)

    for data in objects:
        pid = data["id"]
        if pid <= 0:
            continue
        table = store.groups if data["type"] == ObjectType.GROUP.value \
            else store.items
        item_id = table.get(pid)
        if item_id is None:
            continue
        _parent(item_id, store.groups.get(data["parent_id"], store.root))

    for item_id in hide:
        operandi.run("item.visibility", item=item_id, check=False)

    gone = [("items", pid) for pid in deleted if pid in store.items]
    gone += [("groups", pid) for pid in deleted if pid in store.groups]
    if full:
        gone += [("items", p) for p in store.items if p not in seen_items]
        gone += [("groups", p) for p in store.groups if p not in seen_groups]
    for table, pid in gone:
        item_id = getattr(store, table).pop(pid, None)
        if item_id is not None and item_exists(item_id):
            _delete(item_id)
            report["removed"] += 1
    store.save()
    return report


def apply_refacet(filename, items, opts, materials=None):
    """Writes refaceted geometry (ngons) over the items it belongs to."""
    store = Store(filename)
    if HAS_PUT:
        entries = []
        for it in items:
            item_id = store.items.get(it["plasticity_id"])
            if item_id is None:
                continue
            entry = {"item": item_id,
                     "weld": _weld(it["positions"], it["indices"],
                                   it["faces"], opts)}
            mat = (materials or {}).get(it["plasticity_id"])
            if opts.materials and _material_tag(mat):
                entry["material"] = _material_tag(mat)
            entries.append(entry)
        if entries:
            operandi.put_items(entries, label="Plasticity Refacet")
        return len(entries)
    done = 0
    for it in items:
        item_id = store.items.get(it["plasticity_id"])
        if item_id is None:
            continue
        points, polygons = welded(it["positions"], it["indices"],
                                  it["faces"], opts)
        if not polygons:
            continue
        operandi.mesh_set(points, polygons, item=item_id)
        mat = (materials or {}).get(it["plasticity_id"])
        if opts.materials and mat is not None:
            _material(item_id, mat)
        done += 1
    return done


def refresh(session, opts):
    """One-shot: list the open Plasticity file, bring it in, refacet.
    Returns the report."""
    listing = session.list(only_visible=opts.only_visible)
    filename = listing["filename"]
    objects = listing["add"]
    with operandi.undo_group("Plasticity Refresh"):
        report = apply(filename, objects, opts, full=True)
        if opts.max_sides > 3 and report["solids"]:
            items = session.refacet(filename, report["solids"],
                                    max_sides=opts.max_sides,
                                    tolerance=opts.tolerance,
                                    angle=opts.angle)
            materials = {d["id"]: d.get("material_id", -1) for d in objects}
            report["refaceted"] = apply_refacet(filename, items, opts,
                                                materials)
    return report


# -- push --------------------------------------------------------------

_PUSHED = {}  # item id -> stable id, without tags


def outgoing(opts, item_id=None):
    """The active (or given) mesh as a PUT_SOME item."""
    mesh = operandi.mesh_get(item_id)
    item_id = mesh["item"]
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
        raise operandi.CommandError("The mesh has no polygons to push")
    existing = 0
    if HAS_TAGS:
        try:
            existing = int(operandi.tag(item_id, TAG_PUSHED) or 0)
        except ValueError:
            existing = 0
    else:
        existing = _PUSHED.get(item_id, 0)
    name = next((i["name"] for i in operandi.items()
                 if i["id"] == item_id), None) if HAS_TAGS else None
    return {"key": "operandi:{}".format(item_id), "item": item_id,
            "name": name or "Operandi {}".format(item_id),
            "existing_stable_id": existing, "options": 0,
            "positions": positions, "indices": indices, "sizes": sizes}


def pushed(item_id, stable_id):
    if not stable_id:
        return
    if HAS_TAGS:
        operandi.set_tag(item_id, TAG_PUSHED, stable_id)
    else:
        _PUSHED[item_id] = stable_id


def push_active(session, opts, filename=None):
    """One-shot: sends the active mesh to Plasticity; pushing again
    updates the same Plasticity object. Returns its stable id."""
    item = outgoing(opts)
    filename = filename or session.list(only_visible=True)["filename"]
    stable = session.put(filename, [item]).get(item["key"], 0)
    pushed(item["item"], stable)
    return stable
