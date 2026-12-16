// Tests for apps/desktop/src/logic.js: node --test apps/desktop/tests/
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

// logic.js is a classic browser script (the package is "type": "module"),
// so it runs in a context with a CommonJS-style `module` to export through.
const module = { exports: {} };
vm.runInNewContext(fs.readFileSync(new URL("../src/logic.js", import.meta.url), "utf8"), { module });
const L = module.exports;

test("fieldTab files engine and unknown groups under Engine", () => {
  assert.equal(L.fieldTab({ group: "advanced" }), "engine");
  assert.equal(L.fieldTab({ group: "weird" }), "engine");
  assert.equal(L.fieldTab({ group: "graphics" }), "graphics");
});

const schema = [
  { key: "A", group: "display", basic: true },
  { key: "B", group: "display", basic: false },
  { key: "C", group: "graphics", basic: true },
];

test("Minimal shows only basic fields and counts the rest", () => {
  assert.deepEqual(L.visibleFields(schema, "minimal", "display").map((f) => f.key), ["A"]);
  assert.deepEqual(L.visibleFields(schema, "advanced", "display").map((f) => f.key), ["A", "B"]);
  assert.equal(L.hiddenCount(schema, "minimal", "display"), 1);
  assert.equal(L.hiddenCount(schema, "advanced", "display"), 0);
});

test("the Engine sub-tab only in Advanced", () => {
  assert.ok(!L.visibleSubTabs("minimal").includes("engine"));
  assert.equal(L.visibleSubTabs("advanced").at(-1), "engine");
});

test("Tricky is a main tab of its own, between Settings and Saves", () => {
  assert.equal(JSON.stringify(L.MAIN_TABS), JSON.stringify(["rig", "settings", "tricky", "saves", "boards"]));
  assert.ok(!L.visibleSubTabs("advanced").includes("tricky"));
  assert.ok(L.visibleSubTabs("minimal").includes("menu"));
});

test("startTab opens Setup until set up, then the saved tab", () => {
  const ready = { binary: { state: "ready" }, disc: { state: "ready" } };
  assert.equal(L.startTab({ binary: { state: "missing" }, disc: { state: "ready" } }, "boards"), "rig");
  assert.equal(L.startTab(ready, "boards"), "boards");
  assert.equal(L.startTab(ready, "nonsense"), "settings");
});

test("rayTriangle hits, misses and ignores what is behind", () => {
  const tri = [[-1, -1, 0], [1, -1, 0], [0, 1, 0]];
  assert.equal(L.rayTriangle([0, 0, 5], [0, 0, -1], ...tri).t, 5);
  assert.equal(L.rayTriangle([3, 3, 5], [0, 0, -1], ...tri), null);
  assert.equal(L.rayTriangle([0, 0, 5], [0, 0, 1], ...tri), null);
});

test("pickDesignPoint interpolates the design point of the nearest face", () => {
  const top = [[0, 0, 0, 0, 0, 1], [2, 0, 0, 1, 0, 1], [0, 2, 0, 0, 1, 1]];
  const hit = L.pickDesignPoint([top], [0.5, 0.5, 3], [0, 0, -1]);
  assert.ok(Math.abs(hit.a - 0.25) < 1e-9 && Math.abs(hit.b - 0.25) < 1e-9);
  assert.equal(hit.face, 1);
  const rim = top.map((v) => [...v.slice(0, 5), 4]);
  assert.equal(L.pickDesignPoint([rim], [0.5, 0.5, 3], [0, 0, -1]), null);
  const lower = top.map((v) => [...v.slice(0, 5), 2]);
  const upper = top.map(([x, y, , a, b]) => [x, y, 1, a, b, 1]);
  assert.equal(L.pickDesignPoint([lower, upper], [0.5, 0.5, 3], [0, 0, -1]).face, 1);
});

test("a ray along an edge two triangles share hits one of them", () => {
  // the standard board's base around its middle, and the ray the 3D view
  // casts through the canvas centre in the Base view: it runs along x = 0,
  // the seam of two triangles, and rounding put it outside both
  const base = [[-41.2762, -19.4352, -1.5523, 0.7139, 0.927, 2, -41.2762, 19.5951, -1.5523, 0.7139, 0.0694, 2, -0.0, -17.3073, -1.262, 0.5, 0.8803, 2], [-41.2762, 19.5951, -1.5523, 0.7139, 0.0694, 2, -0.0, -17.3073, -1.262, 0.5, 0.8803, 2, -0.0, 17.3118, -1.262, 0.5, 0.1196, 2], [-0.0, -17.3073, -1.262, 0.5, 0.8803, 2, -0.0, 17.3118, -1.262, 0.5, 0.1196, 2, 41.2762, -19.4352, -1.5523, 0.2861, 0.927, 2], [-0.0, 17.3118, -1.262, 0.5, 0.1196, 2, 41.2762, -19.4352, -1.5523, 0.2861, 0.927, 2, 41.2762, 19.5951, -1.5523, 0.2861, 0.0694, 2]];
  const o = [-1.3627379771158456e-14, 111.27600039984074, -334.89287623210896];
  const d = [3.861585218069475e-17, -0.3153223623952687, 0.9489846193555862];
  const hit = L.pickDesignPoint(base, o, d);
  assert.ok(hit, "the ray on the seam found no triangle");
  assert.equal(hit.face, 2);
  assert.ok(Math.abs(hit.a - 0.5) < 1e-6);
});
