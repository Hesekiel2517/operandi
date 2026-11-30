"""The conversion and the script: python3 -I tests/test_aejsx.py

Checks the axes, rotations, lens and keys against hand-worked cases, and,
when Node.js is installed, runs the written .jsx against a stand-in of
After Effects' object model (tests/fake_ae.js) to check what it builds.

MIT, (c) 2026 Leonard Billeke. See LICENSE.
"""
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
assert close(cam["tracks"]["position"][0], [960, 540, -500]), cam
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

# 6. The script: keys on every frame, a still channel as one value, and
# what After Effects builds from it (with Node.js).
anim = {"fps": 25, "start": 10, "end": 14, "step": 1,
        "render": {"width": 1280, "height": 720}, "render_camera": 7,
        "items": [
            {"id": 3, "name": "Null A", "kind": "groupLocator", "parent": None,
             "frames": [{"frame": f, "world": rows_from(IDENT, [f * 0.1, 0, 0])}
                        for f in range(10, 15)]},
            {"id": 7, "name": "Cam", "kind": "camera", "parent": None,
             "frames": [camera_frame(f, rot_y(f), [0, 1, 5]) for f in range(10, 15)]},
            {"id": 9, "name": "Key", "kind": "light", "parent": None,
             "frames": [{"frame": f, "world": rows_from(IDENT, [0, 3, 0]),
                         "light": {"kind": "spot", "intensity": 1, "color": [1, .5, .25],
                                   "shadows": True, "cone_angle": 40.0, "soft_edge": 10.0,
                                   "radius": 0.1}} for f in range(10, 15)]},
        ]}
text, notes = aejsx.build(anim, aejsx.Options(comp="Shot 1"), source="group AE_Export")
assert notes == []
assert text.startswith("// Made by Operandi")
assert "app.beginUndoGroup" in text and "Shot 1" in text

node = shutil.which("node")
if node:
    folder = tempfile.mkdtemp()
    jsx = os.path.join(folder, "scene.jsx")
    with open(jsx, "w") as f:
        f.write(text)
    out = subprocess.run([node, os.path.join(HERE, "fake_ae.js"), jsx],
                         capture_output=True, text=True)
    assert out.returncode == 0, out.stderr + out.stdout
    print(out.stdout.strip())
else:
    print("Node.js not found: the script wasn't run against the stand-in")

print("aejsx: all checks passed")
