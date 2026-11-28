#!/usr/bin/env python3
"""Helper program of the tri_import tutorial kit (helper protocol 1,
docs/kits/importers.md).

Operandi runs:  tri_to_ply.py import <input.tri> <output.ply>

A .tri file is plain text: one triangle per line, nine numbers (x y z of
each corner, in metres). Blank lines and lines starting with # are
skipped. The helper writes an ASCII PLY, which Operandi reads itself.
"""
import os
import sys


def fail(message):
    # The user sees the last stderr lines; make the last one the reason.
    print(message, file=sys.stderr)
    sys.exit(1)


def read_triangles(path):
    triangles = []
    with open(path, encoding="utf-8") as f:
        for number, line in enumerate(f, start=1):
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            words = line.split()
            if len(words) != 9:
                fail(f"line {number}: expected 9 numbers, found {len(words)}")
            try:
                values = [float(w) for w in words]
            except ValueError:
                fail(f"line {number}: not a number")
            triangles.append([values[0:3], values[3:6], values[6:9]])
    if not triangles:
        fail("the file has no triangles")
    return triangles


def write_ply(path, triangles):
    with open(path, "w", encoding="ascii") as f:
        f.write("ply\nformat ascii 1.0\n")
        f.write(f"element vertex {3 * len(triangles)}\n")
        f.write("property float x\nproperty float y\nproperty float z\n")
        f.write(f"element face {len(triangles)}\n")
        f.write("property list uchar int vertex_indices\nend_header\n")
        for corners in triangles:
            for x, y, z in corners:
                f.write(f"{x} {y} {z}\n")
        for i in range(len(triangles)):
            f.write(f"3 {3 * i} {3 * i + 1} {3 * i + 2}\n")


def main(argv):
    if os.environ.get("OPERANDI_KIT_PROTOCOL") != "1":
        fail("this helper speaks kit helper protocol 1; update the kit")
    if len(argv) != 4 or argv[1] != "import":
        fail("usage: tri_to_ply.py import <input> <output>")
    triangles = read_triangles(argv[2])
    write_ply(argv[3], triangles)
    # Lines starting "note:" are shown to the user with the import.
    print(f"note: Read {len(triangles)} triangles")


if __name__ == "__main__":
    main(sys.argv)
