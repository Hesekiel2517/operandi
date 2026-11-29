"""A stand-in for Plasticity's connection server, for tests: answers the
handshake, LIST_ALL/LIST_VISIBLE (a group with two cubes, one hidden),
REFACET_SOME (the cube as six quads), PUT_SOME, and after SUBSCRIBE_ALL
one live edit (Base renamed and moved, the cap deleted).

    python3 tests/fake_plasticity.py [port]       (default 8980)
"""
import asyncio
import os
import struct
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                "..", "python"))
from plink.libs.websockets.legacy import server as ws_server  # noqa: E402

FILENAME = "/tmp/Bracket.plasticity"

# cube corners; Plasticity sends per-face duplicates (4 per face)
C = [(-1, -1, -1), (1, -1, -1), (1, 1, -1), (-1, 1, -1),
     (-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)]
QUADS = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (2, 3, 7, 6),
         (1, 2, 6, 5), (0, 4, 7, 3)]


def pad(text):
    b = text.encode()
    return struct.pack("<I", len(b)) + b + b"\0" * ((4 - len(b) % 4) % 4)


def cube_buffers(offset_x):
    pos, tris, loops, faces = [], [], [], []
    for f, q in enumerate(QUADS):
        base = len(pos) // 3
        for v in q:
            x, y, z = C[v]
            pos += [x + offset_x, y, z]
        tris += [base, base + 1, base + 2, base, base + 2, base + 3]
        loops += [base, base + 1, base + 2, base + 3]
        faces += [f] * 4
    return pos, tris, loops, faces


def solid(pid, parent, name, flags, material, offset_x):
    pos, tris, _, _ = cube_buffers(offset_x)
    b = struct.pack("<IIIiiI", 0, pid, 1, parent, material, flags)
    b += pad(name)
    b += struct.pack("<I", len(pos) // 3) + struct.pack(
        "<{}f".format(len(pos)), *pos)
    b += struct.pack("<I", len(tris) // 3) + struct.pack(
        "<{}i".format(len(tris)), *tris)
    normals = [0.0] * len(pos)
    b += struct.pack("<I", len(normals) // 3) + struct.pack(
        "<{}f".format(len(normals)), *normals)
    groups = [v for i in range(6) for v in (i * 6, 6)]
    b += struct.pack("<I", len(groups)) + struct.pack(
        "<{}i".format(len(groups)), *groups)
    ids = list(range(6))
    b += struct.pack("<I", len(ids)) + struct.pack("<{}i".format(len(ids)),
                                                  *ids)
    return b


def group(pid, parent, name):
    return struct.pack("<IIIiiI", 5, pid, 1, parent, -1, 2) + pad(name)


def listing(kind, message_id):
    objs = [group(10, 0, "Bracket parts"),
            solid(11, 10, "Base", 2, 3, 0.0),
            solid(12, 10, "Hidden cap", 1, 4, 3.0)]
    add = struct.pack("<II", 1, len(objs)) + b"".join(objs)
    b = struct.pack("<III", kind, message_id, 200) + pad(FILENAME)
    b += struct.pack("<II", 7, 1) + struct.pack("<I", len(add)) + add
    return b


def live_update():
    """What Plasticity sends after an edit: Base renamed, the cap deleted."""
    upd = struct.pack("<II", 2, 1) + solid(11, 10, "Base edited", 2, 3, 0.5)
    dele = struct.pack("<III", 3, 1, 12)
    b = struct.pack("<I", 0) + pad(FILENAME) + struct.pack("<II", 8, 2)
    for part in (upd, dele):
        b += struct.pack("<I", len(part)) + part
    return b


def refacet(message_id, ids):
    b = struct.pack("<III", 26, message_id, 200) + pad(FILENAME)
    b += struct.pack("<II", 7, len(ids))
    for pid in ids:
        pos, _, loops, faces = cube_buffers(0.0 if pid == 11 else 3.0)
        b += struct.pack("<II", pid, 2)
        for arr, fmt in ((faces, "i"), (pos, "f"), (loops, "i"),
                         ([0.0] * len(pos), "f"),
                         ([v for i in range(6) for v in (i * 4, 4)], "i"),
                         ([0], "i")):
            b += struct.pack("<I", len(arr)) + struct.pack(
                "<{}{}".format(len(arr), fmt), *arr)
    return b


PUSHED = []


async def serve(ws, path=None):
    async for msg in ws:
        kind, mid = struct.unpack_from("<II", msg, 0)
        if kind == 100:
            sup = [0, 1, 2, 3, 20, 22, 23, 26, 31]
            await ws.send(struct.pack("<III", 100, mid, len(sup)) +
                          struct.pack("<{}I".format(len(sup)), *sup))
        elif kind in (20, 22):
            await ws.send(listing(kind, mid))
        elif kind == 23:  # subscribe: one edit follows
            await asyncio.sleep(0.2)
            await ws.send(live_update())
        elif kind == 26:
            off = 8
            n = struct.unpack_from("<I", msg, off)[0]
            off += 4 + n + (4 - n % 4) % 4
            count = struct.unpack_from("<I", msg, off)[0]
            ids = struct.unpack_from("<{}I".format(count), msg, off + 4)
            await ws.send(refacet(mid, list(ids)))
        elif kind == 31:
            PUSHED.append(len(msg))
            # one item, key read back from the message
            off = 8
            n = struct.unpack_from("<I", msg, off)[0]
            off += 4 + n + (4 - n % 4) % 4 + 4  # filename, 0 groups
            off += 4  # item count
            n = struct.unpack_from("<I", msg, off)[0]
            key = msg[off + 4:off + 4 + n].decode()
            await ws.send(struct.pack("<III", 31, mid, 200) +
                          struct.pack("<I", 0) + struct.pack("<I", 1) +
                          pad(key) + struct.pack("<II", 99, 1))


async def main(port):
    async with ws_server.serve(serve, "127.0.0.1", port, max_size=2 ** 32 - 1):
        print("fake Plasticity on", port, flush=True)
        await asyncio.Future()


if __name__ == "__main__":
    asyncio.run(main(int(sys.argv[1]) if len(sys.argv) > 1 else 8980))
