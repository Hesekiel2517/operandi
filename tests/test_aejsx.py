"""The conversion and the script: python3 -I tests/test_aejsx.py

Checks the axes, rotations, lens and keys against hand-worked cases, and,
when Node.js is installed, runs the written .jsx against a stand-in of
After Effects' object model (tests/fake_ae.js) to check what it builds.

MIT, (c) 2026 Leonard Billeke. See LICENSE.
"""
import json
import math
import os
import random
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "python"))
# The package's kit half imports Operandi's module; a bare stand-in will do.
sys.modules.setdefault("operandi", __import__("types").ModuleType("operandi"))

from ae_export import aejsx  # noqa: E402


def close(a, b, eps=1e-6):
    if isinstance(a, (list, tuple)):
        return all(close(x, y, eps) for x, y in zip(a, b)) and len(a) == len(b)
    return abs(a - b) < eps


def rows_from(m3, pos):
    """Operandi world rows from a column-vector 3x3 and a position."""
    return [[m3[0][k], m3[1][k], m3[2][k], 0.0] for k in range(3)] + [list(pos) + [1.0]]


def rot_y(deg):
    a = math.radians(deg)
    return [[math.cos(a), 0, math.sin(a)], [0, 1, 0], [-math.sin(a), 0, math.cos(a)]]


def camera_frame(frame, m3, pos, fov_h=39.5978, focus=5.0, f_stop=4.0):
    return {"frame": frame, "world": rows_from(m3, pos), "visible": True,
            "camera": {"projection": "perspective", "width": 1920, "height": 1080,
                       "focal_length_mm": 50.0, "film_width_mm": 36.0,
                       "film_height_mm": 24.0, "film_fit": "horizontal",
                       "fov_h": fov_h, "fov_v": 20.0, "lens_shift": [0, 0],
                       "focus_distance": focus, "f_stop": f_stop, "dof": True}}


IDENT = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]

# 1. XYZ angles come back to the same rotation, for random rotations.
random.seed(4)
for _ in range(500):
    e = [random.uniform(-180, 180), random.uniform(-89, 89), random.uniform(-180, 180)]
    r = aejsx.rotation_from_euler(e)
    back = aejsx.rotation_from_euler(aejsx.euler_xyz(r))
    assert close(r, back, 1e-9), (e, aejsx.euler_xyz(r))
# Gimbal lock still gives the same rotation.
r = aejsx.rotation_from_euler([30, 90, 10])
assert close(r, aejsx.rotation_from_euler(aejsx.euler_xyz(r)), 1e-9)

# 2. A camera 5 m in front of the origin looking at it: in After Effects it
# is 500 px toward the viewer (-Z) looking down +Z, unturned.
sample = {"fps": 24, "start": 0, "end": 0, "step": 1,
          "render": {"width": 1920, "height": 1080}, "render_camera": 7,
          "items": [{"id": 7, "name": "Cam", "kind": "camera", "parent": None,
                     "frames": [camera_frame(0, IDENT, [0, 0, 5])]}]}
cam = aejsx.layers(sample, aejsx.Options())[0]
assert cam["kind"] == "camera"
# (The comp's centre is added in After Effects, for root layers.)
assert close(cam["tracks"]["position"][0], [0, 0, -500]), cam
assert close(cam["tracks"]["rotation"][0], [0, 0, 0]), cam
# 50 mm on 36 mm film over 1920 px: Zoom = 1920 * 50 / 36.
assert close(cam["tracks"]["zoom"][0], 1920 * 50 / 36.0, 0.05), cam["tracks"]["zoom"]
assert close(cam["tracks"]["focus"][0], 500)
# Up in Operandi is up on screen: +Y becomes -Y.
loc = aejsx.layers({**sample, "items": [{"id": 1, "name": "N", "kind": "groupLocator",
                    "parent": None, "frames": [{"frame": 0, "world": rows_from(IDENT, [1, 2, 3])}]}]},
                   aejsx.Options(scale=10, centre=False))[0]
assert loc["kind"] == "null"
assert close(loc["tracks"]["position"][0], [10, -20, -30])
assert close(loc["tracks"]["scale"][0], [100, 100, 100])

# 3. The rotation After Effects gets is C M C, for any turn.
for _ in range(100):
    e = [random.uniform(-180, 180) for _ in range(3)]
    m = aejsx.rotation_from_euler(e)   # any rotation, used as Operandi's
    one = {**sample, "items": [{"id": 1, "name": "N", "kind": "locator", "parent": None,
                                "frames": [{"frame": 0, "world": rows_from(m, [0, 0, 0])}]}]}
    got = aejsx.layers(one, aejsx.Options())[0]["tracks"]["rotation"][0]
    assert close(aejsx.rotation_from_euler(got), aejsx.to_ae_matrix(m), 1e-9)

# 4. Turning round and round stays continuous (no jump back to 0).
frames = [{"frame": f, "world": rows_from(rot_y(f * 30.0), [0, 0, 0])} for f in range(30)]
spin = {**sample, "end": 29, "items": [{"id": 1, "name": "Spin", "kind": "locator",
                                         "parent": None, "frames": frames}]}
rot = aejsx.layers(spin, aejsx.Options())[0]["tracks"]["rotation"]
for a, b in zip(rot, rot[1:]):
    assert sum((b[k] - a[k]) ** 2 for k in range(3)) ** 0.5 < 31.0, (a, b)

# A mirrored locator keeps a true rotation and a negative X scale.
mirror = [[-1, 0, 0], [0, 1, 0], [0, 0, 1]]
one = {**sample, "items": [{"id": 1, "name": "M", "kind": "locator", "parent": None,
                            "frames": [{"frame": 0, "world": rows_from(mirror, [0, 0, 0])}]}]}
m = aejsx.layers(one, aejsx.Options())[0]["tracks"]
assert close(m["scale"][0], [-100, 100, 100]) and close(m["rotation"][0], [0, 0, 0]), m

# 5. A bad scale is refused.
try:
    aejsx.Options(scale=0)
    raise AssertionError("scale 0 accepted")
except ValueError:
    pass

# 6. Hierarchy: a child keeps its world when After Effects composes it
# with its parent (parent world x local), the parent scaled and turned.
par_m = [[2 * v for v in row] for row in aejsx.rotation_from_euler([10, 20, 30])]
child_m = aejsx.rotation_from_euler([-40, 5, 70])
tree = {**sample, "items": [
    {"id": 1, "name": "Parent", "kind": "groupLocator", "parent": None,
     "frames": [{"frame": 0, "world": rows_from(par_m, [1, 2, 3])}]},
    {"id": 2, "name": "Child", "kind": "groupLocator", "parent": 1,
     "frames": [{"frame": 0, "world": rows_from(child_m, [-1, 0.5, 2])}]},
    {"id": 3, "name": "Cam", "kind": "camera", "parent": 2,
     "frames": [camera_frame(0, rot_y(30), [0, 0, 4])]},
]}
got = {l["name"]: l for l in aejsx.layers(tree, aejsx.Options())}
assert got["Child"]["parent"] == 1 and got["Cam"]["parent"] == 2 and got["Parent"]["parent"] is None


def ae_world(layer, n=0):
    """What After Effects makes of a layer: T R S (anchor 0), through its
    parents."""
    t = layer["tracks"]
    r = aejsx.rotation_from_euler(t["rotation"][n])
    sc = [v / 100.0 for v in t["scale"][n]] if layer["kind"] == "null" else [1, 1, 1]
    lin = [[r[i][k] * sc[k] for k in range(3)] for i in range(3)]
    pos = t["position"][n]
    if layer["parent"] is None:
        return lin, pos
    plin, ppos = ae_world(by_id[layer["parent"]], n)
    return aejsx._mul(plin, lin), [ppos[i] + sum(plin[i][k] * pos[k] for k in range(3)) for i in range(3)]


by_id = {l["id"]: l for l in got.values()}
flat = {l["name"]: l for l in aejsx.layers(tree, aejsx.Options(hierarchy=False))}
for name in ("Child", "Cam"):
    lin, pos = ae_world(got[name])
    r = aejsx.rotation_from_euler(flat[name]["tracks"]["rotation"][0])
    sc = [v / 100.0 for v in flat[name]["tracks"]["scale"][0]] if name != "Cam" else [1, 1, 1]
    want = [[r[i][k] * sc[k] for k in range(3)] for i in range(3)]
    assert close(lin, want, 1e-6), (name, lin, want)
    assert close(pos, flat[name]["tracks"]["position"][0], 1e-6), name
# With parents given (the nearest exported ancestor), they win.
got = aejsx.layers(tree, aejsx.Options(), parents={1: None, 2: None, 3: 1})
assert [l["parent"] for l in got] == [None, None, 1]

# 7. Lights: intensity per unit (3 = 100 %), a hidden light dark, colour
# keyed; the spot's feather is its soft band over the half cone.
lamp = {**sample, "end": 1, "items": [{"id": 9, "name": "Key", "kind": "light", "parent": None, "frames": [
    {"frame": f, "world": rows_from(IDENT, [0, 3, 0]), "visible": f == 0,
     "light": {"kind": "spot", "intensity": 3.0 * (f + 1), "color": [1, .5, f], "shadows": True,
               "cone_angle": 40.0, "soft_edge": 10.0, "radius": 0.1}} for f in range(2)]}]}
L = aejsx.layers(lamp, aejsx.Options())[0]
assert close(L["tracks"]["intensity"], [100.0, 0.0], 1e-3), L["tracks"]["intensity"]
assert close(L["tracks"]["color"][1], [1, .5, 1])
assert close(L["light"]["feather"], 50.0) and close(L["light"]["cone"], 40.0)

# 8. The script in After Effects' place (Node.js): a new comp, then the
# same export into it again (updates, no copies), then into an open comp
# of another size.
anim = {"fps": 25, "start": 10, "end": 14, "step": 1,
        "render": {"width": 1280, "height": 720}, "render_camera": 7,
        "items": [
            {"id": 3, "name": "Null A", "kind": "groupLocator", "parent": None,
             "frames": [{"frame": f, "world": rows_from(IDENT, [f * 0.1, 0, 0])}
                        for f in range(10, 15)]},
            {"id": 4, "name": "Null B", "kind": "locator", "parent": 3,
             "frames": [{"frame": f, "world": rows_from(IDENT, [f * 0.1, 1, 0])}
                        for f in range(10, 15)]},
            {"id": 7, "name": "Cam", "kind": "camera", "parent": None,
             "frames": [dict(camera_frame(f, rot_y(f), [0, 1, 5]))
                        for f in range(10, 15)]},
            {"id": 9, "name": "Key", "kind": "light", "parent": None,
             "frames": [{"frame": f, "world": rows_from(IDENT, [0, 3, 0]),
                         "light": {"kind": "spot", "intensity": 3.0, "color": [1, .5, .25],
                                   "shadows": True, "cone_angle": 40.0, "soft_edge": 10.0,
                                   "radius": 0.1}} for f in range(10, 15)]},
        ]}
for n, f in enumerate(anim["items"][2]["frames"]):
    f["camera"] = dict(f["camera"], lens_shift=[0.1 * n, -0.05])
text, notes = aejsx.build(anim, aejsx.Options(comp="Shot 1", into="name"), source="group AE_Export")
assert notes == [] and text.startswith("// Made by Operandi") and "Shot 1" in text

node = shutil.which("node")
if node:
    folder = tempfile.mkdtemp()

    def write(name, body):
        path = os.path.join(folder, name)
        with open(path, "w") as f:
            f.write(body)
        return path

    def ae(*args):
        out = subprocess.run([node, os.path.join(HERE, "fake_ae.js")] + list(args),
                             capture_output=True, text=True)
        assert out.returncode == 0, out.stderr + out.stdout
        return json.loads(out.stdout)

    first = write("a.jsx", text)
    one = ae(first)
    assert len(one) == 1
    c = one[0]
    assert (c["name"], c["width"], c["height"], c["fps"]) == ("Shot 1", 1280, 720, 25)
    assert close(c["duration"], 5 / 25) and close(c["start"], 10 / 25)
    order = [(l["kind"], l["name"]) for l in c["layers"]]
    assert order[0] == ("camera", "Cam") and order[1] == ("solid", "Operandi Lens Shift"), order
    lay = {l["name"]: l for l in c["layers"]}
    T = "ADBE Transform Group"
    assert lay["Null B"]["parent"] == "Null A" and lay["Null A"]["parent"] is None
    # Null B sits 1 m up from Null A all along: one value, no keys.
    assert close(lay["Null B"][T]["ADBE Position"], [0, -100, 0]), lay["Null B"][T]
    pa = lay["Null A"][T]["ADBE Position"]["keys"]
    assert close(pa[4][0], 4 / 25) and close(pa[4][1], [640 + 140, 360, 0])
    assert lay["Null A"][T]["ADBE Anchor Point"] == [0, 0, 0] and lay["Null A"]["threeD"]
    assert lay["Cam"]["autoOrient"] == "NO_AUTO_ORIENT"
    zoom = lay["Cam"]["ADBE Camera Options Group"]["ADBE Camera Zoom"]
    assert abs(zoom - 1280 * 50 / 36) < 0.2, zoom
    assert lay["Key"]["lightType"] == "SPOT"
    lo = lay["Key"]["ADBE Light Options Group"]
    assert close(lo["ADBE Light Intensity"], 100.0, 1e-3) and close(lo["ADBE Light Cone Feather 2"], 50)
    shift = lay["Operandi Lens Shift"]
    assert shift["adjustment"]
    sk = shift["ADBE Effect Parade"]["ADBE Geometry2"]["ADBE Geometry2-0002"]["keys"]
    assert close(sk[0][1], [640, 360 - 0.05 * 720]) and close(sk[2][1], [640 - 0.2 * 1280, 324])

    # Again into the same comp: the same layers, updated; an item left out
    # loses its layer, the lens shift goes when there is none.
    anim2 = json.loads(json.dumps(anim))
    anim2["items"] = [i for i in anim2["items"] if i["id"] != 4]
    for f in anim2["items"][1]["frames"]:
        f["camera"]["lens_shift"] = [0, 0]
    second = write("b.jsx", aejsx.build(anim2, aejsx.Options(comp="Shot 1", into="name"))[0])
    two = ae(first, second)
    assert len(two) == 1, [c["name"] for c in two]
    names = sorted(l["name"] for l in two[0]["layers"])
    assert names == ["Cam", "Key", "Null A"], names

    # Into an open comp of another size and start: centred there, the
    # field of view kept (zoom scaled), keys at the frames' own times.
    third = write("c.jsx", aejsx.build(anim2, aejsx.Options(into="active"))[0])
    three = ae("--comp", "Plate,1920,1080,25,0", third)
    c = three[0]
    lay = {l["name"]: l for l in c["layers"]}
    pa = lay["Null A"][T]["ADBE Position"]["keys"]
    assert close(pa[0][0], 10 / 25) and close(pa[0][1], [960 + 100, 540, 0]), pa[0]
    zoom = lay["Cam"]["ADBE Camera Options Group"]["ADBE Camera Zoom"]
    assert abs(zoom - 1920 * 50 / 36) < 0.3, zoom
    # into active with no comp open is refused with a message.
    out = subprocess.run([node, os.path.join(HERE, "fake_ae.js"), third], capture_output=True, text=True)
    assert out.returncode != 0 and "Open the comp" in out.stderr, out.stderr
    print("fake After Effects: new comp, update, open comp all as expected")
else:
    print("Node.js not found: the script wasn't run against the stand-in")

print("aejsx: all checks passed")
