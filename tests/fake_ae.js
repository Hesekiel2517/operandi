// A stand-in for the parts of After Effects' scripting object model the
// kit's .jsx uses, to run it outside After Effects:
//   node tests/fake_ae.js [--comp name,width,height,fps,start] a.jsx [b.jsx ...]
// --comp makes a comp first and opens it (the active item). The scripts
// run in turn on one project; the project then prints as JSON (comps,
// layers, their properties' values and keys) for the Python tests.
// MIT, (c) 2026 Leonard Billeke. See LICENSE.
"use strict";
const fs = require("fs");
const vm = require("vm");

class Prop {
  constructor(name) { this.matchName = name; this.value = null; this.keys = []; }
  get numKeys() { return this.keys.length; }
  removeKey(i) { if (i < 1 || i > this.keys.length) throw new Error("no key " + i); this.keys.splice(i - 1, 1); }
  setValue(v) { if (this.keys.length) throw new Error(this.matchName + ": setValue on a keyed property"); this.value = v; }
  setValuesAtTimes(t, v) {
    if (t.length !== v.length) throw new Error(this.matchName + ": times and values differ in length");
    for (let i = 1; i < t.length; i++) if (!(t[i] > t[i - 1])) throw new Error(this.matchName + ": times not increasing");
    this.keys = t.map((x, i) => [x, v[i]]);
  }
}

class Group {
  constructor(names) { this.props = {}; for (const n of names) this.props[n] = new Prop(n); }
  property(n) { if (!this.props[n]) throw new Error("no property " + n); return this.props[n]; }
}

class Effects {
  constructor() { this.list = {}; }
  addProperty(n) {
    if (n !== "ADBE Geometry2") throw new Error("unknown effect " + n);
    this.list[n] = new Group(["ADBE Geometry2-0001", "ADBE Geometry2-0002"]);
    return this.list[n];
  }
  property(n) { if (!this.list[n]) throw new Error("no effect " + n); return this.list[n]; }
}

const TRANSFORM = ["ADBE Anchor Point", "ADBE Position", "ADBE Orientation", "ADBE Rotate X", "ADBE Rotate Y", "ADBE Rotate Z", "ADBE Scale"];
const OWN = {
  camera: { "ADBE Transform Group": TRANSFORM, "ADBE Camera Options Group": ["ADBE Camera Zoom", "ADBE Camera Depth of Field", "ADBE Camera Focus Distance", "ADBE Camera Aperture"] },
  light: { "ADBE Transform Group": TRANSFORM, "ADBE Light Options Group": ["ADBE Light Intensity", "ADBE Light Color", "ADBE Light Cone Angle", "ADBE Light Cone Feather 2", "ADBE Light Casts Shadows"] },
  null: { "ADBE Transform Group": TRANSFORM },
  solid: { "ADBE Transform Group": TRANSFORM },
};

class Layer {
  constructor(comp, kind, name) {
    this.comp = comp; this.kind = kind; this.name = name; this.comment = "";
    this.threeDLayer = kind === "camera" || kind === "light"; this.autoOrient = "ALONG_PATH";
    this.adjustmentLayer = false; this._parent = null; this.groups = {};
    for (const g in OWN[kind]) this.groups[g] = new Group(OWN[kind][g]);
    if (kind === "solid") this.groups["ADBE Effect Parade"] = new Effects();
  }
  property(g) { if (!this.groups[g]) throw new Error(this.kind + " has no " + g); return this.groups[g]; }
  get parent() { return this._parent; }
  set parent(p) { this._parent = p; }  // (After Effects would compensate; the kit clears only)
  setParentWithJump(p) { if (p === this) throw new Error("own parent"); this._parent = p; }
  moveToBeginning() { const l = this.comp.list; l.splice(l.indexOf(this), 1); l.unshift(this); }
  remove() { const l = this.comp.list; l.splice(l.indexOf(this), 1); for (const o of l) if (o._parent === this) o._parent = null; }
}

class CompItem {
  constructor(name, w, h, pa, dur, fps) {
    this.name = name; this.width = w; this.height = h; this.pixelAspect = pa;
    this.duration = dur; this.frameRate = fps; this.displayStartTime = 0; this.list = [];
    const self = this;
    this.layers = {
      addCamera: (n) => self.add(new Layer(self, "camera", n)),
      addLight: (n) => self.add(new Layer(self, "light", n)),
      addNull: () => self.add(new Layer(self, "null", "Null")),
      addSolid: (c, n) => self.add(new Layer(self, "solid", n)),
    };
  }
  get numLayers() { return this.list.length; }
  layer(i) { return this.list[i - 1]; }
  add(l) { this.list.unshift(l); return l; }   // new layers go on top
  openInViewer() { project.activeItem = this; }
}

const project = {
  list: [], activeItem: null,
  get numItems() { return this.list.length; },
  item(i) { return this.list[i - 1]; },
  items: { addComp: (...a) => { const c = new CompItem(...a); project.list.push(c); return c; } },
};
let undo = 0;
const ctx = {
  app: { project, beginUndoGroup: () => { undo++; }, endUndoGroup: () => { undo--; } },
  CompItem,
  AutoOrientType: { NO_AUTO_ORIENT: "NO_AUTO_ORIENT", ALONG_PATH: "ALONG_PATH" },
  LightType: { PARALLEL: "PARALLEL", SPOT: "SPOT", POINT: "POINT", AMBIENT: "AMBIENT" },
  alert: (m) => { throw new Error("alert: " + m); },
};
vm.createContext(ctx);

const args = process.argv.slice(2);
while (args.length) {
  const a = args.shift();
  if (a === "--comp") {
    const [n, w, h, fps, start] = args.shift().split(",");
    const c = project.items.addComp(n, +w, +h, 1, 10, +fps);
    c.displayStartTime = +start;
    project.activeItem = c;
    continue;
  }
  vm.runInContext(fs.readFileSync(a, "utf8"), ctx);
  if (undo !== 0) throw new Error("undo group left open");
}

const dump = (g) => {
  const o = {};
  for (const n in g.props) { const p = g.props[n]; o[n] = p.keys.length ? { keys: p.keys } : p.value; }
  return o;
};
console.log(JSON.stringify(project.list.map((c) => ({
  name: c.name, width: c.width, height: c.height, fps: c.frameRate, duration: c.duration, start: c.displayStartTime,
  layers: c.list.map((l) => {
    const out = { kind: l.kind, name: l.name, comment: l.comment, parent: l._parent ? l._parent.name : null,
      threeD: l.threeDLayer, autoOrient: l.autoOrient, adjustment: l.adjustmentLayer, lightType: l.lightType || null };
    for (const g in l.groups) {
      if (g === "ADBE Effect Parade") { out[g] = {}; for (const e in l.groups[g].list) out[g][e] = dump(l.groups[g].list[e]); }
      else out[g] = dump(l.groups[g]);
    }
    return out;
  }),
}))));
