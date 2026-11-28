# plasticity_link for Operandi: the kit's lasting connection (kit API 2).
#
# Same design as the Modo bridge's core/client.py: a worker thread with
# its own asyncio loop holds the websocket and decodes what Plasticity
# sends; everything that touches the scene is handed to Operandi's turn
# with operandi.post(), so each update is its own undo step and the
# worker never calls Operandi itself.
#
# MIT, (c) 2026 Leonard Billeke. See LICENSE.

import asyncio
import struct
import threading
import traceback

import operandi

from . import codec, scene
from .codec import FacetShapeType, MessageType
from .libs.websockets import client as ws_client
from .wire import MAX_SIZE, _decode_transaction, _header, _padded


class Link:
    """One connection to Plasticity's server, owned by the kit."""

    def __init__(self, kit_id, opts):
        self.kit = kit_id
        self.opts = opts
        self.server = None
        self.loop = None
        self.thread = None
        self.ws = None
        self.connected = False
        self.live = False          # apply live transactions
        self.filename = None
        self.message_id = 0
        self.pending_refacet = {}  # filename -> material ids by pid
        # Called on Operandi's turn when the connection comes or goes
        # (the kit shows it on its panel's status line).
        self.on_change = None

    # -- lifecycle (Operandi's turn) ------------------------------------

    def connect(self, server):
        if self.connected:
            print("Plasticity: already connected to {}".format(self.server))
            return
        self.server = server
        self.loop = asyncio.new_event_loop()
        self.thread = threading.Thread(target=self._run, name="plasticity-link",
                                       daemon=True)
        self.thread.start()

    def disconnect(self):
        if self.loop is None:
            return
        if self.ws is not None:
            asyncio.run_coroutine_threadsafe(self.ws.close(), self.loop)
        self.live = False

    def send(self, data):
        if not self.connected:
            raise operandi.CommandError(
                "Not connected to Plasticity (Connect first)")
        asyncio.run_coroutine_threadsafe(self.ws.send(data),
                                         self.loop).result(10)

    def next_id(self):
        self.message_id += 1
        return self.message_id

    # -- requests --------------------------------------------------------

    def list(self, only_visible=False):
        kind = MessageType.LIST_VISIBLE_1 if only_visible \
            else MessageType.LIST_ALL_1
        self.send(_header(kind, self.next_id()))

    def subscribe(self, on):
        kind = MessageType.SUBSCRIBE_ALL_1 if on \
            else MessageType.UNSUBSCRIBE_ALL_1
        self.send(_header(kind, self.next_id()))
        self.live = on

    def refacet(self, filename, ids, materials=None):
        if not ids or self.opts.max_sides <= 3:
            return
        self.pending_refacet[filename] = dict(materials or {})
        o = self.opts
        msg = _header(MessageType.REFACET_SOME_1, self.next_id())
        msg += _padded(filename)
        msg += struct.pack("<I", len(ids))
        msg += struct.pack("<{}I".format(len(ids)), *ids)
        plane_angle = 0.7853981633974483 if o.max_sides > 4 else 0.0
        msg += struct.pack("<I", 1)
        msg += struct.pack("<ffff", o.tolerance, o.angle, o.tolerance, o.angle)
        msg += struct.pack("<II", 1, o.max_sides)
        msg += struct.pack("<ffff", plane_angle, 0.0, 0.0, 0.0)
        msg += struct.pack("<I", FacetShapeType.CUT.value)
        self.send(msg)

    def put(self, filename, items):
        msg = _header(MessageType.PUT_SOME_1, self.next_id())
        msg += _padded(filename) + struct.pack("<II", 0, len(items))
        for it in items:
            msg += _padded(it["key"]) + _padded(it["name"]) + _padded("")
            msg += struct.pack("<IQ", it["existing_stable_id"], it["options"])
            pos = it["positions"]
            msg += struct.pack("<I", len(pos) // 3)
            msg += struct.pack("<{}f".format(len(pos)), *pos)
            idx, sizes = it["indices"], it["sizes"]
            msg += struct.pack("<II", len(sizes), len(idx))
            msg += struct.pack("<{}I".format(len(idx)), *idx)
            msg += struct.pack("<{}I".format(len(sizes)), *sizes)
        self.send(msg)

    # -- the worker thread ----------------------------------------------

    def _post(self, fn, label):
        operandi.post(fn, label, kit=self.kit)

    def _changed(self):
        if self.on_change is not None:
            self._post(self.on_change, "Plasticity Status")

    def _run(self):
        asyncio.set_event_loop(self.loop)
        try:
            self.loop.run_until_complete(self._session())
        finally:
            self.loop.close()
            self.connected = False
            self.ws = None

    async def _session(self):
        try:
            async with ws_client.connect("ws://" + self.server,
                                         max_size=MAX_SIZE,
                                         open_timeout=5) as ws:
                self.ws = ws
                self.connected = True
                self.message_id = 0
                print("Plasticity: connected to {}".format(self.server))
                self._changed()
                await ws.send(_header(MessageType.HANDSHAKE_1, self.next_id()))
                async for message in ws:
                    if isinstance(message, str):
                        continue
                    try:
                        self._on_message(memoryview(message))
                    except Exception:
                        print("Plasticity: couldn't read a message:\n"
                              + traceback.format_exc())
        except Exception as e:
            print("Plasticity: can't reach {} ({}). In Plasticity, choose "
                  "File > Run connection server.".format(self.server, e))
        finally:
            if self.connected:
                print("Plasticity: disconnected")
            self.connected = False
            self.live = False
            self._changed()

    def _on_message(self, view):
        kind = MessageType(int.from_bytes(view[0:4], "little"))
        offset = 4
        if kind == MessageType.TRANSACTION_1:
            if not self.live:
                return
            t = _decode_transaction(view, offset)
            self.filename = t["filename"]
            self._post(lambda: self._apply(t, full=False),
                       "Plasticity Live Link")
        elif kind in (MessageType.LIST_ALL_1, MessageType.LIST_VISIBLE_1,
                      MessageType.LIST_SOME_1):
            _, offset = codec.read_u32(view, offset)
            code, offset = codec.read_u32(view, offset)
            if code != 200:
                print("Plasticity: the list failed (code {})".format(code))
                return
            t = _decode_transaction(view, offset)
            self.filename = t["filename"]
            self._post(lambda: self._apply(t, full=True), "Plasticity Refresh")
        elif kind == MessageType.REFACET_SOME_1:
            _, offset = codec.read_u32(view, offset)
            code, offset = codec.read_u32(view, offset)
            if code != 200:
                print("Plasticity: refacet refused (code {})".format(code))
                return
            filename, offset = codec.read_string(view, offset)
            _, offset = codec.read_u32(view, offset)
            n, offset = codec.read_u32(view, offset)
            items = []
            for _ in range(n):
                item, offset = codec.decode_refacet_item(view, offset)
                items.append(item)
            mats = self.pending_refacet.pop(filename, {})
            self._post(lambda: scene.apply_refacet(filename, items, self.opts,
                                                   mats),
                       "Plasticity Refacet")
        elif kind == MessageType.PUT_SOME_1:
            _, offset = codec.read_u32(view, offset)
            code, offset = codec.read_u32(view, offset)
            n, offset = codec.read_u32(view, offset)
            for _ in range(n):
                _, offset = codec.read_string(view, offset)
                _, offset = codec.read_u32(view, offset)
            n, offset = codec.read_u32(view, offset)
            results = []
            for _ in range(n):
                key, offset = codec.read_string(view, offset)
                stable, offset = codec.read_u32(view, offset)
                _, offset = codec.read_u32(view, offset)
                results.append((key, stable))
            if code != 200:
                print("Plasticity: push refused (code {})".format(code))
                return

            def remember():
                for key, stable in results:
                    if key.startswith("operandi:"):
                        scene.pushed(int(key.split(":", 1)[1]), stable)
                print("Plasticity: pushed {} mesh(es)".format(len(results)))
            self._post(remember, "Plasticity Push")
        elif kind == MessageType.NEW_FILE_1:
            self.filename, _ = codec.read_string(view, offset)
        elif kind == MessageType.HANDSHAKE_1:
            pass

    # -- applying (Operandi's turn) -------------------------------------

    def _apply(self, t, full):
        report = scene.apply(t["filename"], t["add"] + t["update"], self.opts,
                             deleted=t["delete"], full=full)
        mats = {d["id"]: d.get("material_id", -1)
                for d in t["add"] + t["update"]}
        if report["solids"]:
            self.refacet(t["filename"], report["solids"], mats)
        for line in report["failed"]:
            print("Plasticity: failed " + line)
        if full:
            print("Plasticity {filename}: {added} added, {updated} updated, "
                  "{removed} removed".format(**report))
