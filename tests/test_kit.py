"""The kit half (which items, the file, the settings): python3 -I tests/test_kit.py

A stand-in `operandi` module plays the app: its items, the sample query,
scene.saveAs and the kit panel.

MIT, (c) 2026 Leonard Billeke. See LICENSE.
"""
import json
import os
import sys
import tempfile
import types

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "python"))

fake = types.ModuleType("operandi")


class CommandError(Exception):
    pass


ITEMS = []
RUN = []
QUERIES = []
PANEL = {}


def ident(x=0.0):
    return [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [x, 0, 0, 1]]


def query(command, **args):
    QUERIES.append((command, args))
    assert command == "operandi.scene.sample", command
    ids = [int(i) for i in args["items"].split(",")]
    start, end = args.get("start", 0), args.get("end", 2)
    items = []
    for i in ids:
        it = next(x for x in ITEMS if x["id"] == i)
        frames = []
        for f in range(start, end + 1, args["step"]):
            fr = {"frame": f, "world": ident(f), "visible": True}
            if it["kind"] == "camera":
                fr["camera"] = {"projection": "perspective", "fov_h": 40.0,
                                "focus_distance": 3.0, "f_stop": 8.0, "dof": False}
            frames.append(fr)
        items.append({"id": i, "name": it["name"], "kind": it["kind"],
                      "parent": None, "frames": frames})
    return {"fps": 24.0, "start": start, "end": end, "step": args["step"],
            "render": {"width": 1920, "height": 1080}, "render_camera": None,
            "items": items}


fake.CommandError = CommandError
fake.items = lambda tag=None, value=None: [dict(i) for i in ITEMS]
fake.query = query
fake.run = lambda command, check=True, **args: RUN.append((command, args)) or True
fake.panel_set = lambda p, k, v: PANEL.__setitem__(k, v)
fake.panel_get = lambda p, key=None: dict(PANEL) if key is None else PANEL[key]
sys.modules["operandi"] = fake

import ae_export as kit  # noqa: E402

folder = tempfile.mkdtemp()
kit.start(types.SimpleNamespace(id="ae_export", folder=folder))
assert PANEL["group"] == "AE_Export" and PANEL["scale"] == 100.0

# Nothing in the group and nothing selected: a clear refusal.
ITEMS[:] = [{"id": 1, "name": "Cube", "kind": "mesh", "groups": [], "selected": False}]
try:
    kit.export(path=os.path.join(folder, "a.jsx"))
    raise AssertionError("exported nothing")
except CommandError as e:
    assert "AE_Export" in str(e), e

# The group's camera and locators go; a Backdrop in it is left out; the
# selection outside the group doesn't count.
ITEMS[:] = [
    {"id": 1, "name": "Cube", "kind": "mesh", "groups": [], "selected": True},
    {"id": 2, "name": "Shot Cam", "kind": "camera", "groups": ["AE_Export"], "selected": False},
    {"id": 3, "name": "Track 1", "kind": "groupLocator", "groups": ["AE_Export", "Other"], "selected": False},
    {"id": 4, "name": "Plate", "kind": "backdrop", "groups": ["AE_Export"], "selected": False},
]
out = kit.export(path=os.path.join(folder, "shot"), start="1", end="4")
assert out.endswith("shot.jsx") and os.path.exists(out), out
assert QUERIES[-1][1]["items"] == "2,3", QUERIES[-1]
assert (QUERIES[-1][1]["start"], QUERIES[-1][1]["end"]) == (1, 4)
text = open(out).read()
assert '"name":"Shot Cam"' in text and '"name":"Track 1"' in text and "Plate" not in text
assert '"comp":"shot"' in text
assert RUN == [], RUN
assert PANEL["status"] == "Wrote shot.jsx"

# Without the group, the selection goes; gltf:true writes a .glb beside it.
ITEMS[:] = [
    {"id": 1, "name": "Cube", "kind": "mesh", "groups": [], "selected": True},
    {"id": 2, "name": "Cam", "kind": "camera", "groups": [], "selected": False},
]
out = kit.export(path=os.path.join(folder, "sel.jsx"), gltf="true", step="2")
assert QUERIES[-1][1]["items"] == "1" and QUERIES[-1][1]["step"] == 2
assert RUN == [("scene.saveAs", {"filename": os.path.join(folder, "sel.glb"),
                                 "format": "glb", "export": True})], RUN

assert PANEL["status"] == "Wrote sel.jsx and sel.glb", PANEL["status"]

# A scene the glTF export refuses still keeps its .jsx.
def refuse(command, check=True, **args):
    raise CommandError("Nothing to export: no visible item has polygons")


fake.run = refuse
out = kit.export(path=os.path.join(folder, "noglb.jsx"), gltf="true")
assert os.path.exists(out)
assert PANEL["status"].startswith("Wrote noglb.jsx; no .glb: Nothing"), PANEL["status"]
fake.run = lambda command, check=True, **args: RUN.append((command, args)) or True

# The settings are kept for next time, the panel's values win over them.
saved = json.load(open(os.path.join(folder, "ae_export_settings.json")))
assert saved["gltf"] == "true" and saved["path"].endswith("noglb.jsx"), saved
PANEL["scale"] = 0.0
try:
    kit.export()
    raise AssertionError("scale 0 accepted")
except CommandError as e:
    assert "scale" in str(e), e

# A folder that isn't there is refused before anything is written.
PANEL["scale"] = 50.0
try:
    kit.export(path=os.path.join(folder, "missing", "x.jsx"))
    raise AssertionError("missing folder accepted")
except CommandError as e:
    assert "No folder" in str(e), e

# Into: the panel's choice index or a word; a bad word is refused.
PANEL["path"] = os.path.join(folder, "into.jsx")
PANEL["into"] = 1
kit.export()
assert '"into":"active"' in open(os.path.join(folder, "into.jsx")).read()
try:
    kit.export(into="sideways")
    raise AssertionError("bad into accepted")
except CommandError as e:
    assert "into" in str(e), e
PANEL["into"] = 0

# The nearest exported ancestor is the After Effects parent, past items
# that aren't exported.
every = [{"id": 1, "parent": None}, {"id": 2, "parent": 1}, {"id": 3, "parent": 2},
         {"id": 4, "parent": 3}, {"id": 5, "parent": None}]
assert kit.exported_parents(every, {1, 4, 5}) == {1: None, 4: 1, 5: None}

# Hierarchy reaches the script: a locator under a non-exported group
# under the exported camera is parented to the camera.
ITEMS[:] = [
    {"id": 2, "name": "Cam", "kind": "camera", "groups": ["AE_Export"], "selected": False, "parent": None},
    {"id": 5, "name": "Rig", "kind": "groupLocator", "groups": [], "selected": False, "parent": 2},
    {"id": 6, "name": "Tip", "kind": "locator", "groups": ["AE_Export"], "selected": False, "parent": 5},
]
kit.export(path=os.path.join(folder, "tree.jsx"))
assert '"id":6,"parent":2' in open(os.path.join(folder, "tree.jsx")).read()

# The group commands run Operandi's item group commands.
RUN.clear()
kit.addToGroup()
kit.removeFromGroup(items="6")
kit.addToGroup(group="Shot 2", items="2,6")
assert RUN == [("operandi.itemGroup.add", {"name": "AE_Export"}),
               ("operandi.itemGroup.remove", {"name": "AE_Export", "items": "6"}),
               ("operandi.itemGroup.add", {"name": "Shot 2", "items": "2,6"})], RUN

print("kit: all checks passed")
