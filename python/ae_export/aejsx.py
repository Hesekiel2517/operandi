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
    centre (else at its top-left corner). comp: the comp's name.
    into: "new" (a new comp), "active" (the comp open in After Effects)
    or "name" (the project's comp called comp:, else a new one).
    hierarchy: parent layers as the items are parented in Operandi
    (between exported items), else everything baked in world space.
    light_percent: After Effects intensity (%) per unit of Operandi's
    light intensity (default: Operandi's default light, 3, is 100 %)."""

    INTO = ("new", "active", "name")

    def __init__(self, scale=100.0, centre=True, comp="Operandi", into="new",
                 hierarchy=True, light_percent=100.0 / 3.0):
        self.scale = float(scale)
        if not self.scale > 0:
            raise ValueError("scale must be more than 0 pixels per metre")
        self.centre = bool(centre)
        self.comp = str(comp) or "Operandi"
        self.into = str(into)
        if self.into not in self.INTO:
            raise ValueError("into is new, active or name")
        self.hierarchy = bool(hierarchy)
        self.light_percent = float(light_percent)
        if not self.light_percent >= 0:
            raise ValueError("light_percent can't be negative")


def zoom_of(camera, comp_width):
    """After Effects' Zoom (pixels) for the horizontal field of view the
    picture gets after Film Fit, over the comp's width."""
    half = math.radians(camera["fov_h"]) / 2.0
    return (comp_width / 2.0) / max(math.tan(half), 1e-9)


AE_LIGHT = {"directional": "PARALLEL", "spot": "SPOT", "point": "POINT",
            "area": "POINT", "cylinder": "POINT", "photometric": "POINT",
            "portal": "POINT", "dome": "AMBIENT"}


# -- affine 4x4 as (3x3 linear part, translation) -----------------------------

def _inverse3(m):
    a, b, c = m[0]
    d, e, f = m[1]
    g, h, i = m[2]
    det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    if abs(det) < 1e-18:
        raise ValueError("a parent with a zero scale")
    inv = [[e * i - f * h, c * h - b * i, b * f - c * e],
           [f * g - d * i, a * i - c * g, c * d - a * f],
           [d * h - e * g, b * g - a * h, a * e - b * d]]
    return [[v / det for v in row] for row in inv]


def _apply(m, v):
    return [sum(m[r][k] * v[k] for k in range(3)) for r in range(3)]


def _local(parent, child):
    """child relative to parent, both (linear, translation)."""
    pin = _inverse3(parent[0])
    lin = _mul(pin, child[0])
    t = _apply(pin, [child[1][k] - parent[1][k] for k in range(3)])
    return lin, t


def kind_of(frame):
    if "camera" in frame:
        return "camera"
    if "light" in frame and frame["light"]["kind"] != "mesh":
        return "light"
    return "null"


def layers(sample, opts, parents=None):
    """One dict per item: kind (camera, light, null), name, After Effects
    parent (an exported item's id, or None) and tracks as lists over the
    sampled frames. Positions of layers without a parent are relative to
    the comp's origin (the JSX adds the comp's centre when asked).
    parents: item id -> its nearest exported ancestor's id (None for a
    root); without it the sample's own parent is used when exported."""
    width = int(sample["render"]["width"])
    items = [i for i in sample["items"] if i["frames"]]
    ids = {i["id"] for i in items}
    kinds = {i["id"]: kind_of(i["frames"][0]) for i in items}
    up = {}
    for i in items:
        p = parents.get(i["id"]) if parents is not None else i.get("parent")
        up[i["id"]] = p if opts.hierarchy and p in ids else None
    # Each layer's world in After Effects space, per frame. Cameras and
    # lights have no scale there, so theirs is left out.
    worlds = {}
    for i in items:
        w_list = []
        for f in i["frames"]:
            w = f["world"]
            m = to_ae_matrix(_mat3(w))
            p = to_ae_point(w[3][:3], opts.scale, [0.0, 0.0, 0.0])
            if kinds[i["id"]] != "null":
                m, _ = split_scale(m)
            w_list.append((m, p))
        worlds[i["id"]] = w_list
    out = []
    for i in items:
        frames, iid, kind = i["frames"], i["id"], kinds[i["id"]]
        tracks = {"position": [], "rotation": [], "scale": []}
        if kind == "camera":
            tracks.update({"zoom": [], "focus": [], "aperture": [], "shift": []})
        if kind == "light":
            tracks.update({"intensity": [], "color": []})
        prev = None
        parent = up[iid]
        for n, f in enumerate(frames):
            lin, pos = worlds[iid][n]
            if parent is not None:
                lin, pos = _local(worlds[parent][n], (lin, pos))
            rot, scl = split_scale(lin)
            e = continuous(euler_xyz(rot), prev)
            prev = e
            tracks["position"].append(pos)
            tracks["rotation"].append(e)
            tracks["scale"].append([v * 100.0 for v in scl])
            if kind == "camera":
                c = f["camera"]
                zoom = zoom_of(c, width)
                tracks["zoom"].append(zoom)
                tracks["focus"].append(c["focus_distance"] * opts.scale)
                tracks["aperture"].append(zoom / max(c["f_stop"], 1e-6))
                tracks["shift"].append(list(c.get("lens_shift") or [0.0, 0.0])[:2])
            if kind == "light":
                l = f["light"]
                lit = f.get("visible", True)
                tracks["intensity"].append(
                    max(0.0, l["intensity"]) * opts.light_percent if lit else 0.0)
                tracks["color"].append([max(0.0, min(1.0, v)) for v in l["color"][:3]])
        layer = {"kind": kind, "name": i["name"], "id": iid, "parent": parent,
                 "tracks": tracks}
        if kind == "camera":
            c = frames[0]["camera"]
            layer["dof"] = bool(c.get("dof"))
            if c.get("projection") != "perspective":
                layer["note"] = ("{} is {}; After Effects cameras are "
                                 "perspective only".format(i["name"], c.get("projection")))
            if not any(s[0] or s[1] for s in tracks["shift"]):
                del tracks["shift"]
        if kind == "light":
            l = frames[0]["light"]
            half = l["cone_angle"] / 2.0
            layer["light"] = {
                "type": AE_LIGHT.get(l["kind"], "POINT"),
                # Both are the full cone; Operandi's soft edge is the band
                # inside the edge, After Effects' feather a share of it.
                "cone": max(0.0, min(180.0, l["cone_angle"])),
                "feather": 0.0 if half <= 0 else max(0.0, min(100.0, 100.0 * l["soft_edge"] / half)),
                "shadows": bool(l.get("shadows")),
            }
            if layer["light"]["type"] == "AMBIENT":
                layer["parent"] = None
        out.append(layer)
    return out


def _round(v, places=6):
    if isinstance(v, list):
        return [_round(x, places) for x in v]
    r = round(float(v), places)
    return 0.0 if r == 0 else r


JSX_RUNTIME = r"""
function oprClear(prop) {
    while (prop.numKeys > 0) { prop.removeKey(prop.numKeys); }
}
function oprKey(prop, times, values) {
    oprClear(prop);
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
function oprMap(values, fn) {
    var out = [];
    for (var i = 0; i < values.length; i++) { out.push(fn(values[i])); }
    return out;
}
function oprTransform(layer, L, times, origin) {
    var t = layer.property("ADBE Transform Group");
    var pos = L.tracks.position;
    if (L.parent === null) {
        pos = oprMap(pos, function (p) { return [p[0] + origin[0], p[1] + origin[1], p[2] + origin[2]]; });
    }
    oprKey(t.property("ADBE Position"), times, pos);
    oprClear(t.property("ADBE Orientation"));
    t.property("ADBE Orientation").setValue([0, 0, 0]);
    oprKey(t.property("ADBE Rotate X"), times, oprColumn(L.tracks.rotation, 0));
    oprKey(t.property("ADBE Rotate Y"), times, oprColumn(L.tracks.rotation, 1));
    oprKey(t.property("ADBE Rotate Z"), times, oprColumn(L.tracks.rotation, 2));
}
function oprFindComp(D) {
    if (D.into === "active") {
        var a = app.project.activeItem;
        if (a instanceof CompItem) { return a; }
        throw new Error("Open the comp to export into first (into: active)");
    }
    if (D.into === "name") {
        for (var i = 1; i <= app.project.numItems; i++) {
            var it = app.project.item(i);
            if (it instanceof CompItem && it.name === D.comp) { return it; }
        }
    }
    return null;
}
function oprOld(comp) {
    var old = {};
    for (var i = 1; i <= comp.numLayers; i++) {
        var l = comp.layer(i);
        if (l.comment && l.comment.indexOf("operandi:") === 0) { old[l.comment] = l; }
    }
    return old;
}
function oprRun(D) {
    var comp = oprFindComp(D), fresh = false;
    if (comp === null) {
        comp = app.project.items.addComp(D.comp, D.width, D.height, 1.0, D.duration, D.fps);
        comp.displayStartTime = D.startTime;
        fresh = true;
    }
    // Keys at the frames' own times in the comp, whatever its start.
    var times = oprMap(D.times, function (t) { return t + D.startTime - comp.displayStartTime; });
    var origin = D.centre ? [comp.width / 2, comp.height / 2, 0] : [0, 0, 0];
    var zoomScale = comp.width / D.width;
    var old = fresh ? {} : oprOld(comp);
    var made = {}, n, L, layer, tag;
    // Make (or find again) every layer first, then parent, then key: a
    // parented layer's values are in its parent's space.
    for (n = D.layers.length - 1; n >= 0; n--) {
        L = D.layers[n];
        tag = "operandi:" + L.id + ":" + L.kind;
        layer = old[tag];
        if (layer) {
            delete old[tag];
            layer.parent = null;
        } else if (L.kind === "camera") {
            layer = comp.layers.addCamera(L.name, [comp.width / 2, comp.height / 2]);
        } else if (L.kind === "light") {
            layer = comp.layers.addLight(L.name, [comp.width / 2, comp.height / 2]);
        } else {
            layer = comp.layers.addNull(comp.duration);
            layer.threeDLayer = true;
            layer.property("ADBE Transform Group").property("ADBE Anchor Point").setValue([0, 0, 0]);
        }
        layer.name = L.name;
        layer.comment = tag;
        if (L.kind !== "null") { layer.autoOrient = AutoOrientType.NO_AUTO_ORIENT; }
        made[L.id] = layer;
    }
    for (n = 0; n < D.layers.length; n++) {
        L = D.layers[n];
        if (L.parent !== null && made[L.parent]) { made[L.id].setParentWithJump(made[L.parent]); }
    }
    for (n = 0; n < D.layers.length; n++) {
        L = D.layers[n];
        layer = made[L.id];
        if (L.kind === "camera") {
            oprTransform(layer, L, times, origin);
            var co = layer.property("ADBE Camera Options Group");
            oprKey(co.property("ADBE Camera Zoom"), times,
                oprMap(L.tracks.zoom, function (z) { return z * zoomScale; }));
            co.property("ADBE Camera Depth of Field").setValue(L.dof ? 1 : 0);
            if (L.dof) {
                oprKey(co.property("ADBE Camera Focus Distance"), times, L.tracks.focus);
                oprKey(co.property("ADBE Camera Aperture"), times,
                    oprMap(L.tracks.aperture, function (a) { return a * zoomScale; }));
            }
        } else if (L.kind === "light") {
            layer.lightType = LightType[L.light.type];
            if (L.light.type !== "AMBIENT") { oprTransform(layer, L, times, origin); }
            var lo = layer.property("ADBE Light Options Group");
            oprKey(lo.property("ADBE Light Intensity"), times, L.tracks.intensity);
            oprKey(lo.property("ADBE Light Color"), times, L.tracks.color);
            if (L.light.type === "SPOT") {
                lo.property("ADBE Light Cone Angle").setValue(L.light.cone);
                lo.property("ADBE Light Cone Feather 2").setValue(L.light.feather);
            }
            if (L.light.type !== "AMBIENT") {
                lo.property("ADBE Light Casts Shadows").setValue(L.light.shadows ? 1 : 0);
            }
        } else {
            oprTransform(layer, L, times, origin);
            oprKey(layer.property("ADBE Transform Group").property("ADBE Scale"), times, L.tracks.scale);
        }
    }
    // The render camera on top, and its lens shift as a 2D shift of
    // everything under it (exact for a shifted film).
    var shiftTag = "operandi:lensShift";
    var cam = D.camera !== null ? made[D.camera] : null;
    var camL = null;
    for (n = 0; n < D.layers.length; n++) { if (D.layers[n].id === D.camera) { camL = D.layers[n]; } }
    var shifter = old[shiftTag] || null;
    delete old[shiftTag];
    if (camL && camL.tracks.shift) {
        if (!shifter) {
            shifter = comp.layers.addSolid([1, 1, 1], "Operandi Lens Shift", comp.width, comp.height, 1.0, comp.duration);
            shifter.adjustmentLayer = true;
            shifter.comment = shiftTag;
            shifter.property("ADBE Effect Parade").addProperty("ADBE Geometry2");
        }
        var fx = shifter.property("ADBE Effect Parade").property("ADBE Geometry2");
        oprKey(fx.property("ADBE Geometry2-0002"), times, oprMap(camL.tracks.shift, function (s) {
            return [comp.width / 2 - s[0] * comp.width, comp.height / 2 + s[1] * comp.height];
        }));
        shifter.moveToBeginning();
    } else if (shifter) {
        shifter.remove();
    }
    if (cam) { cam.moveToBeginning(); }
    // Layers an earlier export made for items no longer exported go.
    for (tag in old) { if (old.hasOwnProperty(tag)) { old[tag].remove(); } }
    comp.openInViewer();
    return comp;
}
"""


def build(sample, opts=None, source="", parents=None):
    """The .jsx text for an `operandi.scene.sample` answer, and notes."""
    opts = opts or Options()
    fps = float(sample["fps"])
    start, end, step = int(sample["start"]), int(sample["end"]), int(sample.get("step", 1))
    frames = list(range(start, end + 1, step))
    data = {
        "comp": opts.comp,
        "into": opts.into,
        "centre": opts.centre,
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
    for layer in layers(sample, opts, parents):
        if "note" in layer:
            notes.append(layer.pop("note"))
        layer["tracks"] = {k: _round(v) for k, v in layer["tracks"].items()}
        data["layers"].append(layer)
    if data["camera"] not in [l["id"] for l in data["layers"] if l["kind"] == "camera"]:
        cams = [l["id"] for l in data["layers"] if l["kind"] == "camera"]
        data["camera"] = cams[0] if len(cams) == 1 else None
    head = [
        "// Made by Operandi's After Effects Export kit{}.".format(
            " from " + source if source else ""),
        "// In After Effects: File > Scripts > Run Script File... and pick this file.",
        "// {} layers, frames {}-{} at {} fps, {} px per metre, into {} comp{}.".format(
            len(data["layers"]), start, end, fps, opts.scale,
            {"new": "a new", "active": "the open", "name": "the named"}[opts.into],
            "" if opts.into == "new" else " (running it again updates its layers)"),
    ]
    head += ["// Note: " + n for n in notes]
    body = "(function () {{\n{}\nvar D = {};\napp.beginUndoGroup(\"Operandi Import\");\n" \
           "try {{ oprRun(D); }} catch (e) {{ alert(\"Operandi import: \" + e.toString()); }}\n" \
           "app.endUndoGroup();\n}})();\n".format(
               JSX_RUNTIME.strip("\n"), json.dumps(data, separators=(",", ":")))
    return "\n".join(head) + "\n" + body, notes
