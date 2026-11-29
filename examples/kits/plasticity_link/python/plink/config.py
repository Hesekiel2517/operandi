"""Settings for Plasticity Link: these defaults, overridden by
plasticity_settings.json in the kit folder (same keys). The kit's
`option` command (and its panel) writes that file."""
import json
import os

from .wire import DEFAULT_SERVER

DEFAULTS = {
    "server": DEFAULT_SERVER,
    # Import
    "only_visible": False,      # list only what is visible in Plasticity
    "auto_refresh": False,      # refresh when Plasticity saves (never pushes)
    "import_mode": "full",      # full | fast | preview
    "unit_scale": 1.0,
    "z_up_to_y_up": True,
    "hard_edges": True,         # weld + hard edges
    "hard_edge_angle": 25.0,    # degrees, between CAD faces
    "materials": True,          # Plasticity_Mat_<id> material tags
    "center_pivots": False,     # item centre at its geometry's centre
    "instances": False,         # copies of a part as Mesh Instances
    # Refacet
    "facets": "ngon",           # ngon | quad | tri
    "preset": "standard",       # draft | standard | fine | ultra
    "tolerance": 0.005,
    "angle": 0.35,
    "facet_shape": "cut",       # cut | convex | any
    "advanced": False,
    "edge_tolerance": 0.005,
    "edge_angle": 0.35,
    "surface_tolerance": 0.005,
    "surface_angle": 0.35,
    "min_width": 0.0,
    "max_width": 0.0,
    # Bake pairs: the low-poly's facet chord tolerance and angle
    "lp_tolerance": 0.02,
    "lp_angle": 0.6,
    # Auto UV: only CAD borders sharper than this (degrees) are seams
    "uv_seam_angle": 45.0,
}

FILE = "plasticity_settings.json"


def load(folder):
    s = dict(DEFAULTS)
    path = os.path.join(folder, FILE)
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            given = json.load(f)
        unknown = sorted(set(given) - set(DEFAULTS))
        if unknown:
            raise ValueError("Unknown settings in {}: {}".format(
                path, ", ".join(unknown)))
        s.update(given)
    return s


def parse(key, text):
    """A setting's value from text, typed like its default."""
    if key not in DEFAULTS:
        raise KeyError("No setting {!r}; the settings are {}".format(
            key, ", ".join(sorted(DEFAULTS))))
    d = DEFAULTS[key]
    if isinstance(d, bool):
        low = str(text).strip().lower()
        if low in ("1", "true", "on", "yes"):
            return True
        if low in ("0", "false", "off", "no"):
            return False
        raise ValueError("{} is true or false".format(key))
    if isinstance(d, float):
        return float(text)
    return str(text)


def save(folder, settings):
    """Writes the settings that differ from the defaults."""
    changed = {k: v for k, v in settings.items() if DEFAULTS.get(k) != v}
    path = os.path.join(folder, FILE)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(changed, f, indent=2, sort_keys=True)
