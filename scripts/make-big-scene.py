#!/usr/bin/env python3
"""Write repeatable synthetic .usda scenes for viewport performance tests.

    scripts/make-big-scene.py [medium|big|huge|all] [--out DIR]

Plain Python, no extra modules. The same seed always writes the same file.
Output goes outside the repo (default
~/Developer/Operandi-Content/test-scenes/synthetic/); never commit scenes.

  medium  1,000 separate meshes, each its own geometry, ~2M polygons.
  big     10,000 meshes, ~20M polygons. 200 distinct shapes, each object a
          plain (not instanceable) reference to one, so it imports as
          10,000 ordinary items.
  huge    100,000 objects, ~150M polygons drawn, mostly instances: 50,000
          from PointInstancers and 50,000 instanceable references, plus 500
          ordinary meshes.

Every shape is a lumpy torus of quads (no poles, closed), placed on a grid
with a random turn and size.
"""
import argparse
import math
import os
import random
import sys

SEED = 20261128


def torus(rings, segs, rng):
    """Points, face counts and indices of a lumpy rings x segs quad torus."""
    big, small = 1.0, 0.35
    # A few random bumps so shapes differ.
    bumps = [(rng.uniform(0, math.tau), rng.uniform(0, math.tau),
              rng.uniform(0.02, 0.12), rng.randint(1, 5)) for _ in range(4)]
    pts = []
    for i in range(rings):
        u = math.tau * i / rings
        for j in range(segs):
            v = math.tau * j / segs
            r = small
            for pu, pv, amp, k in bumps:
                r += amp * small * math.sin(k * u + pu) * math.cos(k * v + pv)
            x = (big + r * math.cos(v)) * math.cos(u)
            z = (big + r * math.cos(v)) * math.sin(u)
            y = r * math.sin(v)
            pts.append("(%.4f, %.4f, %.4f)" % (x, y, z))
    idx = []
    for i in range(rings):
        i1 = (i + 1) % rings
        for j in range(segs):
            j1 = (j + 1) % segs
            idx.extend((i * segs + j, i * segs + j1, i1 * segs + j1, i1 * segs + j))
    return pts, rings * segs, idx


def mesh_body(rings, segs, rng, indent):
    pts, faces, idx = torus(rings, segs, rng)
    pad = " " * indent
    return (
        f"{pad}int[] faceVertexCounts = [{', '.join(['4'] * faces)}]\n"
        f"{pad}int[] faceVertexIndices = [{', '.join(map(str, idx))}]\n"
        f"{pad}point3f[] points = [{', '.join(pts)}]\n"
        f'{pad}uniform token subdivisionScheme = "none"\n'
        f"{pad}float3[] extent = [(-1.5, -0.5, -1.5), (1.5, 0.5, 1.5)]\n"
    ), faces


def header(out, note):
    out.write('#usda 1.0\n(\n    defaultPrim = "World"\n    metersPerUnit = 1\n'
              '    upAxis = "Y"\n    doc = "%s"\n)\n\n' % note)


def xform_ops(rng, x, z, pad):
    turn = rng.uniform(0, 360)
    s = rng.uniform(0.6, 1.4)
    return (f"{pad}double3 xformOp:translate = ({x:.3f}, 0, {z:.3f})\n"
            f"{pad}float xformOp:rotateY = {turn:.2f}\n"
            f"{pad}float3 xformOp:scale = ({s:.3f}, {s:.3f}, {s:.3f})\n"
            f'{pad}uniform token[] xformOpOrder = ["xformOp:translate", "xformOp:rotateY", "xformOp:scale"]\n')


def grid(n, spacing=4.0):
    side = math.ceil(math.sqrt(n))
    for k in range(n):
        yield (k % side - side / 2) * spacing, (k // side - side / 2) * spacing


def write_medium(path):
    rng = random.Random(SEED)
    total = 0
    with open(path, "w") as out:
        header(out, "Operandi synthetic medium: 1,000 unique meshes")
        out.write('def Xform "World"\n{\n')
        for k, (x, z) in enumerate(grid(1000)):
            body, faces = mesh_body(40, 50, rng, 8)
            total += faces
            out.write(f'    def Mesh "Obj_{k:05d}"\n    {{\n')
            out.write(xform_ops(rng, x, z, " " * 8))
            out.write(body)
            out.write("    }\n")
        out.write("}\n")
    return 1000, total


def write_prototypes(out, count, rings, segs, rng, instanceable=False, parent="Protos"):
    """Defines prototype meshes under /<parent> (inactive in the draw: class)."""
    out.write(f'class "{parent}"\n{{\n')
    faces = []
    for p in range(count):
        body, f = mesh_body(rings, segs, rng, 8)
        faces.append(f)
        out.write(f'    def Mesh "Shape_{p:03d}"\n    {{\n{body}    }}\n')
    out.write("}\n\n")
    return faces


def write_big(path):
    rng = random.Random(SEED + 1)
    total = 0
    with open(path, "w") as out:
        header(out, "Operandi synthetic big: 10,000 meshes from 200 shapes")
        faces = write_prototypes(out, 200, 40, 50, rng)
        out.write('def Xform "World"\n{\n')
        for k, (x, z) in enumerate(grid(10000)):
            p = rng.randrange(200)
            total += faces[p]
            out.write(f'    def "Obj_{k:05d}" (\n        prepend references = </Protos/Shape_{p:03d}>\n    )\n    {{\n')
            out.write(xform_ops(rng, x, z, " " * 8))
            out.write("    }\n")
        out.write("}\n")
    return 10000, total


def write_huge(path):
    rng = random.Random(SEED + 2)
    total = 0
    n_pi, n_ref, n_plain = 50_000, 50_000, 500
    with open(path, "w") as out:
        header(out, "Operandi synthetic huge: 100k instances (PointInstancer + instanceable refs)")
        # 20 shapes of 1,500 quads for instancing.
        faces = write_prototypes(out, 20, 30, 50, rng)
        out.write('def Xform "World"\n{\n')
        # PointInstancers: 10 of 5,000 instances.
        side = math.ceil(math.sqrt(n_pi + n_ref))
        k = 0
        for g in range(10):
            out.write(f'    def PointInstancer "Scatter_{g:02d}"\n    {{\n')
            out.write("        rel prototypes = [" + ", ".join(
                f"</World/Scatter_{g:02d}/Prototypes/P{p:02d}>" for p in range(20)) + "]\n")
            ids, pos, ori, scl = [], [], [], []
            for _ in range(n_pi // 10):
                p = rng.randrange(20)
                ids.append(str(p))
                total += faces[p]
                x = (k % side - side / 2) * 4.0
                z = (k // side - side / 2) * 4.0
                k += 1
                pos.append(f"({x:.2f}, 0, {z:.2f})")
                a = rng.uniform(0, math.pi)
                ori.append(f"({math.cos(a):.4f}, 0, {math.sin(a):.4f}, 0)")
                s = rng.uniform(0.6, 1.4)
                scl.append(f"({s:.3f}, {s:.3f}, {s:.3f})")
            out.write(f"        int[] protoIndices = [{', '.join(ids)}]\n")
            out.write(f"        point3f[] positions = [{', '.join(pos)}]\n")
            out.write(f"        quath[] orientations = [{', '.join(ori)}]\n")
            out.write(f"        float3[] scales = [{', '.join(scl)}]\n")
            out.write('        def Scope "Prototypes"\n        {\n')
            for p in range(20):
                out.write(f'            def "P{p:02d}" (\n                prepend references = </Protos/Shape_{p:03d}>\n            )\n            {{\n            }}\n')
            out.write("        }\n    }\n")
        # Instanceable references.
        out.write('    def Xform "Instanced"\n    {\n')
        for _ in range(n_ref):
            p = rng.randrange(20)
            total += faces[p]
            x = (k % side - side / 2) * 4.0
            z = (k // side - side / 2) * 4.0
            out.write(f'        def "Inst_{k:06d}" (\n            instanceable = true\n'
                      f'            prepend references = </Protos/Shape_{p:03d}>\n        )\n        {{\n')
            out.write(xform_ops(rng, x, z, " " * 12))
            out.write("        }\n")
            k += 1
        out.write("    }\n")
        # A few ordinary meshes.
        out.write('    def Xform "Plain"\n    {\n')
        for j in range(n_plain):
            body, f = mesh_body(30, 50, rng, 12)
            total += f
            out.write(f'        def Mesh "Plain_{j:04d}"\n        {{\n')
            out.write(xform_ops(rng, (j % 25) * 4.0, -side * 2.0 - 8 - (j // 25) * 4.0, " " * 12))
            out.write(body)
            out.write("        }\n")
        out.write("    }\n}\n")
    return n_pi + n_ref + n_plain, total


SCENES = {"medium": write_medium, "big": write_big, "huge": write_huge}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("which", nargs="?", default="all", choices=[*SCENES, "all"])
    ap.add_argument("--out", default=os.path.expanduser(
        "~/Developer/Operandi-Content/test-scenes/synthetic"))
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)
    for name in SCENES if args.which == "all" else [args.which]:
        path = os.path.join(args.out, f"synthetic-{name}.usda")
        objects, polys = SCENES[name](path)
        print(f"{path}: {objects:,} objects, {polys:,} polygons drawn, "
              f"{os.path.getsize(path) / 1e6:.0f} MB", file=sys.stderr)


if __name__ == "__main__":
    main()
