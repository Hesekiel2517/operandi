"""Settings for the Plasticity scripts: these defaults, overridden by
plasticity_settings.json next to the scripts (same keys)."""
import json
import os

from .wire import DEFAULT_SERVER

DEFAULTS = {
    "server": DEFAULT_SERVER,
    "only_visible": False,   # list only what is visible in Plasticity
    "unit_scale": 1.0,
    "z_up_to_y_up": False,
    "facets": "ngon",        # ngon | quad | tri
    "tolerance": 0.01,
    "angle": 0.35,
    "materials": True,       # Plasticity_Mat_<id> material tags
}


def load(folder):
    s = dict(DEFAULTS)
    path = os.path.join(folder, "plasticity_settings.json")
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            given = json.load(f)
        unknown = sorted(set(given) - set(DEFAULTS))
        if unknown:
            raise ValueError("Unknown settings in {}: {}".format(
                path, ", ".join(unknown)))
        s.update(given)
    return s
