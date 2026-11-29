# plasticity_link for Operandi: Plasticity objects into the scene.
#
# Same flow as the Modo bridge's handler.py (groups -> meshes -> parent ->
# delete what is gone), written against Operandi's `operandi` module.
# Everything a refresh or a live update writes is one operandi.put_items
# call: one undo step, and Operandi welds the meshes, keeps the CAD
# normals and marks the hard edges (kit API 2).
#
# The items carry tags (PLKD kind, PLID id, PLFN file), so a saved scene
# finds its items again and undo can't confuse the map:
#
#   Plasticity                      PLKD top
#   └── <file>                      PLKD file
#       ├── Inbox                   PLKD inbox: what came from Plasticity
#       │   ├── <groups, nested>    PLKD group
#       │   └── <meshes>            PLKD item (or preview: the whole file)
#       ├── Outbox                  PLKD outbox: meshes to push
#       └── Bake                    PLKD bake
#
# Items without a PLID (mirrors, anything you add) are never touched.
#
# MIT, (c) 2026 Leonard Billeke. See LICENSE.

import math
import re
from array import array

import operandi

from .codec import ObjectType

TAG_KIND = "PLKD"      # top | file | inbox | outbox | bake | group | item | preview | baked
TAG_ID = "PLID"        # Plasticity id
TAG_FILE = "PLFN"      # Plasticity file name
TAG_PUSHED = "PLOUT"   # stable id an Operandi mesh was pushed as
TAG_BAKE = "PLBK"      # bake pair role: low (live) | high (frozen)

if not hasattr(operandi, "put_items"):
    raise ImportError("Plasticity Link needs an Operandi with "
                      "operandi.put_items (kit API 2)")

# Per polygon, its CAD face (runs "face:count"; polygon_groups.rs).
TAG_FACES = "PLFG"
_ITEM_IN_ANSWER = re.compile(r"\(item (\d+)\)")

# Refacet quality presets: chord tolerance (m), angle (radians).
PRESETS = {
    "draft": (0.01, 0.45),
    "standard": (0.005, 0.35),
    "fine": (0.001, 0.25),
    "ultra": (0.0002, 0.15),
}
FACET_SHAPES = ("cut", "convex", "any")
IMPORT_MODES = ("full", "fast", "preview")


class Options:
    """What a refresh, a refacet and a push do (plink/config.py)."""

    def __init__(self, **kw):
        self.only_visible = bool(kw.get("only_visible", False))
        self.unit_scale = float(kw.get("unit_scale", 1.0))
        self.z_up_to_y_up = bool(kw.get("z_up_to_y_up", True))
        # full: CAD normals + materials; fast: neither (hard edges still
        # shade); preview: the whole file as one mesh.
        self.import_mode = kw.get("import_mode", "full")
        self.hard_edges = bool(kw.get("hard_edges", True))
        self.hard_edge_angle = float(kw.get("hard_edge_angle", 25.0))
        self.materials = bool(kw.get("materials", True))
        self.center_pivots = bool(kw.get("center_pivots", False))
        # Copies of one part come in as Mesh Instances of the first.
        self.instances = bool(kw.get("instances", False))
        self.auto_refresh = bool(kw.get("auto_refresh", False))
        # Refacet
        self.facets = kw.get("facets", "ngon")   # ngon | quad | tri
        self.preset = kw.get("preset", "standard")
        tol, ang = PRESETS.get(self.preset, PRESETS["standard"])
        self.tolerance = float(kw.get("tolerance", tol))
        self.angle = float(kw.get("angle", ang))
        self.facet_shape = kw.get("facet_shape", "cut")
        self.advanced = bool(kw.get("advanced", False))
        self.edge_tolerance = float(kw.get("edge_tolerance", self.tolerance))
        self.edge_angle = float(kw.get("edge_angle", self.angle))
        self.surface_tolerance = float(kw.get("surface_tolerance",
                                              self.tolerance))
        self.surface_angle = float(kw.get("surface_angle", self.angle))
        self.min_width = float(kw.get("min_width", 0.0))
        self.max_width = float(kw.get("max_width", 0.0))
        # Bake pairs' low-poly faceting
        self.lp_tolerance = float(kw.get("lp_tolerance", 0.02))
        self.lp_angle = float(kw.get("lp_angle", 0.6))
        # Auto UV's seams: CAD borders sharper than this (degrees)
        self.uv_seam_angle = float(kw.get("uv_seam_angle", 45.0))
        if self.import_mode not in IMPORT_MODES:
            raise ValueError("import_mode is one of " + ", ".join(IMPORT_MODES))
        if self.facet_shape not in FACET_SHAPES:
            raise ValueError("facet_shape is one of " + ", ".join(FACET_SHAPES))
        if self.facets not in ("ngon", "quad", "tri"):
            raise ValueError("facets is ngon, quad or tri")
        if not self.unit_scale > 0:
            raise ValueError("unit_scale must be above 0")
        if not 0 <= self.hard_edge_angle <= 180:
            raise ValueError("hard_edge_angle is 0 to 180 degrees")
        if not 0 <= self.uv_seam_angle <= 180:
            raise ValueError("uv_seam_angle is 0 to 180 degrees")
        for k in ("tolerance", "angle", "edge_tolerance", "edge_angle",
                  "surface_tolerance", "surface_angle", "min_width",
                  "max_width", "lp_tolerance", "lp_angle"):
            if getattr(self, k, 0) < 0:
                raise ValueError(k + " can't be below 0")

    @property
    def max_sides(self):
        return {"ngon": 128, "quad": 4}.get(self.facets, 3)

    @property
    def normals(self):
        return self.import_mode == "full"

    @property
    def sync_materials(self):
        return self.materials and self.import_mode != "fast"

    def refacet_values(self):
        """REFACET_SOME's numbers, as the Modo kit sends them."""
        chord, chord_angle = self.tolerance, self.angle
        surface, surface_angle = self.tolerance, self.angle
        min_w = max_w = chord_max = 0.0
        if self.advanced:
            chord, chord_angle = self.edge_tolerance, self.edge_angle
            surface, surface_angle = self.surface_tolerance, self.surface_angle
            min_w, max_w = self.min_width, self.max_width
            if 0 < max_w < min_w:
                max_w = min_w
            chord_max = max_w * math.sqrt(0.5)
        return {"chord": chord, "chord_angle": chord_angle,
                "surface": surface, "surface_angle": surface_angle,
                "max_sides": self.max_sides,
                "plane_angle": math.pi / 4.0 if self.max_sides > 4 else 0.0,
                "min_width": min_w, "max_width": max_w,
                "chord_max": chord_max, "shape": self.facet_shape}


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


def _delete(item_id):
    operandi.run("select.item", item=item_id)
    operandi.run("item.delete")


def _file_label(filename):
    return filename.replace("\\", "/").rsplit("/", 1)[-1] or "file"


# -- where the items are -----------------------------------------------

class Store:
    """The items of one Plasticity file, found by their tags."""

    SLOTS = ("file", "inbox", "outbox", "bake")

    def __init__(self, filename):
        self.filename = filename
        self.top = None
        self.slots = {}     # file / inbox / outbox / bake -> item id
        self.items = {}     # pid -> item id
        self.groups = {}    # pid -> item id
        self.preview = None
        self.low = set()    # pids of bake pairs' live low-poly halves
        self.names = {}     # item id -> name
        for it in operandi.items(tag=TAG_KIND, value="top"):
            self.top = it["id"]
            break
        for it in operandi.items(tag=TAG_FILE, value=filename):
            kind = it["tags"].get(TAG_KIND)
            if kind == "root":      # kit 0.2: the file's group
                kind = "file"
            if kind in self.SLOTS:
                self.slots[kind] = it["id"]
            elif kind == "preview":
                self.preview = it["id"]
            elif kind in ("group", "item"):
                try:
                    pid = int(it["tags"].get(TAG_ID, ""))
                except ValueError:
                    continue  # a hand-edited tag: leave the item alone
                (self.groups if kind == "group" else self.items)[pid] = \
                    it["id"]
                self.names[it["id"]] = it["name"]
                if kind == "item" and it["tags"].get(TAG_BAKE) == "low":
                    self.low.add(pid)

    def tags(self, kind, pid=None):
        t = {TAG_FILE: self.filename, TAG_KIND: kind}
        if pid is not None:
            t[TAG_ID] = str(pid)
        return t


class Batch:
    """One put_items call under construction: entries can name items that
    exist or entries made in the same call."""

    def __init__(self, store):
        self.store = store
        self.entries = []
        self.owners = []
        self.index = {}

    def add(self, entry, owner):
        self.index[owner] = len(self.entries)
        self.entries.append(entry)
        self.owners.append(owner)
        return len(self.entries) - 1

    def parent_of(self, entry, owner):
        """Puts `entry` under the item `owner` names: an existing id or an
        entry of this batch."""
        if owner in self.index:
            entry["parent_entry"] = self.index[owner]
        else:
            entry["parent"] = self._existing(owner)

    def _existing(self, owner):
        kind, key = owner
        s = self.store
        if kind == "top":
            return s.top
        if kind in Store.SLOTS:
            return s.slots[kind]
        return getattr(s, kind)[key]

    def has(self, owner):
        if owner in self.index:
            return True
        try:
            return self._existing(owner) is not None
        except KeyError:
            return False

    def structure(self):
        """The Plasticity / file / Inbox / Outbox / Bake groups, made where
        missing."""
        s = self.store
        if s.top is None:
            self.add({"kind": "group", "name": "Plasticity",
                      "tags": {TAG_KIND: "top"}}, ("top", None))
        names = {"file": _file_label(s.filename), "inbox": "Inbox",
                 "outbox": "Outbox", "bake": "Bake"}
        for slot in Store.SLOTS:
            if slot in s.slots:
                continue
            entry = {"kind": "group", "name": names[slot],
                     "tags": s.tags(slot)}
            self.parent_of(entry, ("top", None) if slot == "file"
                           else ("file", None))
            self.add(entry, (slot, None))

    def run(self, label, instances=False):
        if not self.entries:
            return
        try:
            if instances:
                ids = operandi.put_items(self.entries, label=label,
                                         instances=True)
            else:
                ids = operandi.put_items(self.entries, label=label)
        except ValueError as e:
            raise operandi.CommandError("Plasticity: {}".format(e))
        s = self.store
        for (kind, key), item_id in zip(self.owners, ids):
            if kind == "top":
                s.top = item_id
            elif kind in Store.SLOTS:
                s.slots[kind] = item_id
            elif kind == "preview":
                s.preview = item_id
            elif kind == "bakes":
                pass    # frozen copies: nothing tracks them
            else:
                getattr(s, kind)[key] = item_id


# -- geometry ----------------------------------------------------------

def _weld(positions, indices, faces, normals, groups, opts):
    """put_items' weld: Operandi welds Plasticity's per-face points."""
    w = {"positions": positions, "indices": indices, "faces": faces,
         "groups": groups or None, "scale": opts.unit_scale,
         "z_up_to_y_up": opts.z_up_to_y_up,
         "center": opts.center_pivots}
    if opts.normals and normals is not None and len(normals):
        w["normals"] = normals
    if opts.hard_edges:
        w["hard_angle"] = opts.hard_edge_angle
    # Which CAD face each polygon is (operandi.groups.* use it).
    w["groups_tag"] = TAG_FACES
    return w


def _material_tag(material_id):
    if material_id is None or material_id < 0:
        return None
    return "Plasticity_Mat_{}".format(material_id)


def _hidden(data):
    return bool(data["flags"] & 1) or not bool(data["flags"] & 2)


def _is_mesh(data):
    return data["type"] in (ObjectType.SOLID.value, ObjectType.SHEET.value)


def new_report(filename):
    return {"filename": filename, "added": 0, "updated": 0, "removed": 0,
            "refaceted": 0, "failed": [], "solids": []}


def _merged(objects):
    """Every solid of the file as one triangle soup (Preview)."""
    positions, indices, normals = array("f"), array("i"), array("f")
    for data in objects:
        if not _is_mesh(data) or data["vertices"] is None:
            continue
        base = len(positions) // 3
        positions.extend(data["vertices"])
        indices.extend(i + base for i in data["faces"])
        n = data.get("normals")
        normals.extend(n if n is not None and len(n) == len(data["vertices"])
                       else array("f", [0.0]) * len(data["vertices"]))
    return positions, indices, normals


def apply(filename, objects, opts, deleted=(), full=False, only=None):
    """Brings `objects` (a list, or a live transaction's adds and updates)
    into the scene as one undo step. With full, what the file no longer
    has goes too. With `only` (Plasticity ids), just those solids and
    their groups are written and nothing is removed. Returns a report;
    report["solids"] are the Plasticity ids written."""
    report = new_report(filename)
    store = Store(filename)
    batch = Batch(store)
    batch.structure()
    if only is not None:
        full = False
        only = set(only)
        keep = {d["id"] for d in objects if d["id"] in only}
        objects = [d for d in objects
                   if d["id"] in keep or d["type"] == ObjectType.GROUP.value]

    if opts.import_mode == "preview":
        return _apply_preview(store, batch, filename, objects, opts, full,
                              report)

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
            entry["tags"] = store.tags("group", pid)
        batch.add(entry, ("groups", pid))

    for data in objects:
        if not _is_mesh(data):
            continue
        pid = data["id"]
        seen_items.add(pid)
        entry = {"name": data["name"] or "Solid"}
        if pid in store.low:
            # A bake pair's low-poly keeps the name bakers match on.
            entry["name"] = _low_name(entry["name"])
        if data["vertices"] is not None and data["faces"] is not None:
            entry["weld"] = _weld(data["vertices"], data["faces"], None,
                                  data.get("normals"), data.get("groups"),
                                  opts)
            if opts.sync_materials:
                entry["material"] = _material_tag(data.get("material_id", -1))
        if pid in store.items:
            entry["item"] = store.items[pid]
            report["updated"] += 1
        else:
            entry["tags"] = store.tags("item", pid)
            if _hidden(data):
                entry["visible"] = False
            report["added"] += 1
        batch.add(entry, ("items", pid))
    report["solids"] = sorted(seen_items)

    for data in objects:
        pid = data["id"]
        table = "groups" if data["type"] == ObjectType.GROUP.value \
            else "items"
        at = batch.index.get((table, pid))
        if pid <= 0 or at is None:
            continue
        parent = ("groups", data["parent_id"])
        batch.parent_of(batch.entries[at],
                        parent if batch.has(parent) else ("inbox", None))

    if store.preview is not None and full:
        # Back from Preview: the merged mesh goes.
        deleted = list(deleted)
        gone_preview = store.preview
    else:
        gone_preview = None
    batch.run("Plasticity", instances=opts.instances)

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
    if gone_preview is not None and item_exists(gone_preview):
        _delete(gone_preview)
    return report


def _apply_preview(store, batch, filename, objects, opts, full, report):
    """Preview: the whole file as one mesh, the solids removed."""
    positions, indices, normals = _merged(objects)
    entry = {"name": "{} (preview)".format(_file_label(filename)),
             "weld": _weld(positions, indices, None, normals, None, opts)}
    if store.preview is not None:
        entry["item"] = store.preview
    else:
        entry["tags"] = store.tags("preview")
        batch.parent_of(entry, ("inbox", None))
    batch.add(entry, ("preview", None))
    batch.run("Plasticity Preview")
    if full:
        for table in ("items", "groups"):
            for pid, item_id in list(getattr(store, table).items()):
                if item_exists(item_id):
                    _delete(item_id)
                    report["removed"] += 1
    report["added"] = 1
    return report


def apply_refacet(filename, items, opts, materials=None):
    """Writes refaceted geometry (ngons) over the items it belongs to, as
    one undo step. Returns how many items it wrote."""
    store = Store(filename)
    batch = Batch(store)
    for it in items:
        item_id = store.items.get(it["plasticity_id"])
        if item_id is None:
            continue
        entry = {"item": item_id,
                 "weld": _weld(it["positions"], it["indices"], it["faces"],
                               it.get("normals"), it.get("groups"), opts)}
        mat = (materials or {}).get(it["plasticity_id"])
        if opts.sync_materials and _material_tag(mat):
            entry["material"] = _material_tag(mat)
        batch.add(entry, ("items", it["plasticity_id"]))
    batch.run("Plasticity Refacet", instances=opts.instances)
    return len(batch.entries)


def refresh(session, opts):
    """One-shot: list the open Plasticity file, bring it in, refacet.
    Returns the report."""
    listing = session.list(only_visible=opts.only_visible)
    filename = listing["filename"]
    objects = listing["add"]
    with operandi.undo_group("Plasticity Refresh"):
        report = apply(filename, objects, opts, full=True)
        if opts.max_sides > 3 and report["solids"] \
                and opts.import_mode != "preview":
            items = session.refacet(filename, report["solids"], opts)
            materials = {d["id"]: d.get("material_id", -1) for d in objects}
            report["refaceted"] = apply_refacet(filename, items, opts,
                                                materials)
    return report


# -- selection ---------------------------------------------------------

def _base_name(name):
    for end in ("_low", "_high"):
        if name.endswith(end):
            return name[:-len(end)]
    return name


def _low_name(name):
    return _base_name(name) + "_low"


def make_bake_pairs(filename, pids):
    """Each solid's current mesh is copied as <name>_high into the file's
    Bake group (no PLID: refreshes never touch it); the solid itself
    becomes <name>_low, still live. One undo step. Returns the pids."""
    store = Store(filename)
    batch = Batch(store)
    batch.structure()
    done = []
    for pid in pids:
        item_id = store.items.get(pid)
        if item_id is None:
            continue
        base = _base_name(store.names.get(item_id, "Solid"))
        high = {"kind": "mesh", "name": base + "_high", "mesh_from": item_id,
                "tags": {TAG_FILE: filename, TAG_KIND: "baked",
                         TAG_BAKE: "high"}}
        batch.parent_of(high, ("bake", None))
        batch.add(high, ("bakes", pid))
        batch.add({"item": item_id, "name": base + "_low",
                   "tags": {TAG_BAKE: "low"}}, ("items", pid))
        done.append(pid)
    batch.run("Plasticity Bake Pair")
    return done


def auto_uv(item_id, seam_angle=45.0):
    """UVs for a mesh from its CAD borders: those sharper than seam_angle
    (degrees; 0 every border) are the seams of an Unwrap, then the islands
    are packed. A mesh with no border that sharp takes every border."""
    operandi.run("select.item", item=item_id)
    try:
        operandi.run("operandi.groups.borders", tag=TAG_FACES, item=item_id,
                     angle=seam_angle)
    except operandi.CommandError:
        if seam_angle <= 0:
            raise
        operandi.run("operandi.groups.borders", tag=TAG_FACES, item=item_id)
    operandi.run("uv.unwrap", seam=0)
    operandi.run("uv.pack")


def auto_uv_solid(filename, pid, seam_angle=45.0):
    item_id = Store(filename).items.get(pid)
    if item_id is None:
        return
    try:
        auto_uv(item_id, seam_angle)
    except operandi.CommandError as e:
        print("Plasticity: no UVs for the low-poly {}: {}".format(pid, e))


def selected_solids():
    """{filename: [pid, ...]} of the selected Plasticity meshes."""
    out = {}
    for it in operandi.items(tag=TAG_KIND, value="item"):
        if not it.get("selected"):
            continue
        try:
            pid = int(it["tags"].get(TAG_ID, ""))
        except ValueError:
            continue
        if pid > 0:
            out.setdefault(it["tags"].get(TAG_FILE, ""), []).append(pid)
    return out


# -- push --------------------------------------------------------------

def _translation(item_id):
    out = []
    for axis in "XYZ":
        try:
            out.append(float(operandi.query(
                "transform.channel", item=item_id, name="pos." + axis,
                value="?").split()[0]))
        except (operandi.CommandError, ValueError, IndexError):
            out.append(0.0)
    return out


def outgoing(opts, item_id=None):
    """The active (or given) mesh as a PUT_SOME item, in Plasticity's
    space (its position added: rotation and scale aren't sent)."""
    mesh = operandi.mesh_get(item_id)
    item_id = mesh["item"]
    tx, ty, tz = _translation(item_id)
    inv = 1.0 / opts.unit_scale if opts.unit_scale else 1.0
    positions = []
    for (x, y, z) in mesh["points"]:
        x, y, z = x + tx, y + ty, z + tz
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
    try:
        existing = int(operandi.tag(item_id, TAG_PUSHED) or 0)
    except ValueError:
        existing = 0
    name = next((i["name"] for i in operandi.items()
                 if i["id"] == item_id), None)
    return {"key": "operandi:{}".format(item_id), "item": item_id,
            "name": name or "Operandi {}".format(item_id),
            "existing_stable_id": existing, "options": 0,
            "positions": positions, "indices": indices, "sizes": sizes}


def outbox_meshes(filename):
    """Mesh items anywhere under the file's Outbox."""
    outbox = Store(filename).slots.get("outbox")
    if outbox is None:
        return []
    every = operandi.items()
    children = {}
    for it in every:
        children.setdefault(it["parent"], []).append(it)
    found, todo = [], [outbox]
    while todo:
        for it in children.get(todo.pop(), []):
            todo.append(it["id"])
            if it["kind"] == "mesh":
                found.append(it["id"])
    return found


def pushed(item_id, stable_id):
    if stable_id:
        operandi.set_tag(item_id, TAG_PUSHED, stable_id)


def push_active(session, opts, filename=None):
    """One-shot: sends the active mesh to Plasticity; pushing again
    updates the same Plasticity object. Returns its stable id."""
    item = outgoing(opts)
    filename = filename or session.list(only_visible=True)["filename"]
    stable = session.put(filename, [item]).get(item["key"], 0)
    pushed(item["item"], stable)
    return stable


# -- Mirror (Live Instance) and Merge Coplanar ---------------------------

AXES = ("x", "y", "z")


_CHANNEL_VALUE = re.compile(r"=\s*(-?[0-9.eE+-]+)\s*$")


def _channel(item_id, name):
    """One transform channel (pos.X, rot.Y, scl.Z ...) of an item."""
    answer = str(operandi.query("transform.channel", name=name, value="?",
                                item=item_id))
    m = _CHANNEL_VALUE.search(answer.strip())
    if not m:
        raise operandi.CommandError("can't read {}: {}".format(name, answer))
    return float(m.group(1))


def mirror(item_ids, axis):
    """Each mesh gets a Mesh Instance mirrored across the plane through
    its parent's origin normal to `axis` (the world plane for Plasticity's
    meshes, whose groups don't move): it shows the source's mesh, so
    Plasticity's later changes reach it too. The mirror sits beside its
    source and carries no Plasticity tags, so a Refresh leaves it alone.
    A source turned or scaled is refused (only its position is mirrored).
    Returns the new items' ids."""
    k = AXES.index(axis)
    every = {i["id"]: i for i in operandi.items()}
    entries = []
    for item_id in item_ids:
        name = every.get(item_id, {}).get("name", "Mesh")
        turned = any(abs(_channel(item_id, "rot." + a.upper())) > 1e-9
                     for a in AXES)
        scaled = any(abs(_channel(item_id, "scl." + a.upper()) - 1.0) > 1e-9
                     for a in AXES)
        if turned or scaled:
            raise operandi.CommandError(
                "{} is turned or scaled: only an unturned mesh is "
                "mirrored".format(name))
        position = [_channel(item_id, "pos." + a.upper()) for a in AXES]
        position[k] = -position[k]
        scale = [1.0, 1.0, 1.0]
        scale[k] = -1.0
        entry = {
            "kind": "mesh",
            "name": "{} Mirror {}".format(name, axis.upper()),
            "instance_of": item_id,
            "position": position,
            "scale": scale,
        }
        parent = every.get(item_id, {}).get("parent")
        if parent is not None:
            entry["parent"] = parent
        entries.append(entry)
    return operandi.put_items(entries, label="Plasticity Mirror")


def merge_coplanar(item_ids):
    """A live Merge Polygons operation on each mesh's stack: the flat
    triangle fans of planar CAD faces become single polygons; its
    Properties set the angle."""
    for item_id in item_ids:
        operandi.run("select.item", item=item_id)
        operandi.run("meshop.create", type="pmodel.mergePolygons.item")
