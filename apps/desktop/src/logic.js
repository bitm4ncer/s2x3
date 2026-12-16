/* Pure UI logic: no DOM, so Node can test it (apps/desktop/tests/).
   Loaded as a classic script before boards.js and main.js; its names are
   globals in the launcher and module exports under Node. */

/* The main tabs and the Settings sub-tabs, in their order. */
const MAIN_TABS = ["rig", "settings", "tricky", "saves", "boards"];
const SETTINGS_TABS = ["display", "graphics", "controls", "menu", "textures", "engine"];
/* Sub-tabs filled by the schema (the others are panes of their own). */
const FIELD_TABS = ["display", "graphics", "controls", "engine"];

/* The Settings sub-tab a schema field belongs to: its group, or "engine"
   for the engine's own "advanced" group and any group the UI does not
   know, so a new engine setting always shows up somewhere. */
function fieldTab(f) {
  return FIELD_TABS.includes(f.group) && f.group !== "engine" ? f.group : "engine";
}

/* A sub-tab's fields in this mode: Minimal shows only the basic ones. */
function visibleFields(schema, mode, tab) {
  return schema.filter((f) => fieldTab(f) === tab && (mode !== "minimal" || f.basic));
}

/* How many of a sub-tab's fields Minimal hides. */
function hiddenCount(schema, mode, tab) {
  if (mode !== "minimal") return 0;
  return schema.filter((f) => fieldTab(f) === tab && !f.basic).length;
}

/* The Settings sub-tabs shown in this mode. */
function visibleSubTabs(mode) {
  return mode === "minimal" ? SETTINGS_TABS.filter((t) => t !== "engine") : SETTINGS_TABS.slice();
}

/* Where the launcher opens: Setup until engine and disc are ready, then the
   tab used last. */
function startTab(state, saved) {
  if (state?.binary?.state !== "ready" || state?.disc?.state !== "ready") return "rig";
  return MAIN_TABS.includes(saved) ? saved : "settings";
}

/* Möller–Trumbore: where a ray from `o` along `d` meets the triangle
   p0 p1 p2 ({t, u, v}: distance along d, barycentrics of p1 and p2), or
   null when it misses or the triangle is behind. */
function rayTriangle(o, d, p0, p1, p2) {
  const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const e1 = sub(p1, p0);
  const e2 = sub(p2, p0);
  const p = cross(d, e2);
  const det = dot(e1, p);
  if (Math.abs(det) < 1e-12) return null;
  const s = sub(o, p0);
  // a hair of slack: a ray along an edge two triangles share must not
  // slip between them by rounding
  const eps = 1e-9;
  const u = dot(s, p) / det;
  if (u < -eps || u > 1 + eps) return null;
  const q = cross(s, e1);
  const v = dot(d, q) / det;
  if (v < -eps || u + v > 1 + eps) return null;
  const t = dot(e2, q) / det;
  return t > 1e-9 ? { t, u, v } : null;
}

/* The design point under a ray: the nearest deck triangle it meets, its
   board coordinates (a along from the nose, b across, 0..1) interpolated.
   A triangle is three [x, y, z, a, b, face] vertices, nested or as 18
   numbers in a row (the importer's models.json). Face 1 is the top, 2 the
   base; a hit on a rim (any other face) is no design point. */
function pickDesignPoint(deck, o, d) {
  let best = null;
  for (const raw of deck) {
    const v = raw.length === 3 ? raw : [raw.slice(0, 6), raw.slice(6, 12), raw.slice(12, 18)];
    const hit = rayTriangle(o, d, v[0], v[1], v[2]);
    if (!hit || (best && hit.t >= best.t)) continue;
    const w = 1 - hit.u - hit.v;
    best = {
      t: hit.t,
      a: w * v[0][3] + hit.u * v[1][3] + hit.v * v[2][3],
      b: w * v[0][4] + hit.u * v[1][4] + hit.v * v[2][4],
      face: v[0][5],
    };
  }
  if (!best || (best.face !== 1 && best.face !== 2)) return null;
  return { a: best.a, b: best.b, face: best.face };
}

if (typeof module !== "undefined") {
  module.exports = {
    MAIN_TABS,
    SETTINGS_TABS,
    fieldTab,
    visibleFields,
    hiddenCount,
    visibleSubTabs,
    startTab,
    rayTriangle,
    pickDesignPoint,
  };
}
