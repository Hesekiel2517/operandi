"""The panel and the settings stay one: python3 -I tests/test_panel.py.

A stand-in `operandi` module plays the app's panel table."""
import json
import os
import sys
import tempfile
import types

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "python"))

panel = {}
fake = types.ModuleType("operandi")


class CommandError(Exception):
    pass


fake.CommandError = CommandError
fake.put_items = lambda *a, **k: []
fake.panel_set = lambda p, k, v: panel.__setitem__(k, v)
fake.panel_get = lambda p, key=None: dict(panel) if key is None else panel[key]
sys.modules["operandi"] = fake

import plasticity_link as kit  # noqa: E402

folder = tempfile.mkdtemp()
with open(os.path.join(folder, "plasticity_settings.json"), "w") as f:
    json.dump({"import_mode": "fast", "hard_edge_angle": 40.0}, f)
kit.start(types.SimpleNamespace(id="plasticity_link", folder=folder))

# The saved settings show in the panel, choices as indices.
assert panel["import_mode"] == 1, panel
assert panel["hard_edge_angle"] == 40.0
assert panel["preset"] == 1

# What the person sets in the panel is kept before a command runs.
panel["import_mode"] = 2
panel["preset"] = 3
panel["only_visible"] = True
kit.options()
saved = json.load(open(os.path.join(folder, "plasticity_settings.json")))
assert saved["import_mode"] == "preview", saved
assert saved["preset"] == "ultra"
assert saved["only_visible"] is True
assert (saved["tolerance"], saved["angle"]) == kit.scene.PRESETS["ultra"]

# The option command shows its change in the panel.
kit.option("facets", "tri")
assert panel["facets"] == 2
kit.option("facet_shape", "1")
assert kit._settings["facet_shape"] == "convex"

# A value the settings refuse is refused, and nothing is kept.
panel["unit_scale"] = -1.0
try:
    kit.options()
    refused = False
except CommandError:
    refused = True
assert refused
assert kit._settings["unit_scale"] == 1.0
print("ok")
