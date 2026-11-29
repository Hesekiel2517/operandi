# plasticity_link for Operandi: talking to Plasticity's connection server.
#
# The messages are the same as in the Modo bridge's core/client.py (and
# the Plasticity Blender add-on's protocol). Here a session is short:
# connect, ask, wait for the answer, close. The script runs on Operandi's
# Python thread, so plain asyncio.run is fine; nothing here touches the
# operandi module.
#
# MIT, (c) 2026 Leonard Billeke. See LICENSE.

import asyncio
import struct

from . import codec
from .codec import FacetShapeType, MessageType
from .libs.websockets import client as ws_client

MAX_SIZE = 2 ** 32 - 1
DEFAULT_SERVER = "localhost:8980"


class PlasticityError(Exception):
    """Plasticity refused, or the connection failed. The message says
    what to do."""


def _padded(text):
    b = text.encode("utf-8")
    return struct.pack("<I", len(b)) + b + b"\x00" * ((4 - len(b) % 4) % 4)


def _header(message_type, message_id):
    return struct.pack("<II", message_type.value, message_id)


def _decode_transaction(view, offset):
    filename, offset = codec.read_string(view, offset)
    version, offset = codec.read_u32(view, offset)
    num_messages, offset = codec.read_u32(view, offset)
    out = {"filename": filename, "version": version,
           "delete": [], "add": [], "update": []}
    for _ in range(num_messages):
        length, offset = codec.read_u32(view, offset)
        item = view[offset:offset + length]
        offset += length
        kind = MessageType(int.from_bytes(item[0:4], "little"))
        if kind == MessageType.DELETE_1:
            n, o = codec.read_u32(item, 4)
            ids, _ = codec.read_i32_array(item, o, n)
            out["delete"].extend(ids.tolist())
        elif kind == MessageType.ADD_1:
            out["add"].extend(codec.decode_objects(item, 4))
        elif kind == MessageType.UPDATE_1:
            out["update"].extend(codec.decode_objects(item, 4))
    return out


def refacet_message(message_id, filename, ids, opts):
    """REFACET_SOME_1 for `ids` with opts' settings (scene.Options)."""
    v = opts.refacet_values()
    shape = {"cut": FacetShapeType.CUT, "convex": FacetShapeType.CONVEX,
             "any": FacetShapeType.ANY}[v["shape"]]
    msg = _header(MessageType.REFACET_SOME_1, message_id)
    msg += _padded(filename)
    msg += struct.pack("<I", len(ids))
    msg += struct.pack("<{}I".format(len(ids)), *ids)
    msg += struct.pack("<I", 1)                                  # relative to bbox
    msg += struct.pack("<ff", v["chord"], v["chord_angle"])      # curve chord
    msg += struct.pack("<ff", v["surface"], v["surface_angle"])  # surface plane
    msg += struct.pack("<I", 1)                                  # match topology
    msg += struct.pack("<I", v["max_sides"])
    msg += struct.pack("<ffff", v["plane_angle"], v["min_width"],
                       v["max_width"], v["chord_max"])
    msg += struct.pack("<I", shape.value)
    return msg


def subscribe_some_message(message_id, filename, ids):
    """SUBSCRIBE_SOME_1: live updates for `ids` only."""
    msg = _header(MessageType.SUBSCRIBE_SOME_1, message_id)
    msg += _padded(filename)
    msg += struct.pack("<I", len(ids))
    msg += struct.pack("<{}I".format(len(ids)), *ids)
    return msg


class Session:
    """One connection to Plasticity, used with `with Session(server) as s`."""

    def __init__(self, server=DEFAULT_SERVER, timeout=600.0):
        self.server = server
        self.timeout = timeout
        self.loop = asyncio.new_event_loop()
        # websockets' legacy client takes the thread's current loop
        asyncio.set_event_loop(self.loop)
        self.ws = None
        self.message_id = 0
        self.supported = set()
        self.filename = None

    # -- lifecycle ---------------------------------------------------

    def __enter__(self):
        try:
            self.ws = self._run(ws_client.connect(
                "ws://" + self.server, max_size=MAX_SIZE, open_timeout=5))
        except (OSError, asyncio.TimeoutError) as e:
            self.loop.close()
            asyncio.set_event_loop(None)
            raise PlasticityError(
                "Can't reach Plasticity at {} ({}). In Plasticity, choose "
                "File > Run connection server.".format(self.server, e))
        self._send(_header(MessageType.HANDSHAKE_1, self._next_id()))
        view, offset = self._wait_for(MessageType.HANDSHAKE_1)
        _, offset = codec.read_u32(view, offset)
        n, offset = codec.read_u32(view, offset)
        for _ in range(n):
            t, offset = codec.read_u32(view, offset)
            self.supported.add(t)
        return self

    def __exit__(self, *exc):
        try:
            if self.ws is not None:
                self._run(self.ws.close())
        finally:
            self.loop.close()
            asyncio.set_event_loop(None)
        return False

    def supports(self, message_type):
        return message_type.value in self.supported

    # -- requests ----------------------------------------------------

    def list(self, only_visible=False):
        """Every object (or the visible ones) of the open Plasticity file:
        {"filename", "version", "add": [object, ...]}."""
        kind = MessageType.LIST_VISIBLE_1 if only_visible \
            else MessageType.LIST_ALL_1
        self._send(_header(kind, self._next_id()))
        view, offset = self._wait_for(kind, MessageType.LIST_ALL_1,
                                      MessageType.LIST_VISIBLE_1)
        _, offset = codec.read_u32(view, offset)
        code, offset = codec.read_u32(view, offset)
        if code != 200:
            raise PlasticityError(
                "Plasticity answered the list with code {}. Is a file "
                "open there?".format(code))
        out = _decode_transaction(view, offset)
        self.filename = out["filename"]
        return out

    def refacet(self, filename, ids, opts):
        """Facets ids again with opts' settings (scene.Options). Returns
        the decoded items: per-loop "faces", "positions", "indices", ..."""
        if not ids:
            return []
        msg = refacet_message(self._next_id(), filename, ids, opts)
        self._send(msg)
        view, offset = self._wait_for(MessageType.REFACET_SOME_1)
        _, offset = codec.read_u32(view, offset)
        code, offset = codec.read_u32(view, offset)
        if code != 200:
            raise PlasticityError(
                "Plasticity refused to refacet (code {}). Refresh again "
                "and retry.".format(code))
        _, offset = codec.read_string(view, offset)
        _, offset = codec.read_u32(view, offset)
        n, offset = codec.read_u32(view, offset)
        items = []
        for _ in range(n):
            item, offset = codec.decode_refacet_item(view, offset)
            items.append(item)
        return items

    def put(self, filename, items):
        """Sends meshes to Plasticity (PUT_SOME). items: dicts with
        key, name, existing_stable_id, options, positions (flat), indices,
        sizes. Returns {key: stable_id}."""
        msg = _header(MessageType.PUT_SOME_1, self._next_id())
        msg += _padded(filename)
        msg += struct.pack("<I", 0)  # no groups
        msg += struct.pack("<I", len(items))
        for it in items:
            msg += _padded(it["key"]) + _padded(it["name"]) + _padded("")
            msg += struct.pack("<I", it.get("existing_stable_id", 0))
            msg += struct.pack("<Q", it.get("options", 0))
            pos = it["positions"]
            msg += struct.pack("<I", len(pos) // 3)
            msg += struct.pack("<{}f".format(len(pos)), *pos)
            idx, sizes = it["indices"], it["sizes"]
            msg += struct.pack("<II", len(sizes), len(idx))
            msg += struct.pack("<{}I".format(len(idx)), *idx)
            msg += struct.pack("<{}I".format(len(sizes)), *sizes)
        self._send(msg)
        view, offset = self._wait_for(MessageType.PUT_SOME_1)
        _, offset = codec.read_u32(view, offset)
        code, offset = codec.read_u32(view, offset)
        n, offset = codec.read_u32(view, offset)
        for _ in range(n):
            _, offset = codec.read_string(view, offset)
            _, offset = codec.read_u32(view, offset)
        n, offset = codec.read_u32(view, offset)
        result = {}
        for _ in range(n):
            key, offset = codec.read_string(view, offset)
            stable_id, offset = codec.read_u32(view, offset)
            _, offset = codec.read_u32(view, offset)
            result[key] = stable_id
        if code != 200:
            raise PlasticityError(
                "Plasticity refused the push (code {}).".format(code))
        return result

    # -- plumbing ----------------------------------------------------

    def _next_id(self):
        self.message_id += 1
        return self.message_id

    def _run(self, coro):
        return self.loop.run_until_complete(
            asyncio.wait_for(coro, self.timeout))

    def _send(self, data):
        self._run(self.ws.send(data))

    def _wait_for(self, *kinds):
        """Reads messages until one of kinds arrives; others (a live
        transaction, NEW_VERSION ...) are skipped. Returns (view, offset
        after the type)."""
        wanted = {k.value for k in kinds}
        while True:
            try:
                data = self._run(self.ws.recv())
            except asyncio.TimeoutError:
                raise PlasticityError(
                    "Plasticity didn't answer within {:.0f} s.".format(
                        self.timeout))
            except Exception as e:
                raise PlasticityError(
                    "The connection to Plasticity closed ({}).".format(e))
            if isinstance(data, str):
                continue
            view = memoryview(data)
            kind = int.from_bytes(view[0:4], "little")
            if kind in wanted:
                return view, 4
