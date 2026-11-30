"""After Effects export: Operandi's sampled items as an ExtendScript (.jsx)
that After Effects runs (File > Scripts > Run Script File...).

Pure Python, no Operandi import, so it can be tested anywhere: `build()`
takes the answer of `operandi.scene.sample` and returns the script text.

Spaces. Operandi is Y up, metres, a camera looking down its -Z with +Y up.
After Effects is X right, Y down, Z into the screen, in pixels, and a
camera or light with no rotation looks down +Z with -Y up. Turning half a
turn about X maps one onto the other (C = diag(1, -1, -1)), so a world
matrix M becomes C M C and a point p becomes C p, times the scale (pixels
per metre), plus the comp's centre so Operandi's origin lands in the
middle of the comp.

Rotations. After Effects turns a 3D layer by Orientation, then by X, Y
and Z Rotation, the layer's own points by Z first: R = Rx Ry Rz (column
vectors). The kit leaves Orientation at 0 and keys X/Y/Z Rotation, kept
continuous from frame to frame (no 359 -> 0 jumps).

MIT, (c) 2026 Leonard Billeke. See LICENSE.
"""
import json
import math

# -- small matrix helpers (3x3 as lists of rows) -----------------------------


def _mat3(world_rows):
    """The 3x3 rotation-and-scale part of a world matrix given as Operandi
    rows (row k = item axis k), as a column-vector matrix: column k is
    axis k."""
    ax = [world_rows[k][:3] for k in range(3)]
    return [[ax[c][r] for c in range(3)] for r in range(3)]


def _mul(a, b):
    return [[sum(a[r][k] * b[k][c] for k in range(3)) for c in range(3)]
            for r in range(3)]


_C = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]]


def to_ae_matrix(m):
    """Operandi column-vector 3x3 -> After Effects space (C M C)."""
    return _mul(_mul(_C, m), _C)


def to_ae_point(p, scale, centre):
    return [p[0] * scale + centre[0], -p[1] * scale + centre[1],
            -p[2] * scale + centre[2]]


def split_scale(m):
    """(rotation, scale): column lengths as the scale, a mirrored matrix
    flips X so the rotation stays a rotation."""
    s = [math.sqrt(sum(m[r][c] ** 2 for r in range(3))) for c in range(3)]
    s = [v if v > 1e-12 else 1e-12 for v in s]
    r = [[m[i][c] / s[c] for c in range(3)] for i in range(3)]
    det = (r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
           - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
           + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]))
    if det < 0:
        s[0] = -s[0]
        for i in range(3):
            r[i][0] = -r[i][0]
    return r, s


def euler_xyz(r):
    """Degrees (x, y, z) with R = Rx(x) Ry(y) Rz(z)."""
    sy = max(-1.0, min(1.0, r[0][2]))
    y = math.asin(sy)
    if abs(sy) < 0.9999999:
        x = math.atan2(-r[1][2], r[2][2])
        z = math.atan2(-r[0][1], r[0][0])
    else:  # gimbal lock: put it all in X
        x = math.atan2(r[2][1], r[1][1])
        z = 0.0
    return [math.degrees(x), math.degrees(y), math.degrees(z)]


def rotation_from_euler(e):
    """R = Rx Ry Rz from degrees, for checks."""
    x, y, z = (math.radians(v) for v in e)
    rx = [[1, 0, 0], [0, math.cos(x), -math.sin(x)], [0, math.sin(x), math.cos(x)]]
    ry = [[math.cos(y), 0, math.sin(y)], [0, 1, 0], [-math.sin(y), 0, math.cos(y)]]
    rz = [[math.cos(z), -math.sin(z), 0], [math.sin(z), math.cos(z), 0], [0, 0, 1]]
    return _mul(_mul(rx, ry), rz)


def _near(angle, previous):
    """angle plus whole turns, as close to previous as can be."""
    return angle + 360.0 * round((previous - angle) / 360.0)


def continuous(e, previous):
    """The XYZ angles for the same rotation closest to previous: both
    solutions (y and 180 - y), each moved by whole turns."""
    if previous is None:
        return e
    alt = [e[0] + 180.0, 180.0 - e[1], e[2] + 180.0]
    best = None
    for cand in (e, alt):
        c = [_near(cand[k], previous[k]) for k in range(3)]
        d = sum((c[k] - previous[k]) ** 2 for k in range(3))
        if best is None or d < best[0]:
            best = (d, c)
    return best[1]


# -- what goes to After Effects ----------------------------------------------

class Options:
    """scale: pixels per metre. centre: Operandi's origin at the comp's
    centre (else at its top-left corner). comp: the comp's name."""

    def __init__(self, scale=100.0, centre=True, comp="Operandi"):
        self.scale = float(scale)
        if not self.scale > 0:
            raise ValueError("scale must be more than 0 pixels per metre")
        self.centre = bool(centre)
        self.comp = str(comp) or "Operandi"


def zoom_of(camera, comp_width):
    """After Effects' Zoom (pixels) for the horizontal field of view the
    picture gets after Film Fit, over the comp's width."""
    half = math.radians(camera["fov_h"]) / 2.0
    return (comp_width / 2.0) / max(math.tan(half), 1e-9)


AE_LIGHT = {"directional": "PARALLEL", "spot": "SPOT", "point": "POINT",
            "area": "POINT", "cylinder": "POINT", "photometric": "POINT",
            "dome": "AMBIENT"}


def layers(sample, opts):
    """One dict per item: kind (camera, light, null), name and keyed
    tracks as lists over the sampled frames."""
    width = int(sample["render"]["width"])
    height = int(sample["render"]["height"])
    centre = [width / 2.0, height / 2.0, 0.0] if opts.centre else [0.0, 0.0, 0.0]
    out = []
    for item in sample["items"]:
        frames = item["frames"]
        if not frames:
            continue
        first = frames[0]
        kind = "camera" if "camera" in first else "light" if "light" in first else "null"
        if kind == "light" and first["light"]["kind"] == "mesh":
            kind = "null"   # nothing After Effects can light with
        tracks = {"position": [], "rotation": [], "scale": []}
        if kind == "camera":
            tracks.update({"zoom": [], "focus": [], "aperture": []})
        prev = None
        for f in frames:
            w = f["world"]
            m = to_ae_matrix(_mat3(w))
            rot, scl = split_scale(m)
            e = continuous(euler_xyz(rot), prev)
            prev = e
            tracks["position"].append(to_ae_point(w[3][:3], opts.scale, centre))
            tracks["rotation"].append(e)
            tracks["scale"].append([v * 100.0 for v in scl])
            if kind == "camera":
                c = f["camera"]
                zoom = zoom_of(c, width)
                tracks["zoom"].append(zoom)
                tracks["focus"].append(c["focus_distance"] * opts.scale)
                tracks["aperture"].append(zoom / max(c["f_stop"], 1e-6))
        layer = {"kind": kind, "name": item["name"], "id": item["id"],
                 "tracks": tracks}
        if kind == "camera":
            c = first["camera"]
            layer["dof"] = bool(c.get("dof"))
            if c.get("projection") != "perspective":
                layer["note"] = ("{} is {}; After Effects cameras are "
                                 "perspective only".format(item["name"], c.get("projection")))
        if kind == "light":
            l = first["light"]
            layer["light"] = {
                "type": AE_LIGHT.get(l["kind"], "POINT"),
                "color": [max(0.0, min(1.0, v)) for v in l["color"][:3]],
                "cone": max(0.0, min(180.0, l["cone_angle"])),
                "feather": 0.0 if l["cone_angle"] <= 0 else
                max(0.0, min(100.0, 100.0 * l["soft_edge"] / l["cone_angle"])),
                "shadows": bool(l.get("shadows")),
            }
        out.append(layer)
    return out


def _round(v, places=6):
    if isinstance(v, list):
        return [_round(x, places) for x in v]
    r = round(float(v), places)
    return 0.0 if r == 0 else r


def _constant(values):
    first = values[0]
    return all(v == first for v in values)


JSX_RUNTIME = r"""
function oprKey(prop, times, values) {
    var same = true;
    for (var i = 1; i < values.length; i++) {
        if (String(values[i]) !== String(values[0])) { same = false; break; }
    }
    if (same) { prop.setValue(values[0]); return; }
    prop.setValuesAtTimes(times, values);
}
function oprColumn(values, k) {
    var out = [];
    for (var i = 0; i < values.length; i++) { out.push(values[i][k]); }
    return out;
}
function oprTransform(layer, L, times) {
    var t = layer.property("ADBE Transform Group");
    oprKey(t.property("ADBE Position"), times, L.tracks.position);
    t.property("ADBE Orientation").setValue([0, 0, 0]);
    oprKey(t.property("ADBE Rotate X"), times, oprColumn(L.tracks.rotation, 0));
    oprKey(t.property("ADBE Rotate Y"), times, oprColumn(L.tracks.rotation, 1));
    oprKey(t.property("ADBE Rotate Z"), times, oprColumn(L.tracks.rotation, 2));
}
function oprRun(D) {
    var comp = app.project.items.addComp(D.comp, D.width, D.height, 1.0,
        D.duration, D.fps);
    comp.displayStartTime = D.startTime;
    var made = [];
    for (var n = D.layers.length - 1; n >= 0; n--) {
        var L = D.layers[n], layer;
        var centre = [D.width / 2, D.height / 2];
        if (L.kind === "camera") {
            layer = comp.layers.addCamera(L.name, centre);
            layer.autoOrient = AutoOrientType.NO_AUTO_ORIENT;
            oprTransform(layer, L, D.times);
            var co = layer.property("ADBE Camera Options Group");
            oprKey(co.property("ADBE Camera Zoom"), D.times, L.tracks.zoom);
            if (L.dof) {
                co.property("ADBE Camera Depth of Field").setValue(1);
                oprKey(co.property("ADBE Camera Focus Distance"), D.times, L.tracks.focus);
                oprKey(co.property("ADBE Camera Aperture"), D.times, L.tracks.aperture);
            }
        } else if (L.kind === "light") {
            layer = comp.layers.addLight(L.name, centre);
            layer.lightType = LightType[L.light.type];
            layer.autoOrient = AutoOrientType.NO_AUTO_ORIENT;
            if (L.light.type !== "AMBIENT") { oprTransform(layer, L, D.times); }
            var lo = layer.property("ADBE Light Options Group");
            lo.property("ADBE Light Color").setValue(L.light.color);
            if (L.light.type === "SPOT") {
                lo.property("ADBE Light Cone Angle").setValue(L.light.cone);
                lo.property("ADBE Light Cone Feather 2").setValue(L.light.feather);
            }
            if (L.light.type !== "AMBIENT") {
                lo.property("ADBE Light Casts Shadows").setValue(L.light.shadows ? 1 : 0);
            }
        } else {
            layer = comp.layers.addNull(D.duration);
            layer.name = L.name;
            layer.threeDLayer = true;
            oprTransform(layer, L, D.times);
            oprKey(layer.property("ADBE Transform Group").property("ADBE Scale"),
                D.times, L.tracks.scale);
        }
        made.push(layer);
    }
    if (D.camera !== null) {
        for (var k = 0; k < made.length; k++) {
            if (D.layers[D.layers.length - 1 - k].id === D.camera) { made[k].moveToBeginning(); }
        }
    }
    comp.openInViewer();
    return comp;
}
"""


def build(sample, opts=None, source=""):
    """The .jsx text for an `operandi.scene.sample` answer."""
    opts = opts or Options()
    fps = float(sample["fps"])
    start, end, step = int(sample["start"]), int(sample["end"]), int(sample.get("step", 1))
    frames = list(range(start, end + 1, step))
    data = {
        "comp": opts.comp,
        "width": int(sample["render"]["width"]),
        "height": int(sample["render"]["height"]),
        "fps": fps,
        "startTime": _round(start / fps),
        # One frame past the last, so the last key is inside the comp.
        "duration": _round(max(end - start + 1, 1) / fps),
        "times": [_round((f - start) / fps) for f in frames],
        "camera": sample.get("render_camera"),
        "layers": [],
    }
    notes = []
    for layer in layers(sample, opts):
        if "note" in layer:
            notes.append(layer.pop("note"))
        layer["tracks"] = {k: _round(v) for k, v in layer["tracks"].items()}
        data["layers"].append(layer)
    head = [
        "// Made by Operandi's After Effects Export kit{}.".format(
            " from " + source if source else ""),
        "// In After Effects: File > Scripts > Run Script File... and pick this file.",
        "// {} layers, frames {}-{} at {} fps, {} px per metre.".format(
            len(data["layers"]), start, end, fps, opts.scale),
    ]
    head += ["// Note: " + n for n in notes]
    body = "(function () {{\n{}\nvar D = {};\napp.beginUndoGroup(\"Operandi Import\");\n" \
           "try {{ oprRun(D); }} catch (e) {{ alert(\"Operandi import: \" + e.toString()); }}\n" \
           "app.endUndoGroup();\n}})();\n".format(
               JSX_RUNTIME.strip("\n"), json.dumps(data, separators=(",", ":")))
    return "\n".join(head) + "\n" + body, notes
