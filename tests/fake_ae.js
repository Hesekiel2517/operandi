// A stand-in for the parts of After Effects' scripting object model the
// kit's .jsx uses, to run it outside After Effects:
//   node tests/fake_ae.js <file.jsx>
// It runs the script, then checks the comp and layers it built.
// MIT, (c) 2026 Leonard Billeke. See LICENSE.
"use strict";
const fs = require("fs");
const vm = require("vm");

function Prop(name) {
  this.matchName = name; this.value = null; this.keys = null;
}
Prop.prototype.setValue = function (v) { this.value = v; this.keys = null; };
Prop.prototype.setValuesAtTimes = function (t, v) {
  if (t.length !== v.length) throw new Error(this.matchName + ": times and values differ in length");
  for (let i = 1; i < t.length; i++) if (!(t[i] > t[i - 1])) throw new Error(this.matchName + ": times not increasing");
  this.keys = t.map((x, i) => [x, v[i]]);
};

const GROUPS = {
  "ADBE Transform Group": ["ADBE Position", "ADBE Orientation", "ADBE Rotate X", "ADBE Rotate Y", "ADBE Rotate Z", "ADBE Scale"],
  "ADBE Camera Options Group": ["ADBE Camera Zoom", "ADBE Camera Depth of Field", "ADBE Camera Focus Distance", "ADBE Camera Aperture"],
  "ADBE Light Options Group": ["ADBE Light Color", "ADBE Light Cone Angle", "ADBE Light Cone Feather 2", "ADBE Light Casts Shadows"],
};

function Layer(kind, name) {
  this.kind = kind; this.name = name; this.threeDLayer = kind !== "null";
  this.autoOrient = "ALONG_PATH"; this.groups = {};
  const own = { camera: ["ADBE Transform Group", "ADBE Camera Options Group"],
                light: ["ADBE Transform Group", "ADBE Light Options Group"],
                null: ["ADBE Transform Group"] }[kind];
  for (const g of own) {
    const props = {};
    for (const p of GROUPS[g]) props[p] = new Prop(p);
    this.groups[g] = { property: (n) => { if (!props[n]) throw new Error(kind + " has no " + n); return props[n]; }, props };
  }
}
Layer.prototype.property = function (g) {
  if (!this.groups[g]) throw new Error(this.kind + " has no " + g);
  return this.groups[g];
};

function Comp(name, w, h, pa, dur, fps) {
  this.name = name; this.width = w; this.height = h; this.pixelAspect = pa;
  this.duration = dur; this.frameRate = fps; this.displayStartTime = 0; this.list = [];
  const self = this;
  this.layers = {
    addCamera: (n, c) => self.add(new Layer("camera", n)),
    addLight: (n, c) => self.add(new Layer("light", n)),
    addNull: (d) => self.add(new Layer("null", "Null")),
  };
}
Comp.prototype.add = function (l) {
  const self = this;
  l.moveToBeginning = function () { self.list.splice(self.list.indexOf(l), 1); self.list.unshift(l); };
  this.list.unshift(l); // After Effects adds new layers on top
  return l;
};
Comp.prototype.openInViewer = function () {};

const comps = [];
let undo = 0;
const ctx = {
  app: {
    project: { items: { addComp: function () { const c = new Comp(...arguments); comps.push(c); return c; } } },
    beginUndoGroup: () => { undo++; }, endUndoGroup: () => { undo--; },
  },
  AutoOrientType: { NO_AUTO_ORIENT: "NO_AUTO_ORIENT", ALONG_PATH: "ALONG_PATH" },
  LightType: { PARALLEL: "PARALLEL", SPOT: "SPOT", POINT: "POINT", AMBIENT: "AMBIENT" },
  alert: (m) => { throw new Error("alert: " + m); },
  String, Array,
};
vm.createContext(ctx);
vm.runInContext(fs.readFileSync(process.argv[2], "utf8"), ctx);

function check(ok, what) { if (!ok) { console.error("FAILED: " + what); process.exit(1); } }
const near = (a, b) => Math.abs(a - b) < 1e-6;

check(undo === 0, "undo group closed");
check(comps.length === 1, "one comp");
const c = comps[0];
check(c.name === "Shot 1" && c.width === 1280 && c.height === 720 && c.frameRate === 25, "comp settings");
check(near(c.duration, 5 / 25) && near(c.displayStartTime, 10 / 25), "comp duration and start");
check(c.list.length === 3, "three layers");
check(c.list[0].kind === "camera" && c.list[0].name === "Cam", "render camera on top");
const names = c.list.map((l) => l.kind + ":" + l.name).join(", ");
check(names === "camera:Cam, null:Null A, light:Key", "layer order " + names);
const cam = c.list[0], nul = c.list[1], light = c.list[2];
check(cam.autoOrient === "NO_AUTO_ORIENT", "camera not auto-oriented");
const T = (l, p) => l.property("ADBE Transform Group").property(p);
check(T(nul, "ADBE Position").keys.length === 5, "null keyed on 5 frames");
check(near(T(nul, "ADBE Position").keys[4][0], 4 / 25), "last key at 4 frames");
check(near(T(nul, "ADBE Position").keys[4][1][0], 640 + 140), "null x at frame 14 (1.4 m)");
check(nul.threeDLayer && nul.name === "Null A", "null is 3D and named");
check(T(nul, "ADBE Rotate X").keys === null && T(nul, "ADBE Rotate X").value === 0, "still channel set once");
check(T(cam, "ADBE Rotate Y").keys.length === 5, "camera turn keyed");
const zoom = cam.property("ADBE Camera Options Group").property("ADBE Camera Zoom");
check(zoom.value !== null && Math.abs(zoom.value - 1280 * 50 / 36) < 0.1, "camera zoom " + zoom.value);
check(cam.property("ADBE Camera Options Group").property("ADBE Camera Depth of Field").value === 1, "dof on");
check(light.lightType === "SPOT", "spot light");
const lo = light.property("ADBE Light Options Group");
check(near(lo.property("ADBE Light Cone Angle").value, 40) && near(lo.property("ADBE Light Cone Feather 2").value, 25), "cone and feather");
check(near(T(light, "ADBE Position").value[1], 360 - 300), "light 3 m up");
console.log("fake After Effects: comp " + c.name + ", layers " + names);
