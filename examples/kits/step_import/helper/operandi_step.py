"""STEP import helper for Operandi (kit API 1, helper protocol 1).

    step-helper import <input.step> <output.usda>

Runs qk_cad's pipeline on a STEP file and writes a USD stage Operandi reads:

    step0  parse the STEP text, assembly tree, find repeated parts (dedup)
    step0  write one small STEP file per unique part (prototype)
    step1  load each prototype with OpenCascade, zero it on its frame
    step2  mesh it (lod0: chord tolerance + angle), optionally as a
           Catmull-Clark cage with creases on the CAD's hard edges
    usda   write the hierarchy; repeated parts are instanceable references
           to one prototype, so Operandi makes them Mesh Instances

Settings come from settings.toml in the kit folder (OPERANDI_KIT_DIR);
without it qk_cad's defaults apply. Notes for the user are printed as
`note:` lines; errors go to stderr with a non-zero exit (docs/KITS.md).
Temporary files go next to the output file only (the folder Operandi
gives the helper and deletes afterwards).
"""

from __future__ import annotations

import math
import os
import sys
import time
from pathlib import Path
from typing import Dict, List, Optional

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "qk_cad"))
sys.path.insert(0, str(HERE))

PROTOCOL = "1"

#: qk_cad's defaults (index.cfg of qk_cad 1.66.6), used for every key
#: settings.toml doesn't set.
DEFAULTS: Dict[str, object] = {
    "tolerance_mm": 0.05,      # qk_mesh_tolerance: chord deviation of lod0
    "angle_deg": 11.5,         # qk_mesh_angle: angle between normals
    "subd": False,             # qk_mesh_polys = subd
    "polys": "triangles",      # qk_mesh_polys when subd is off
    "dedup_tolerance": 0.05,   # step0_tolerance (mm)
    "proto_frame": "assembly",  # step0_proto_frame
    "split_solids": False,     # step0_split_solids
    "subd_edges": "crease",    # qk_mesh_subd_edges: crease | support | support2
    "subd_width": 0.2,         # qk_mesh_subd_width (mm, support edges)
    "subd_cage": 2.0,          # qk_mesh_subd_cage
    "planes": "balanced",      # qk_mesh_planes
    "uvs": "metric",           # qk_mesh_uvs: metric | packed | off
    "jobs": 0,                 # step0_jobs: 0 = cores - 1, 1 = one process
    "reserve_gb": 2.0,         # memory kept free by step0's guard
}

POLYS = ("triangles", "quads", "ngons", "subd")


class HelperError(Exception):
    """A message for the user; the helper exits with it on stderr."""


# ------------------------------------------------------------------ settings

def load_settings(kit_dir: Optional[str]) -> Dict[str, object]:
    """DEFAULTS, overridden by `settings.toml` in the kit folder."""
    settings = dict(DEFAULTS)
    if not kit_dir:
        return settings
    path = Path(kit_dir) / "settings.toml"
    if not path.is_file():
        return settings
    import tomllib
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as exc:
        raise HelperError("settings.toml can't be read: %s" % exc)
    data = data.get("step_import", data)
    for key, value in data.items():
        if key not in DEFAULTS:
            raise HelperError("settings.toml: unknown setting %r (known: %s)"
                              % (key, ", ".join(sorted(DEFAULTS))))
        want = type(DEFAULTS[key])
        if want is float and isinstance(value, int) and not isinstance(value, bool):
            value = float(value)
        if not isinstance(value, want) or (want is int and isinstance(value, bool)):
            raise HelperError("settings.toml: %s must be a %s, not %r"
                              % (key, want.__name__, value))
        settings[key] = value
    if settings["polys"] not in POLYS:
        raise HelperError("settings.toml: polys must be one of %s" % ", ".join(POLYS))
    for key in ("tolerance_mm", "angle_deg", "dedup_tolerance", "subd_cage"):
        if not float(settings[key]) > 0:
            raise HelperError("settings.toml: %s must be above 0" % key)
    return settings


def polys_of(settings: Dict[str, object]) -> str:
    return "subd" if settings["subd"] else str(settings["polys"])


def configure(settings: Dict[str, object]) -> None:
    """Module switches of step2, as qk_cad's step2.cli._configure sets
    them (both directions, every run)."""
    from step2 import ebene, floater, grid, subd, symmetrie, uv
    grid.TRIM = grid.PATCH = grid.CLIP = True
    symmetrie.AN = True
    ebene.stufe_setzen(str(settings["planes"]))
    edges = str(settings["subd_edges"])
    subd.KANTEN = "stuetz" if edges in ("support", "support2") else "crease"
    subd.STUETZ_STUFEN = 2 if edges == "support2" else 1
    subd.STUETZ_MM = max(float(settings["subd_width"]), 1e-4)
    subd.NETZ_FAKTOR = max(1.0, float(settings["subd_cage"]))
    uv.modus_setzen(str(settings["uvs"]))
    uv.PARTS = True
    floater.MAX_MM = 0.0
    floater.GRAVUR_MM = 0.0


# ------------------------------------------------------------------ meshing

def mesh_prototype(source: str, frame: Optional[Dict], settings: Dict[str, object]
                   ) -> Dict[str, object]:
    """Loads one prototype's STEP file, zeroes it on `frame` and meshes it.

    Returns points (mm), polygons (lists of point indices from 0), per
    corner normals and UVs where the mesher made them, crease edges
    (point pairs from 0), the scheme, a check summary and the seconds per
    stage (load, mesh, subd)."""
    from step1 import frame as frame_mod
    from step2 import obj
    from step2.pipeline_occ import load_shape
    t0 = time.perf_counter()
    shape = load_shape(source)
    if frame:
        shape = frame_mod.apply(shape, frame_mod.canonical_matrix(frame))
    t1 = time.perf_counter()
    polys = polys_of(settings)
    deflection = float(settings["tolerance_mm"])
    angle = math.radians(float(settings["angle_deg"]))
    # obj._netz_einzeln in two steps, so the cage's time is its own.
    points, normals, faces, stats = obj._mesh_checked(
        shape, deflection, angle, 1.0, "Z", polys, True, True)
    t2 = time.perf_counter()
    creases: List = []
    corners: List = []
    sinfo = None
    if obj.is_subd(polys) and faces:
        points, faces, creases, corners, sinfo = obj._subd(
            points, faces, stats, 1.0, normals, shape=shape, up="Z")
    t3 = time.perf_counter()

    welded = obj._is_welded(faces)
    polygons = [[(c[0] - 1) if welded else c for c in f] for f in faces]
    corner_normals = None
    if welded and normals and polys != "subd":
        corner_normals = [[normals[c[1] - 1] for c in f] for f in faces]
    elif not welded and normals and polys != "subd":
        corner_normals = [[normals[c] for c in f] for f in faces]
    uvs = None
    uv_values, poly_uv = stats.get("uv"), stats.get("poly_uv")
    if uv_values is not None and poly_uv is not None and len(poly_uv) == len(polygons) \
            and all(len(a) == len(b) for a, b in zip(poly_uv, polygons)):
        uvs = (uv_values, poly_uv)
    return {
        "points": [tuple(map(float, p)) for p in points],
        "polygons": polygons,
        "normals": corner_normals,
        "uvs": uvs,
        "creases": [tuple(e) for e in creases],
        "corners": list(corners),
        "scheme": "catmullClark" if polys == "subd" else "none",
        "welded": welded,
        "fitted": bool(sinfo and sinfo.get("fitted", True)) if sinfo is not None else None,
        "open_edges": int(stats.get("open_edges") or 0),
        "problems": obj._problems(stats),
        "seconds": {"load": t1 - t0, "mesh": t2 - t1, "subd": t3 - t2},
    }


def _mesh_task(task):
    """One prototype in a worker process (settings travel with the task)."""
    configure(task["settings"])
    try:
        return task["index"], mesh_prototype(task["source"], task["frame"],
                                             task["settings"]), None
    except Exception as exc:                     # reported, the rest goes on
        return task["index"], None, "%s: %s" % (type(exc).__name__, exc)


def mesh_all(tasks: List[Dict], jobs: int) -> Dict[int, tuple]:
    """Meshes the prototypes, in `jobs` processes (0: cores - 1)."""
    if jobs <= 0:
        jobs = max(1, (os.cpu_count() or 2) - 1)
    jobs = min(jobs, len(tasks)) if tasks else 1
    results: Dict[int, tuple] = {}
    if jobs <= 1:
        for task in tasks:
            index, mesh, error = _mesh_task(task)
            results[index] = (mesh, error)
        return results
    import multiprocessing as mp
    from concurrent.futures import ProcessPoolExecutor
    # Big parts first, so one long part doesn't run alone at the end.
    order = sorted(tasks, key=lambda t: -t["weight"])
    try:
        pool = ProcessPoolExecutor(max_workers=jobs, mp_context=mp.get_context("spawn"))
    except (OSError, NotImplementedError):
        # No process pool here (a sandbox without semaphores): one process.
        return mesh_all(tasks, 1)
    with pool:
        for index, mesh, error in pool.map(_mesh_task, order):
            results[index] = (mesh, error)
    return results


# ------------------------------------------------------------------ pipeline

def run(input_path: str, output_path: str, settings: Dict[str, object]) -> Dict:
    """The whole import. Returns notes and the seconds per stage."""
    from step0 import guard
    from step0.pipeline import analyse
    from step0.split import split_prototypes
    import usda

    if not os.path.isfile(input_path):
        raise HelperError("No such file: %s" % input_path)
    configure(settings)
    timings: Dict[str, float] = {}
    work = Path(output_path).parent / "step_import_work"
    work.mkdir(parents=True, exist_ok=True)

    t0 = time.perf_counter()
    try:
        res = analyse(input_path,
                      tol_spectrum=float(settings["dedup_tolerance"]),
                      tol_confirm=float(settings["dedup_tolerance"]),
                      proto_frame=str(settings["proto_frame"]),
                      split_solids=bool(settings["split_solids"]),
                      memory_guard=True, reserve_gb=float(settings["reserve_gb"]),
                      verbose=False)
    except guard.MemoryGuardError as exc:
        raise HelperError(str(exc).splitlines()[0])
    except HelperError:
        raise
    except Exception as exc:
        raise HelperError("The STEP file can't be read: %s: %s"
                          % (type(exc).__name__, exc))
    t = res.timings
    timings["parse"] = t.get("parse", 0.0) + t.get("assembly", 0.0)
    timings["dedup"] = t.get("features", 0.0) + t.get("colours", 0.0) + t.get("dedup", 0.0)
    man = res.manifest
    if not man.prototypes:
        raise HelperError("The STEP file holds no solid geometry")

    t1 = time.perf_counter()
    try:
        split_prototypes(res.sf, res.assembly, res.groups, str(work / "prototypes"))
    finally:
        res.sf.close()                           # the STEP text is done with
    timings["split"] = time.perf_counter() - t1

    tasks = []
    for proto in man.prototypes:
        if not proto.get("include", True):
            continue
        source = work / "prototypes" / ("proto_%04d" % proto["index"]) / "part.stp"
        if not source.is_file():
            continue
        tasks.append({"index": proto["index"], "source": str(source),
                      "frame": proto.get("frame"), "settings": settings,
                      "weight": int(proto.get("faces") or 0)})
    t2 = time.perf_counter()
    meshes = mesh_all(tasks, int(settings["jobs"]))
    wall = time.perf_counter() - t2
    for stage in ("load", "mesh", "subd"):
        timings[stage] = sum(m["seconds"][stage] for m, _e in meshes.values() if m)
    timings["mesh_wall"] = wall

    notes: List[str] = []
    failed = [(i, e) for i, (m, e) in meshes.items() if m is None]
    for index, error in failed[:3]:
        name = next((p["name"] for p in man.prototypes if p["index"] == index), index)
        notes.append("part %s could not be meshed (%s)" % (name, error[:120]))
    if len(failed) > 3:
        notes.append("%d more parts could not be meshed" % (len(failed) - 3))
    good = {i: m for i, (m, _e) in meshes.items() if m is not None}
    if not good:
        raise HelperError("None of the %d parts could be meshed" % len(meshes))

    t3 = time.perf_counter()
    written = usda.write_stage(output_path, man, good,
                               root_name=Path(input_path).stem)
    timings["usd"] = time.perf_counter() - t3
    timings["total"] = time.perf_counter() - t0

    subd = polys_of(settings) == "subd"
    notes.insert(0, "%d parts, %d unique (%d placed as instances)%s"
                 % (written["placed"], len(good), written["instanced"],
                    ", Catmull-Clark with %d creases" % written["creases"] if subd else ""))
    open_edges = sum(m["open_edges"] for m in good.values())
    if open_edges:
        notes.append("%d open edges in the meshed parts" % open_edges)
    for w in man.warnings[:3]:
        notes.append("STEP: " + w.splitlines()[0][:200])
    return {"notes": notes, "timings": timings, "written": written,
            "manifest": man, "meshes": good}


def main(argv: List[str]) -> int:
    if len(argv) != 4 or argv[1] != "import":
        print("usage: step-helper import <input.step> <output.usda>", file=sys.stderr)
        return 2
    protocol = os.environ.get("OPERANDI_KIT_PROTOCOL")
    if protocol != PROTOCOL:
        print("This helper speaks kit helper protocol %s, Operandi asked for %s"
              % (PROTOCOL, protocol or "none"), file=sys.stderr)
        return 2
    try:
        settings = load_settings(os.environ.get("OPERANDI_KIT_DIR"))
        result = run(argv[2], argv[3], settings)
    except HelperError as exc:
        print(str(exc), file=sys.stderr)
        return 1
    except Exception as exc:                     # last line says what broke
        import traceback
        traceback.print_exc()
        print("STEP import failed: %s: %s" % (type(exc).__name__, exc), file=sys.stderr)
        return 1
    for line in result["notes"]:
        print("note: " + line)
    t = result["timings"]
    print("note: seconds: " + ", ".join(
        "%s %.2f" % (k, t[k]) for k in ("parse", "dedup", "split", "load", "mesh",
                                        "subd", "usd", "total") if k in t))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
