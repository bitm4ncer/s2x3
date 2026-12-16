/* The BOARDS tab: a board editor and the way its boards get into the game.

   A design has a shape (one of the game's board models: standard, skate,
   surf, cardboard, snowskate), a binding colour and two faces, top and
   base. Each face is edited lying down, nose on the left, 1280 units long
   and as wide as the shape is in proportion (304 for the standard board).
   Layers are pictures, stickers and text, drawn bottom first over a solid
   or gradient background. Saving renders both faces as pictures of the
   board's proportions and hands them to the launcher (`boards_save`);
   "Apply to game" runs the custom-boards plugin's importer, which lays
   them over the shape's model in its texture. The shapes' outlines and
   triangles come from that importer (`boards_models`, read from the
   user's disc): when the tab opens before the first apply, the importer's
   preview-only run (`boards_preview`) reads them, so the 3D view is there
   at once. Faces are edited flat or on the 3D board (`boards.editMode`).

   Uses main.js's globals: $, call, toast, escapeHtml, activeMain (shell.js). */

const BOARD = {
  W: 1280, // along the board, nose at x = 0
  H: 304, // across: the open design's shape (standard: 1280 × 45.5 / 193)
  TEX_W: 48,
  TEX_H: 128,
};
/* The faces handed to the launcher: this long, as wide as the shape. */
const EXPORT_W = 512;

/* The standard board's outline, from board_BoardFlexA's top face: stations
   along the board (model units from the middle, + towards the nose) and the
   half width there. Its texture coordinates are linear in both: 20.61 per
   unit along (of 4096 for 128 texels), 32.76 per unit across (1536 for a
   48-texel face). */
const BOARD_OUTLINE = [
  [96.495, 5.445],
  [93.003, 15.36],
  [86.329, 20.971],
  [78.22, 22.757],
  [68.821, 22.489],
  [55.704, 20.969],
  [41.276, 19.435],
  [0, 17.307],
];

/* The outline's points as fractions of the face: nose at x = 0. */
const OUTLINE_POINTS = (() => {
  const along = (x) => (2048 - 20.61 * x) / 4096;
  const across = (hw) => (hw * 32.76) / 1536;
  const side = [...BOARD_OUTLINE, ...BOARD_OUTLINE.slice(0, -1).reverse().map(([x, hw]) => [-x, hw])];
  const upper = side.map(([x, hw]) => [along(x), 0.5 - across(hw)]);
  const lower = side.map(([x, hw]) => [along(x), 0.5 + across(hw)]).reverse();
  return [...upper, ...lower];
})();

const BOARD_FONTS = [
  { family: "Tomorrow", label: "Tomorrow" },
  { family: "Bungee", label: "Bungee", file: "fonts/board/Bungee-Regular.ttf" },
  { family: "Black Ops One", label: "Black Ops One", file: "fonts/board/BlackOpsOne-Regular.ttf" },
  { family: "Bangers", label: "Bangers", file: "fonts/board/Bangers-Regular.ttf" },
  { family: "Pacifico", label: "Pacifico", file: "fonts/board/Pacifico-Regular.ttf" },
  { family: "Monoton", label: "Monoton", file: "fonts/board/Monoton-Regular.ttf" },
  { family: "Russo One", label: "Russo One", file: "fonts/board/RussoOne-Regular.ttf" },
];

const SWATCHES = [
  "#ffffff", "#eaf8ff", "#7fd3f7", "#2f8fd4", "#0b2c4b", "#03162b", "#111111", "#8a9aa8",
  "#ee6a11", "#ff9420", "#ffd23f", "#d64545", "#ff4fa3", "#7b4fd6", "#76c043", "#1fa37a",
];

/* ---- stickers: own shapes (CC0), in a 100 × 100 box ------------------- */

function polyPath(points) {
  return "M" + points.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join("L") + "Z";
}
function starPts(n, outer, inner, rot = -90, cx = 50, cy = 50) {
  const pts = [];
  for (let i = 0; i < n * 2; i++) {
    const r = i % 2 ? inner : outer;
    const a = ((rot + (i * 180) / n) * Math.PI) / 180;
    pts.push([cx + r * Math.cos(a), cy + r * Math.sin(a)]);
  }
  return pts;
}
function ngon(n, r, rot = -90, cx = 50, cy = 50) {
  return Array.from({ length: n }, (_, i) => {
    const a = ((rot + (i * 360) / n) * Math.PI) / 180;
    return [cx + r * Math.cos(a), cy + r * Math.sin(a)];
  });
}
function circlePath(cx, cy, r, ccw = false) {
  const s = ccw ? 1 : 0;
  return `M${cx - r} ${cy}A${r} ${r} 0 1 ${s} ${cx + r} ${cy}A${r} ${r} 0 1 ${s} ${cx - r} ${cy}Z`;
}
function rectPts(cx, cy, w, h, deg) {
  const a = (deg * Math.PI) / 180;
  const c = Math.cos(a);
  const s = Math.sin(a);
  return [
    [-w / 2, -h / 2],
    [w / 2, -h / 2],
    [w / 2, h / 2],
    [-w / 2, h / 2],
  ].map(([x, y]) => [cx + x * c - y * s, cy + x * s + y * c]);
}

const STICKERS = [
  // Shapes
  { id: "star", group: "Shapes", name: "Star", d: polyPath(starPts(5, 48, 20)) },
  { id: "burst", group: "Shapes", name: "Burst", d: polyPath(starPts(12, 48, 34)) },
  { id: "spark", group: "Shapes", name: "Spark", d: polyPath(starPts(4, 48, 12)) },
  { id: "circle", group: "Shapes", name: "Circle", d: circlePath(50, 50, 46) },
  { id: "ring", group: "Shapes", name: "Ring", d: circlePath(50, 50, 46) + circlePath(50, 50, 30, true) },
  { id: "target", group: "Shapes", name: "Target", d: circlePath(50, 50, 47) + circlePath(50, 50, 33, true) + circlePath(50, 50, 20) },
  { id: "triangle", group: "Shapes", name: "Triangle", d: polyPath(ngon(3, 50, -90, 50, 58)) },
  { id: "diamond", group: "Shapes", name: "Diamond", d: polyPath([[50, 2], [86, 50], [50, 98], [14, 50]]) },
  { id: "hexagon", group: "Shapes", name: "Hexagon", d: polyPath(ngon(6, 48, 0)) },
  { id: "shield", group: "Shapes", name: "Badge", d: "M50 3L92 18V48C92 74 72 90 50 97C28 90 8 74 8 48V18Z" },
  // Symbols
  { id: "bolt", group: "Symbols", name: "Lightning", d: polyPath([[58, 2], [18, 56], [46, 56], [38, 98], [82, 40], [54, 40], [66, 2]]) },
  { id: "heart", group: "Symbols", name: "Heart", d: "M50 92C20 70 4 52 4 32C4 16 16 6 30 6C40 6 46 12 50 20C54 12 60 6 70 6C84 6 96 16 96 32C96 52 80 70 50 92Z" },
  { id: "flame", group: "Symbols", name: "Flame", d: "M50 98C24 98 10 80 12 60C14 42 28 34 30 16C42 26 44 40 42 50C50 42 54 26 50 2C74 18 90 42 88 64C86 84 72 98 50 98Z" },
  { id: "arrow", group: "Symbols", name: "Arrow", d: polyPath([[4, 38], [56, 38], [56, 14], [96, 50], [56, 86], [56, 62], [4, 62]]) },
  { id: "chevrons", group: "Symbols", name: "Chevrons", d: [0, 30, 60].map((x) => polyPath([[x + 4, 14], [x + 22, 14], [x + 40, 50], [x + 22, 86], [x + 4, 86], [x + 22, 50]])).join("") },
  { id: "plus", group: "Symbols", name: "Plus", d: polyPath([[38, 4], [62, 4], [62, 38], [96, 38], [96, 62], [62, 62], [62, 96], [38, 96], [38, 62], [4, 62], [4, 38], [38, 38]]) },
  { id: "cross", group: "Symbols", name: "X", d: polyPath(rectPts(50, 50, 110, 24, 45)) + polyPath(rectPts(50, 50, 24, 110, 45)) },
  { id: "crown", group: "Symbols", name: "Crown", d: polyPath([[6, 82], [6, 26], [28, 50], [50, 14], [72, 50], [94, 26], [94, 82]]) },
  { id: "drop", group: "Symbols", name: "Drop", d: "M50 2C62 26 84 46 84 66C84 86 68 98 50 98C32 98 16 86 16 66C16 46 38 26 50 2Z" },
  // Nature
  { id: "flake", group: "Nature", name: "Snowflake", d: [0, 60, 120].map((a) => polyPath(rectPts(50, 50, 96, 12, a))).join("") + [0, 60, 120, 180, 240, 300].map((a) => { const r = (a * Math.PI) / 180; const cx = 50 + 30 * Math.cos(r); const cy = 50 + 30 * Math.sin(r); return polyPath(rectPts(cx, cy, 26, 10, a + 60)) + polyPath(rectPts(cx, cy, 26, 10, a - 60)); }).join("") },
  { id: "mountain", group: "Nature", name: "Peaks", d: polyPath([[2, 90], [34, 30], [48, 52], [66, 12], [98, 90]]) },
  { id: "sun", group: "Nature", name: "Sun", d: circlePath(50, 50, 24) + Array.from({ length: 10 }, (_, i) => { const a = (i * 36 * Math.PI) / 180; const p = (r, d) => [50 + r * Math.cos(a + d), 50 + r * Math.sin(a + d)]; return polyPath([p(30, -0.16), p(48, 0), p(30, 0.16)]); }).join("") },
  { id: "moon", group: "Nature", name: "Moon", d: "M60 4A46 46 0 1 0 96 70A36 36 0 1 1 60 4Z" },
  { id: "wave", group: "Nature", name: "Wave", d: "M2 60C14 40 26 40 38 60C50 80 62 80 74 60C82 46 90 42 98 46V72C90 68 82 72 74 86C62 106 50 106 38 86C26 66 14 66 2 86Z" },
  { id: "splat", group: "Nature", name: "Splat", d: circlePath(50, 50, 30) + circlePath(20, 28, 11) + circlePath(80, 24, 9) + circlePath(86, 66, 12) + circlePath(26, 80, 10) + circlePath(52, 10, 7) + circlePath(56, 92, 6) + circlePath(8, 56, 6) },
  // Patterns
  { id: "checker", group: "Patterns", name: "Checker", d: Array.from({ length: 16 }, (_, i) => ((i + Math.floor(i / 4)) % 2 ? "" : polyPath([[(i % 4) * 25, Math.floor(i / 4) * 25], [(i % 4) * 25 + 25, Math.floor(i / 4) * 25], [(i % 4) * 25 + 25, Math.floor(i / 4) * 25 + 25], [(i % 4) * 25, Math.floor(i / 4) * 25 + 25]]))).join("") },
  { id: "stripes", group: "Patterns", name: "Stripes", d: [0, 1, 2].map((i) => polyPath([[i * 30 + 2, 96], [i * 30 + 24, 4], [i * 30 + 40, 4], [i * 30 + 18, 96]])).join("") },
  { id: "speed", group: "Patterns", name: "Speed lines", d: [[10, 14, 80], [30, 40, 60], [4, 66, 90], [36, 88, 50]].map(([x, y, w]) => `M${x + 5} ${y - 5}H${x + w - 5}A5 5 0 0 1 ${x + w - 5} ${y + 5}H${x + 5}A5 5 0 0 1 ${x + 5} ${y - 5}Z`).join("") },
  { id: "dots", group: "Patterns", name: "Dots", d: Array.from({ length: 16 }, (_, i) => circlePath(14 + (i % 4) * 24, 14 + Math.floor(i / 4) * 24, 8)).join("") },
  { id: "zigzag", group: "Patterns", name: "Zigzag", d: polyPath([[2, 40], [18, 24], [34, 40], [50, 24], [66, 40], [82, 24], [98, 40], [98, 62], [82, 46], [66, 62], [50, 46], [34, 62], [18, 46], [2, 62]]) },
];
const STICKER_PATHS = new Map();
function stickerPath(id) {
  if (!STICKER_PATHS.has(id)) {
    const s = STICKERS.find((x) => x.id === id);
    STICKER_PATHS.set(id, new Path2D(s ? s.d : circlePath(50, 50, 40)));
  }
  return STICKER_PATHS.get(id);
}
function stickerSvg(s, fill = "#ee6a11", stroke = "#0b2c4b") {
  return `<svg viewBox="-6 -6 112 112" aria-hidden="true"><path d="${s.d}" fill="${fill}" stroke="${stroke}" stroke-width="7" stroke-linejoin="round" paint-order="stroke"/></svg>`;
}

/* ---- the design model ------------------------------------------------ */

const newLayerId = () => Math.random().toString(36).slice(2, 10);

/* Design version 1 was laid out in a 1280 × 480 space (the texture's own
   proportions); version 2 in the board's; version 3 has a shape and a
   binding colour and is saved as pictures of the board's proportions.
   Old layers keep their place across the board. */
function upgradeDesign(design) {
  if ((design.version || 1) < 2) {
    const k = 304 / 480;
    for (const face of Object.values(design.faces)) for (const l of face.layers) l.y *= k;
  }
  if ((design.version || 1) < 3) {
    design.shape = design.shape || "standard";
    design.bindings = design.bindings || "";
  }
  design.version = 3;
  return design;
}

function defaultDesign() {
  return {
    version: 3,
    shape: "standard",
    bindings: "",
    faces: {
      top: { bg: { type: "gradient", a: "#0b2c4b", b: "#2f8fd4", angle: 0 }, layers: [] },
      base: { bg: { type: "solid", a: "#ee6a11", b: "#ff9420", angle: 0 }, layers: [] },
    },
  };
}

const boards = {
  data: null, // boards_state
  open: null, // { meta, design }
  face: "top",
  selected: null, // layer id
  undo: [],
  redo: [],
  images: new Map(), // asset name -> HTMLImageElement
  saveTimer: null,
  saving: null,
  poll: null,
  token: 0,
  dirty: false,
  stickerGroup: "Shapes",
  stickerFill: localStorage.getItem("boardsStickerFill") || "#ee6a11", // new stickers' colour
  // "flat": the 3D board above the flat editor; "3d": the 3D board is the
  // workspace, the flat editor folds away below it.
  editMode: localStorage.getItem("boardsEditMode") === "3d" ? "3d" : "flat",
  previewTried: false, // the preview-only importer ran this session
  previewNote: "", // shown in the 3D stage while it runs or when it failed
};

/* The board models before the first apply: one preview-only importer run
   per session. On failure the flat editor keeps working and the stage says
   why. */
async function ensurePreview() {
  if (boards.models?.shapes?.length || boards.previewTried) return;
  boards.previewTried = true;
  boards.previewNote = "Reading the board models from your disc…";
  redraw();
  try {
    const models = await call("boards_preview");
    boards.previewNote = "";
    if (models?.shapes?.length) boards.models = models;
    const data = await call("boards_state").catch(() => null);
    if (data) {
      boards.data = data;
      boards.stockList = data.stock ? await call("boards_stock_list").catch(() => null) : null;
    }
  } catch (e) {
    boards.previewNote = `No 3D view: ${e}`;
    boards.previewTried = false; // try again next time the tab opens
  }
  if (activeMain !== "boards") return;
  if (boards.open) {
    renderEditor();
  }
}

function setEditMode(mode) {
  if (mode === boards.editMode) return;
  boards.editMode = mode;
  localStorage.setItem("boardsEditMode", mode);
  view3d.key = null;
  renderEditor();
  if (mode === "3d") view3d.faceTo(boards.face);
}

/* ---- shapes ------------------------------------------------------------ */

/* The open design's shape from the importer's data; the standard board is
   known without it. */
function shapeOf(key) {
  const list = boards.models?.shapes || [];
  return list.find((x) => x.key === key) || (key === "standard" ? null : list.find((x) => x.key === "standard")) || null;
}

function shapeHeight(key) {
  if (key === "standard") return 304;
  const sh = shapeOf(key);
  return sh ? Math.round((BOARD.W * sh.width) / sh.length) : 304;
}

function curShapeKey() {
  return boards.open?.design.shape || "standard";
}

/* Switch the open design to a shape: the face gets that shape's width and
   the layers keep their place across it. */
function setShape(key) {
  const d = boards.open.design;
  const old = BOARD.H;
  const h = shapeHeight(key);
  d.shape = key;
  if (h !== old) {
    for (const face of Object.values(d.faces)) for (const l of face.layers) l.y *= h / old;
  }
  BOARD.H = h;
}

const curFace = () => boards.open.design.faces[boards.face];
const otherFaceName = () => (boards.face === "top" ? "base" : "top");
const selLayer = () => curFace().layers.find((l) => l.id === boards.selected) || null;

/* ---- drawing --------------------------------------------------------- */

function boardOutline(ctx, w, h) {
  const sh = curShapeKey() === "standard" ? null : shapeOf(curShapeKey());
  if (sh && sh.outline && sh.outline.length > 2) {
    // another shape: its top face's edge as the model has it
    ctx.beginPath();
    sh.outline.forEach(([x, y], i) => (i ? ctx.lineTo(x * w, y * h) : ctx.moveTo(x * w, y * h)));
    ctx.closePath();
    return;
  }
  // The standard model's outline as a closed smooth curve (Catmull-Rom
  // through its vertices), so nose and tail come out round as the game
  // shades them.
  const p = OUTLINE_POINTS.map(([x, y]) => [x * w, y * h]);
  const n = p.length;
  ctx.beginPath();
  ctx.moveTo(p[0][0], p[0][1]);
  for (let i = 0; i < n; i++) {
    const p0 = p[(i - 1 + n) % n];
    const p1 = p[i];
    const p2 = p[(i + 1) % n];
    const p3 = p[(i + 2) % n];
    ctx.bezierCurveTo(
      p1[0] + (p2[0] - p0[0]) / 6,
      p1[1] + (p2[1] - p0[1]) / 6,
      p2[0] - (p3[0] - p1[0]) / 6,
      p2[1] - (p3[1] - p1[1]) / 6,
      p2[0],
      p2[1],
    );
  }
  ctx.closePath();
}

function paintBackground(ctx, bg, w, h) {
  if (bg.type === "gradient") {
    const a = ((bg.angle || 0) * Math.PI) / 180;
    const dx = Math.cos(a);
    const dy = Math.sin(a);
    const half = Math.abs(dx) * (w / 2) + Math.abs(dy) * (h / 2);
    const g = ctx.createLinearGradient(w / 2 - dx * half, h / 2 - dy * half, w / 2 + dx * half, h / 2 + dy * half);
    g.addColorStop(0, bg.a);
    g.addColorStop(1, bg.b);
    ctx.fillStyle = g;
  } else {
    ctx.fillStyle = bg.a;
  }
  ctx.fillRect(0, 0, w, h);
}

function textFont(l) {
  return `${l.size}px "${l.font}"`;
}

/* Width of a text layer's line, with its letter spacing. */
function textWidth(ctx, l) {
  ctx.font = textFont(l);
  const chars = [...(l.text || " ")];
  return chars.reduce((s, c) => s + ctx.measureText(c).width, 0) + Math.max(0, chars.length - 1) * (l.spacing || 0);
}

/* A layer's box in its own (unrotated) coordinates: width and height. */
function layerSize(ctx, l) {
  if (l.kind === "text") return [Math.max(10, textWidth(ctx, l)), l.size * 1.15];
  if (l.kind === "image") {
    const img = boards.images.get(l.asset);
    const ratio = img && img.naturalWidth ? img.naturalHeight / img.naturalWidth : l.ratio || 1;
    return [l.w, l.w * ratio];
  }
  return [l.w, l.w];
}

function paintLayer(ctx, l) {
  if (l.hidden) return;
  ctx.save();
  ctx.translate(l.x, l.y);
  ctx.rotate(((l.rot || 0) * Math.PI) / 180);
  if (l.flip) ctx.scale(-1, 1);
  ctx.globalAlpha = l.opacity ?? 1;
  if (l.kind === "image") {
    const img = boards.images.get(l.asset);
    const [w, h] = layerSize(ctx, l);
    if (img && img.complete && img.naturalWidth) ctx.drawImage(img, -w / 2, -h / 2, w, h);
  } else if (l.kind === "sticker") {
    const k = l.w / 100;
    ctx.scale(k, k);
    ctx.translate(-50, -50);
    const p = stickerPath(l.sticker);
    if (l.outline > 0) {
      ctx.lineJoin = "round";
      ctx.lineWidth = (l.outline * 2) / k;
      ctx.strokeStyle = l.stroke;
      ctx.stroke(p);
    }
    ctx.fillStyle = l.fill;
    ctx.fill(p, "nonzero");
  } else if (l.kind === "text") {
    ctx.font = textFont(l);
    ctx.textBaseline = "middle";
    ctx.textAlign = "left";
    const chars = [...(l.text || "")];
    const total = textWidth(ctx, l);
    let x = -total / 2;
    const y = l.size * 0.04;
    const pass = (stroke) => {
      let cx = x;
      chars.forEach((c) => {
        if (stroke) ctx.strokeText(c, cx, y);
        else ctx.fillText(c, cx, y);
        cx += ctx.measureText(c).width + (l.spacing || 0);
      });
    };
    if (l.outline > 0) {
      ctx.lineJoin = "round";
      ctx.lineWidth = l.outline * 2;
      ctx.strokeStyle = l.stroke;
      pass(true);
    }
    ctx.fillStyle = l.fill;
    pass(false);
  }
  ctx.restore();
}

function paintFace(ctx, face, w = BOARD.W, h = BOARD.H) {
  ctx.save();
  ctx.scale(w / BOARD.W, h / BOARD.H);
  paintBackground(ctx, face.bg, BOARD.W, BOARD.H);
  face.layers.forEach((l) => paintLayer(ctx, l));
  ctx.restore();
}

/* A face as the importer takes it: lying, nose left, EXPORT_W long and the
   shape's width; painted at twice that and halved for a smooth average. */
function facePicture(face) {
  const w = EXPORT_W;
  const h = Math.max(16, Math.round((EXPORT_W * BOARD.H) / BOARD.W));
  const big = document.createElement("canvas");
  big.width = w * 2;
  big.height = h * 2;
  paintFace(big.getContext("2d"), face, w * 2, h * 2);
  const out = document.createElement("canvas");
  out.width = w;
  out.height = h;
  const c = out.getContext("2d");
  c.imageSmoothingQuality = "high";
  c.drawImage(big, 0, 0, w, h);
  return out;
}

/* A face at the texture's resolution on the shape's model: what the game
   can show of it. */
function faceAtGameSize(face) {
  const sh = shapeOf(curShapeKey());
  const [tw, th] = sh?.texels || [BOARD.TEX_H, BOARD.TEX_W];
  let src = facePicture(face);
  while (src.width / 2 >= tw * 1.5) {
    const next = document.createElement("canvas");
    next.width = Math.round(src.width / 2);
    next.height = Math.max(1, Math.round(src.height / 2));
    const c = next.getContext("2d");
    c.imageSmoothingQuality = "high";
    c.drawImage(src, 0, 0, next.width, next.height);
    src = next;
  }
  const out = document.createElement("canvas");
  out.width = tw;
  out.height = th;
  const c = out.getContext("2d");
  c.imageSmoothingQuality = "high";
  c.drawImage(src, 0, 0, tw, th);
  return out;
}

/* A game face (48 × 128, nose up) lying down as the editor shows it. */
function lyingFromTexture(img, sx, mirror) {
  const v = document.createElement("canvas");
  v.width = BOARD.TEX_W;
  v.height = BOARD.TEX_H;
  const vc = v.getContext("2d");
  if (mirror) {
    vc.translate(BOARD.TEX_W, 0);
    vc.scale(-1, 1);
  }
  vc.drawImage(img, sx, 0, BOARD.TEX_W, BOARD.TEX_H, 0, 0, BOARD.TEX_W, BOARD.TEX_H);
  const out = document.createElement("canvas");
  out.width = BOARD.TEX_H;
  out.height = BOARD.TEX_W;
  const c = out.getContext("2d");
  c.translate(0, BOARD.TEX_W);
  c.rotate(-Math.PI / 2);
  c.drawImage(v, 0, 0);
  return out;
}

function base64Of(canvas) {
  const d = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
  let s = "";
  for (let i = 0; i < d.length; i += 0x8000) s += String.fromCharCode.apply(null, d.subarray(i, i + 0x8000));
  return btoa(s);
}

/* ---- the editor canvas ----------------------------------------------- */

const HANDLE = 9; // css px
/* The canvas reaches this far past the board on every side, so handles of
   a layer at the edge stay in reach. */
const PAD = 90;
const CANVAS_W = BOARD.W + 2 * PAD;
const canvasH = () => BOARD.H + 2 * PAD;

/* Where a layer's rotate handle sits, in its own coordinates: above it,
   else below, else to its right, whichever stays on the canvas. */
function rotateHandle(l, w, h, u) {
  const a = ((l.rot || 0) * Math.PI) / 180;
  const inside = ([x, y]) => {
    const gx = l.x + x * Math.cos(a) - y * Math.sin(a);
    const gy = l.y + x * Math.sin(a) + y * Math.cos(a);
    const m = 12 * u;
    return gx > -PAD + m && gx < BOARD.W + PAD - m && gy > -PAD + m && gy < BOARD.H + PAD - m;
  };
  const off = 26 * u;
  const spots = [[0, -h / 2 - off], [0, h / 2 + off], [w / 2 + off, 0], [-w / 2 - off, 0]];
  return spots.find(inside) || spots[0];
}

function canvasScale(cv) {
  return CANVAS_W / cv.clientWidth; // units per css pixel
}

function drawEditor() {
  const cv = document.querySelector(".bd-canvas");
  if (!cv || !boards.open) return;
  const ctx = cv.getContext("2d");
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, cv.width, cv.height);
  const k = cv.width / CANVAS_W;
  ctx.scale(k, k);
  ctx.translate(PAD, PAD);
  // outside the board: the texture is still painted, dimmed
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, 0, BOARD.W, BOARD.H);
  ctx.clip();
  ctx.globalAlpha = 0.28;
  paintFace(ctx, curFace());
  ctx.restore();
  ctx.save();
  boardOutline(ctx, BOARD.W, BOARD.H);
  ctx.clip();
  paintFace(ctx, curFace());
  ctx.restore();
  boardOutline(ctx, BOARD.W, BOARD.H);
  ctx.lineWidth = 3;
  ctx.strokeStyle = "rgba(3, 22, 43, 0.55)";
  ctx.stroke();
  // guides from the last drag
  if (boards.guides) {
    ctx.save();
    ctx.setLineDash([12, 10]);
    ctx.strokeStyle = "#ee6a11";
    ctx.lineWidth = 3;
    if (boards.guides.x) {
      ctx.beginPath();
      ctx.moveTo(BOARD.W / 2, 0);
      ctx.lineTo(BOARD.W / 2, BOARD.H);
      ctx.stroke();
    }
    if (boards.guides.y) {
      ctx.beginPath();
      ctx.moveTo(0, BOARD.H / 2);
      ctx.lineTo(BOARD.W, BOARD.H / 2);
      ctx.stroke();
    }
    ctx.restore();
  }
  const l = selLayer();
  if (l && !l.hidden) {
    const u = canvasScale(cv);
    const [w, h] = layerSize(ctx, l);
    ctx.save();
    ctx.translate(l.x, l.y);
    ctx.rotate(((l.rot || 0) * Math.PI) / 180);
    ctx.lineWidth = 2 * u;
    ctx.strokeStyle = "#ee6a11";
    ctx.setLineDash([6 * u, 4 * u]);
    ctx.strokeRect(-w / 2, -h / 2, w, h);
    ctx.setLineDash([]);
    const [rx, ry] = rotateHandle(l, w, h, u);
    ctx.beginPath();
    ctx.moveTo(Math.sign(rx) * (w / 2), Math.sign(ry) * (h / 2));
    ctx.lineTo(rx, ry);
    ctx.stroke();
    const dot = (x, y) => {
      ctx.beginPath();
      ctx.arc(x, y, HANDLE * u * 0.75, 0, Math.PI * 2);
      ctx.fillStyle = "#fff";
      ctx.fill();
      ctx.lineWidth = 2.5 * u;
      ctx.strokeStyle = "#ee6a11";
      ctx.stroke();
    };
    dot(w / 2, h / 2);
    dot(rx, ry);
    ctx.restore();
  }
}

function drawPreviews() {
  if (!boards.open) return;
  const msg = document.querySelector(".bd-3d-msg");
  if (msg) {
    msg.textContent = boards.previewNote;
    msg.hidden = !boards.previewNote;
  }
  const cv = document.querySelector(".bd-3d");
  if (cv && view3d.draw(cv)) return;
  // no WebGL: the faces flat, at the game's resolution
  document.querySelectorAll("[data-preview]").forEach((pc) => {
    const small = faceAtGameSize(boards.open.design.faces[pc.dataset.preview]);
    pc.height = Math.round((pc.width * BOARD.H) / BOARD.W);
    const ctx = pc.getContext("2d");
    ctx.clearRect(0, 0, pc.width, pc.height);
    ctx.save();
    boardOutline(ctx, pc.width, pc.height);
    ctx.clip();
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(small, 0, 0, pc.width, pc.height);
    ctx.restore();
  });
}

/* ---- the 3D view -------------------------------------------------------- */

/* The board turning in 3D, as in the game's Equip Gear screen: the shape's
   triangles from the importer, the faces at the texture's resolution on
   that model, the bindings from the shape's own texture (tinted like the
   importer does). WebGL 1; without it the editor shows the faces flat. */
const view3d = {
  yaw: Math.PI - 0.55, // nose to the upper left, as the editor lays it
  pitch: 0.85,
  spin: true,
  cv: null,
  gl: null,
  prog: null,
  key: null, // shape whose triangles are in the buffers
  count: 0,
  buf: null,
  tex: {},
  hwKey: null,
  raf: 0,
  last: 0,
  drag: null,

  setup(cv) {
    if (this.cv === cv && this.gl) return true;
    const gl = cv.getContext("webgl", { antialias: true, premultipliedAlpha: false });
    if (!gl) return false;
    const vs = `attribute vec3 aPos; attribute vec2 aUv; attribute float aLayer; attribute vec3 aNrm;
      uniform mat4 uMvp; uniform mat3 uRot; varying vec2 vUv; varying float vLayer; varying float vShade;
      void main() { gl_Position = uMvp * vec4(aPos, 1.0); vUv = aUv; vLayer = aLayer;
        vec3 n = normalize(uRot * aNrm); vec3 l = normalize(vec3(-0.35, 0.55, 0.75));
        vShade = 0.5 + 0.5 * abs(dot(n, l)); }`;
    const fs = `precision mediump float; varying vec2 vUv; varying float vLayer; varying float vShade;
      uniform sampler2D uTop; uniform sampler2D uBase; uniform sampler2D uHw; uniform vec3 uTint; uniform float uTintOn;
      void main() { vec4 c;
        if (vLayer < 0.5) c = texture2D(uTop, vUv);
        else if (vLayer < 1.5) c = texture2D(uBase, vUv);
        else { c = texture2D(uHw, vUv);
          if (uTintOn > 0.5) { float l = dot(c.rgb, vec3(0.299, 0.587, 0.114));
            c.rgb = l < 0.5 ? uTint * (l * 2.0) : uTint + (1.0 - uTint) * (l * 2.0 - 1.0); } }
        gl_FragColor = vec4(c.rgb * vShade, 1.0); }`;
    const shader = (type, src) => {
      const sh = gl.createShader(type);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      return gl.getShaderParameter(sh, gl.COMPILE_STATUS) ? sh : null;
    };
    const v = shader(gl.VERTEX_SHADER, vs);
    const f = shader(gl.FRAGMENT_SHADER, fs);
    if (!v || !f) return false;
    const prog = gl.createProgram();
    gl.attachShader(prog, v);
    gl.attachShader(prog, f);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return false;
    Object.assign(this, { cv, gl, prog, key: null, tex: {}, hwKey: null, buf: gl.createBuffer() });
    return true;
  },

  /* Interleaved: position 3, uv 2, layer 1 (0 top, 1 base, 2 hardware), normal 3. */
  geometry(sh) {
    const out = [];
    const push = (p, uv, layer) => {
      const [a, b, c] = p;
      const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
      const w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
      const n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
      const len = Math.hypot(...n) || 1;
      for (let i = 0; i < 3; i++) out.push(...p[i], ...uv[i], layer, n[0] / len, n[1] / len, n[2] / len);
    };
    for (const t of sh.deck) {
      const p = [0, 1, 2].map((i) => t.slice(i * 6, i * 6 + 3));
      const uv = [0, 1, 2].map((i) => t.slice(i * 6 + 3, i * 6 + 5));
      push(p, uv, t[5] === 2 ? 1 : 0);
    }
    for (const t of sh.hardware) {
      const p = [0, 1, 2].map((i) => t.slice(i * 5, i * 5 + 3));
      const uv = [0, 1, 2].map((i) => t.slice(i * 5 + 3, i * 5 + 5));
      push(p, uv, 2);
    }
    return new Float32Array(out);
  },

  upload(name, source) {
    const gl = this.gl;
    let t = this.tex[name];
    if (!t) {
      t = this.tex[name] = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    }
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
  },

  /* New faces or shape: upload them and draw. False without WebGL or the
     importer's shapes (the caller then shows the faces flat). */
  draw(cv) {
    const sh = shapeOf(curShapeKey());
    const flat = document.querySelector(".bd-flat");
    const fig = document.querySelector(".bd-3d-fig");
    const ok = !!(sh && sh.deck && this.setup(cv));
    if (flat) flat.hidden = ok;
    if (fig) fig.hidden = !ok;
    if (!ok) return false;
    const gl = this.gl;
    if (this.key !== sh.key) {
      const data = this.geometry(sh);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.buf);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      this.count = data.length / 9;
      this.key = sh.key;
      this.size = Math.max(sh.length, sh.width * 2);
      // the corners the view is fitted to (see render): every vertex
      this.points = data.filter((_, i) => i % 9 < 3);
    }
    this.upload("top", faceAtGameSize(boards.open.design.faces.top));
    this.upload("base", faceAtGameSize(boards.open.design.faces.base));
    if (this.hwKey !== sh.key) {
      this.hwKey = sh.key;
      const blank = document.createElement("canvas");
      blank.width = blank.height = 2;
      this.upload("hw", blank);
      if (sh.texture)
        loadImage(sh.texture)
          .then((img) => {
            if (this.hwKey === sh.key && this.gl === gl) {
              this.upload("hw", img);
              this.render();
            }
          })
          .catch(() => {}); // without it the bindings stay plain
    }
    this.render();
    this.animate();
    return true;
  },

  render() {
    const gl = this.gl;
    const cv = this.cv;
    if (!gl || !cv || !cv.isConnected || !this.count) return;
    gl.viewport(0, 0, cv.width, cv.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.useProgram(this.prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buf);
    const attr = (name, n, off) => {
      const loc = gl.getAttribLocation(this.prog, name);
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, n, gl.FLOAT, false, 36, off * 4);
    };
    attr("aPos", 3, 0);
    attr("aUv", 2, 3);
    attr("aLayer", 1, 5);
    attr("aNrm", 3, 6);
    // model: z up, x along; turn about z (yaw), tilt towards the viewer (pitch)
    const cy = Math.cos(this.yaw), sy = Math.sin(this.yaw);
    const cp = Math.cos(this.pitch), sp = Math.sin(this.pitch);
    // view axes: screen x, screen y, depth (towards the viewer)
    const rot = [
      [cy, -sy, 0],
      [sy * sp, cy * sp, cp],
      [-sy * cp, -cy * cp, sp],
    ];
    // camera `dist` in front, looking at the middle; clip = P · (rot · k·p − dist·ẑ)
    const k = 1.75 / this.size;
    const dist = 3.2;
    // Shrink the view only when the board, turned as it is now, would run
    // past an edge of the canvas (nose up on a wide canvas): lying across
    // it keeps its size.
    let reach = 0;
    const pts = this.points || [];
    const fy0 = 4.4;
    const fx0 = fy0 / (cv.width / cv.height);
    for (let i = 0; i < pts.length; i += 3) {
      const x = pts[i] * k, y = pts[i + 1] * k, z = pts[i + 2] * k;
      const w = Math.max(0.2, dist - (rot[2][0] * x + rot[2][1] * y + rot[2][2] * z));
      reach = Math.max(
        reach,
        Math.abs(fx0 * (rot[0][0] * x + rot[0][1] * y + rot[0][2] * z)) / w,
        Math.abs(fy0 * (rot[1][0] * x + rot[1][1] * y + rot[1][2] * z)) / w,
      );
    }
    const fit = Math.min(1, 0.92 / Math.max(reach, 1e-6));
    const fy = fy0 * fit;
    const fx = fx0 * fit;
    const near = 0.1;
    const far = 10;
    const A = (far + near) / (near - far);
    const B = (2 * far * near) / (near - far);
    const m = new Float32Array(16); // column-major
    for (let c = 0; c < 3; c++) {
      m[c * 4 + 0] = fx * k * rot[0][c];
      m[c * 4 + 1] = fy * k * rot[1][c];
      m[c * 4 + 2] = A * k * rot[2][c];
      m[c * 4 + 3] = -k * rot[2][c];
    }
    m[14] = -A * dist + B;
    m[15] = dist;
    this.cam = { rot, k, dist, fx, fy };
    gl.uniformMatrix4fv(gl.getUniformLocation(this.prog, "uMvp"), false, m);
    gl.uniformMatrix3fv(gl.getUniformLocation(this.prog, "uRot"), false, new Float32Array([
      rot[0][0], rot[1][0], rot[2][0], rot[0][1], rot[1][1], rot[2][1], rot[0][2], rot[1][2], rot[2][2],
    ]));
    ["top", "base", "hw"].forEach((name, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, this.tex[name]);
      gl.uniform1i(gl.getUniformLocation(this.prog, { top: "uTop", base: "uBase", hw: "uHw" }[name]), i);
    });
    const tint = boards.open?.design.bindings || "";
    const rgb = tint ? [1, 3, 5].map((i) => parseInt(tint.slice(i, i + 2), 16) / 255) : [1, 1, 1];
    gl.uniform3fv(gl.getUniformLocation(this.prog, "uTint"), rgb);
    gl.uniform1f(gl.getUniformLocation(this.prog, "uTintOn"), tint ? 1 : 0);
    gl.drawArrays(gl.TRIANGLES, 0, this.count);
    this.overlay();
  },

  /* ---- editing on the board (edit mode "3d") ---- */

  /* The ray under a pointer, in model space: from the camera through the
     pixel. Inverse of render()'s projection (rot is orthonormal). */
  rayAt(clientX, clientY) {
    const c = this.cam;
    const r = this.cv?.getBoundingClientRect();
    if (!c || !r || !r.width || !r.height) return null;
    const nx = ((clientX - r.left) / r.width) * 2 - 1;
    const ny = 1 - ((clientY - r.top) / r.height) * 2;
    const back = (v) => [0, 1, 2].map((j) => c.rot[0][j] * v[0] + c.rot[1][j] * v[1] + c.rot[2][j] * v[2]);
    return { o: back([0, 0, c.dist]).map((x) => x / c.k), d: back([nx / c.fx, ny / c.fy, -1]) };
  },

  /* The face point under a pointer, in editor units, or null off the board. */
  designAt(clientX, clientY) {
    const sh = shapeOf(curShapeKey());
    const ray = sh?.deck && this.rayAt(clientX, clientY);
    const hit = ray && pickDesignPoint(sh.deck, ray.o, ray.d);
    if (!hit) return null;
    return { x: hit.a * BOARD.W, y: hit.b * BOARD.H, face: hit.face === 2 ? "base" : "top" };
  },

  /* A face point on the model: the deck triangle whose face coordinates
     hold it (outside the board: the nearest one, extended). */
  modelAt(x, y, face) {
    const sh = shapeOf(curShapeKey());
    if (!sh?.deck) return null;
    const a = x / BOARD.W;
    const b = y / BOARD.H;
    const side = face === "base" ? 2 : 1;
    let best = null;
    for (const t of sh.deck) {
      if (t[5] !== side) continue;
      const [a0, b0, a1, b1, a2, b2] = [t[3], t[4], t[9], t[10], t[15], t[16]];
      const det = (a1 - a0) * (b2 - b0) - (a2 - a0) * (b1 - b0);
      if (Math.abs(det) < 1e-9) continue;
      const w1 = ((a - a0) * (b2 - b0) - (a2 - a0) * (b - b0)) / det;
      const w2 = ((a1 - a0) * (b - b0) - (a - a0) * (b1 - b0)) / det;
      const w0 = 1 - w1 - w2;
      const score = Math.min(w0, w1, w2);
      if (!best || score > best.score) best = { score, w: [w0, w1, w2], t };
      if (score >= 0) break;
    }
    if (!best) return null;
    const { w, t } = best;
    return [0, 1, 2].map((i) => w[0] * t[i] + w[1] * t[6 + i] + w[2] * t[12 + i]);
  },

  /* The face point under a pointer on the plane of a face at height z0:
     works beside the board too (extended from the nearest deck triangle),
     so a drag never sticks at the board's edge. */
  planeAt(clientX, clientY, face, z0) {
    const sh = shapeOf(curShapeKey());
    const ray = sh?.deck && this.rayAt(clientX, clientY);
    if (!ray || Math.abs(ray.d[2]) < 1e-6) return null;
    const t = (z0 - ray.o[2]) / ray.d[2];
    if (t <= 0) return null;
    const px = ray.o[0] + t * ray.d[0];
    const py = ray.o[1] + t * ray.d[1];
    const side = face === "base" ? 2 : 1;
    let best = null;
    for (const tr of sh.deck) {
      if (tr[5] !== side) continue;
      const [x0, y0, x1, y1, x2, y2] = [tr[0], tr[1], tr[6], tr[7], tr[12], tr[13]];
      const det = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
      if (Math.abs(det) < 1e-9) continue;
      const w1 = ((px - x0) * (y2 - y0) - (x2 - x0) * (py - y0)) / det;
      const w2 = ((x1 - x0) * (py - y0) - (px - x0) * (y1 - y0)) / det;
      const w0 = 1 - w1 - w2;
      const score = Math.min(w0, w1, w2);
      if (!best || score > best.score) best = { score, w: [w0, w1, w2], tr };
      if (score >= 0) break;
    }
    if (!best) return null;
    const { w, tr } = best;
    return {
      x: (w[0] * tr[3] + w[1] * tr[9] + w[2] * tr[15]) * BOARD.W,
      y: (w[0] * tr[4] + w[1] * tr[10] + w[2] * tr[16]) * BOARD.H,
    };
  },

  /* A model point on the canvas, in css pixels from its top left. */
  project(pos) {
    const c = this.cam;
    const r = this.cv?.getBoundingClientRect();
    if (!c || !pos || !r) return null;
    const v = c.rot.map((row) => c.k * (row[0] * pos[0] + row[1] * pos[1] + row[2] * pos[2]));
    const w = c.dist - v[2];
    if (w <= 0.01) return null;
    return [((c.fx * v[0]) / w + 1) * 0.5 * r.width, (1 - (c.fy * v[1]) / w) * 0.5 * r.height];
  },

  screenOf(x, y) {
    return this.project(this.modelAt(x, y, boards.face));
  },

  /* Editor units per css pixel along the board as it is shown now. */
  unitsPerPx() {
    const a = this.screenOf(0, BOARD.H / 2);
    const b = this.screenOf(BOARD.W, BOARD.H / 2);
    const px = a && b ? Math.hypot(b[0] - a[0], b[1] - a[1]) : 0;
    return Math.max(0.5, Math.min(20, px ? BOARD.W / px : 4));
  },

  /* The selected layer's box and handles over the 3D board, and where the
     handles are for hit tests. */
  overlay() {
    const cv = this.cv;
    const ov = cv?.parentElement?.querySelector(".bd-3d-over");
    this.handles = null;
    if (!ov) return;
    const r = cv.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const W = Math.round(r.width * dpr);
    const H = Math.round(r.height * dpr);
    if (ov.width !== W || ov.height !== H) {
      ov.width = W;
      ov.height = H;
    }
    const ctx = ov.getContext("2d");
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, W, H);
    if (boards.editMode !== "3d" || !boards.open) return;
    const l = selLayer();
    const meas = document.querySelector(".bd-canvas");
    if (!l || l.hidden || !meas) return;
    // the layer's middle must be on the side we see
    const mid = this.screenOf(l.x, l.y);
    const seen = mid && this.designAt(r.left + mid[0], r.top + mid[1]);
    if (!seen || seen.face !== boards.face) return;
    const u = this.unitsPerPx();
    const [w, h] = layerSize(meas.getContext("2d"), l);
    const a = ((l.rot || 0) * Math.PI) / 180;
    const at = ([x, y]) => this.screenOf(l.x + x * Math.cos(a) - y * Math.sin(a), l.y + x * Math.sin(a) + y * Math.cos(a));
    const box = [[-w / 2, -h / 2], [w / 2, -h / 2], [w / 2, h / 2], [-w / 2, h / 2]].map(at);
    if (box.some((p) => !p)) return;
    const scale = box[2];
    const rotate = at(rotateHandle(l, w, h, u));
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = "#ff9420";
    ctx.setLineDash([6, 4]);
    ctx.beginPath();
    box.forEach((p, i) => (i ? ctx.lineTo(...p) : ctx.moveTo(...p)));
    ctx.closePath();
    ctx.stroke();
    ctx.setLineDash([]);
    for (const p of [scale, rotate]) {
      if (!p) continue;
      ctx.beginPath();
      ctx.arc(p[0], p[1], HANDLE * 0.75, 0, Math.PI * 2);
      ctx.fillStyle = "#fff";
      ctx.fill();
      ctx.stroke();
    }
    this.handles = { scale, rotate };
  },

  handleAt(clientX, clientY) {
    const r = this.cv?.getBoundingClientRect();
    if (!this.handles || !r) return null;
    const x = clientX - r.left;
    const y = clientY - r.top;
    for (const name of ["scale", "rotate"]) {
      const p = this.handles[name];
      if (p && Math.hypot(x - p[0], y - p[1]) <= HANDLE * 1.4) return name;
    }
    return null;
  },

  /* Pointer down in 3D editing: a handle of the selected layer, or a layer
     on the board, starts an edit (true). Off the board nothing changes and
     the view turns as usual (false). */
  editDown(e) {
    const cv = this.cv;
    const meas = document.querySelector(".bd-canvas");
    if (!meas) return false;
    cv.focus({ preventScroll: true });
    const u = this.unitsPerPx();
    const handle = this.handleAt(e.clientX, e.clientY);
    let l = selLayer();
    const p = this.designAt(e.clientX, e.clientY);
    if (!handle) {
      if (!p) return false;
      boards.lastPoint = p;
      if (p.face !== boards.face) {
        boards.face = p.face;
        boards.selected = null;
        renderEditorParts();
      }
      l = hitTest(meas, [p.x, p.y]);
      boards.selected = l ? l.id : null;
      renderInspector();
      if (!l) {
        redraw();
        return false; // the board itself: turn it
      }
    }
    const z = this.modelAt(l.x, l.y, boards.face)?.[2] ?? 0;
    const q = this.planeAt(e.clientX, e.clientY, boards.face, z);
    const start = q ? [q.x, q.y] : [l.x, l.y];
    this.edit = beginLayerDrag(meas.getContext("2d"), l, handle || "move", start, u);
    Object.assign(this.edit, { last: start, u, z });
    // hold the view still while editing: a turning board moves the layer
    this.stopSpin();
    redraw();
    return true;
  },

  editMove(e) {
    const l = selLayer();
    if (!l) return;
    const q = this.planeAt(e.clientX, e.clientY, boards.face, this.edit.z);
    // the pointer above the horizon: keep the last good point
    const pt = q ? [q.x, q.y] : this.edit.last;
    this.edit.last = pt;
    applyLayerDrag(this.edit, l, pt, e, this.edit.u);
    redraw();
    syncInspectorNumbers();
  },

  hover(e) {
    const h = this.handleAt(e.clientX, e.clientY);
    if (h) {
      this.cv.style.cursor = h === "scale" ? "nwse-resize" : "grab";
      return;
    }
    const p = this.designAt(e.clientX, e.clientY);
    const meas = document.querySelector(".bd-canvas");
    const over = p && p.face === boards.face && meas && hitTest(meas, [p.x, p.y]);
    this.cv.style.cursor = over ? "move" : "";
  },

  stopSpin() {
    if (!this.spin) return;
    this.spin = false;
    document.querySelector('.bd-3d-fig [data-view="spin"]')?.setAttribute("aria-pressed", "false");
  },

  /* Turn to face a side (≤ 300 ms) and stop spinning: for editing. */
  faceTo(face) {
    this.stopSpin();
    const ty = Math.PI + Math.round((this.yaw - Math.PI) / (2 * Math.PI)) * 2 * Math.PI;
    const tp = face === "base" ? -1.25 : 1.25;
    const y0 = this.yaw;
    const p0 = this.pitch;
    const t0 = performance.now();
    cancelAnimationFrame(this.ease || 0);
    const step = (now) => {
      const f = Math.min(1, (now - t0) / 280);
      const e = 1 - (1 - f) ** 3;
      this.yaw = y0 + (ty - y0) * e;
      this.pitch = p0 + (tp - p0) * e;
      this.render();
      this.ease = f < 1 ? requestAnimationFrame(step) : 0;
    };
    this.ease = requestAnimationFrame(step);
  },

  animate() {
    if (this.raf || !this.spin) return;
    this.last = performance.now();
    const step = (now) => {
      this.raf = 0;
      if (!this.spin || !this.cv || !this.cv.isConnected || document.hidden) return;
      if (!this.drag) this.yaw += ((now - this.last) / 1000) * 0.45;
      this.last = now;
      this.render();
      this.raf = requestAnimationFrame(step);
    };
    this.raf = requestAnimationFrame(step);
  },

  bind(cv) {
    if (!cv) return;
    cv.addEventListener("pointerdown", (e) => {
      cv.setPointerCapture(e.pointerId);
      if (boards.editMode === "3d" && boards.open && this.editDown(e)) return;
      this.drag = { x: e.clientX, y: e.clientY, yaw: this.yaw, pitch: this.pitch };
    });
    cv.addEventListener("pointermove", (e) => {
      if (this.edit) return this.editMove(e);
      if (!this.drag) {
        if (boards.editMode === "3d" && boards.open) this.hover(e);
        return;
      }
      this.yaw = this.drag.yaw + (e.clientX - this.drag.x) * 0.01;
      this.pitch = Math.max(-1.45, Math.min(1.45, this.drag.pitch + (e.clientY - this.drag.y) * 0.01));
      this.render();
    });
    const end = () => {
      this.drag = null;
      if (!this.edit) return;
      if (this.edit.moved) changed();
      this.edit = null;
      boards.guides = null;
      redraw();
    };
    cv.addEventListener("pointerup", end);
    cv.addEventListener("pointercancel", end);
    cv.addEventListener("keydown", (e) => boards.editMode === "3d" && layerKeys(e));
    const fig = cv.closest("figure");
    fig.querySelectorAll("[data-view]").forEach((b) =>
      b.addEventListener("click", () => {
        const v = b.dataset.view;
        if (v === "spin") {
          this.spin = !this.spin;
          b.setAttribute("aria-pressed", String(this.spin));
          this.animate();
          return;
        }
        this.yaw = Math.PI; // nose left, as in the editor
        this.pitch = v === "top" ? 1.25 : -1.25;
        this.render();
      }),
    );
  },
};

let drawQueued = false;
function redraw() {
  if (drawQueued) return;
  drawQueued = true;
  requestAnimationFrame(() => {
    drawQueued = false;
    drawEditor();
    drawPreviews();
  });
}

/* Pointer position in face units. */
function facePoint(cv, e) {
  const r = cv.getBoundingClientRect();
  return [((e.clientX - r.left) / r.width) * CANVAS_W - PAD, ((e.clientY - r.top) / r.height) * canvasH() - PAD];
}

function toLocal(l, [px, py]) {
  const a = (-(l.rot || 0) * Math.PI) / 180;
  const dx = px - l.x;
  const dy = py - l.y;
  return [dx * Math.cos(a) - dy * Math.sin(a), dx * Math.sin(a) + dy * Math.cos(a)];
}

function hitTest(cv, p) {
  const ctx = cv.getContext("2d");
  const layers = curFace().layers;
  for (let i = layers.length - 1; i >= 0; i--) {
    const l = layers[i];
    if (l.hidden) continue;
    const [w, h] = layerSize(ctx, l);
    const [x, y] = toLocal(l, p);
    if (Math.abs(x) <= w / 2 && Math.abs(y) <= h / 2) return l;
  }
  return null;
}

function handleAt(cv, p) {
  const l = selLayer();
  if (!l || l.hidden) return null;
  const u = canvasScale(cv);
  const [w, h] = layerSize(cv.getContext("2d"), l);
  const [x, y] = toLocal(l, p);
  const near = (hx, hy) => Math.hypot(x - hx, y - hy) <= HANDLE * u * 1.4;
  if (near(w / 2, h / 2)) return "scale";
  const [rx, ry] = rotateHandle(l, w, h, u);
  if (near(rx, ry)) return "rotate";
  return null;
}

/* A drag on a layer: move, scale or rotate. `p` is in face units; `u` is
   face units per css pixel where the pointer is (flat canvas or 3D board). */
function beginLayerDrag(ctx, l, mode, p, u) {
  const [w, h] = layerSize(ctx, l);
  const [rx, ry] = rotateHandle(l, w, h, u);
  return {
    mode,
    start: p,
    orig: { ...l },
    size: l.kind === "text" ? l.size : l.w,
    reach: Math.hypot(w / 2, h / 2),
    handleAngle: (Math.atan2(ry, rx) * 180) / Math.PI,
    moved: false,
  };
}

function applyLayerDrag(drag, l, p, e, u) {
  drag.moved = true;
  if (drag.mode === "move") {
    let x = drag.orig.x + p[0] - drag.start[0];
    let y = drag.orig.y + p[1] - drag.start[1];
    const snap = 8 * u;
    boards.guides = { x: Math.abs(x - BOARD.W / 2) < snap, y: Math.abs(y - BOARD.H / 2) < snap };
    if (boards.guides.x && !e.altKey) x = BOARD.W / 2;
    if (boards.guides.y && !e.altKey) y = BOARD.H / 2;
    l.x = Math.round(x);
    l.y = Math.round(y);
  } else if (drag.mode === "scale") {
    const d = Math.hypot(p[0] - l.x, p[1] - l.y);
    const f = Math.max(0.05, d / Math.max(1, drag.reach));
    if (l.kind === "text") l.size = Math.max(20, Math.min(600, Math.round(drag.size * f)));
    else l.w = Math.max(20, Math.min(4000, Math.round(drag.size * f)));
  } else if (drag.mode === "rotate") {
    // the angle of the pointer less the handle's own angle on the layer
    let a = (Math.atan2(p[1] - l.y, p[0] - l.x) * 180) / Math.PI - drag.handleAngle;
    if (e.shiftKey) a = Math.round(a / 15) * 15;
    a = ((a + 540) % 360) - 180;
    l.rot = Math.round(a);
  }
}

/* Delete and arrow keys on the selected layer (flat canvas and 3D board). */
function layerKeys(e) {
  const l = selLayer();
  if ((e.key === "Delete" || e.key === "Backspace") && l) {
    e.preventDefault();
    removeLayer(l.id);
    return;
  }
  const step = e.shiftKey ? 50 : 10;
  const moves = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
  if (l && moves[e.key]) {
    e.preventDefault();
    l.x += moves[e.key][0];
    l.y += moves[e.key][1];
    changed();
    redraw();
    syncInspectorNumbers();
  }
}

function bindCanvas(cv) {
  let drag = null;
  cv.addEventListener("pointerdown", (e) => {
    cv.focus();
    const p = facePoint(cv, e);
    const handle = handleAt(cv, p);
    let l = selLayer();
    if (!handle) {
      l = hitTest(cv, p);
      boards.selected = l ? l.id : null;
      renderInspector();
    }
    if (!l) {
      redraw();
      return;
    }
    cv.setPointerCapture(e.pointerId);
    drag = beginLayerDrag(cv.getContext("2d"), l, handle || "move", p, canvasScale(cv));
    redraw();
  });
  cv.addEventListener("pointermove", (e) => {
    const p = facePoint(cv, e);
    if (!drag) {
      const h = handleAt(cv, p);
      cv.style.cursor = h === "scale" ? "nwse-resize" : h === "rotate" ? "grab" : hitTest(cv, p) ? "move" : "default";
      return;
    }
    const l = selLayer();
    if (!l) return;
    applyLayerDrag(drag, l, p, e, canvasScale(cv));
    redraw();
    syncInspectorNumbers();
  });
  const end = () => {
    if (drag && drag.moved) changed();
    drag = null;
    boards.guides = null;
    redraw();
  };
  cv.addEventListener("pointerup", end);
  cv.addEventListener("pointercancel", end);
  cv.addEventListener("keydown", layerKeys);
}

/* ---- history and saving ---------------------------------------------- */

const snapshot = () => JSON.stringify(boards.open.design);

function changed({ history = true } = {}) {
  if (!boards.open) return;
  if (history) {
    const now = snapshot();
    if (boards.undo[boards.undo.length - 1] !== now) {
      boards.undo.push(now);
      if (boards.undo.length > 120) boards.undo.shift();
      boards.redo = [];
    }
  }
  boards.dirty = true;
  setSaveNote("Saving…");
  clearTimeout(boards.saveTimer);
  boards.saveTimer = setTimeout(saveDesign, 700);
  syncUndoButtons();
}

function undoStep(dir) {
  if (!boards.open) return;
  const from = dir < 0 ? boards.undo : boards.redo;
  const to = dir < 0 ? boards.redo : boards.undo;
  if (dir < 0 && from.length < 2) return;
  if (dir > 0 && !from.length) return;
  if (dir < 0) {
    to.push(from.pop());
    boards.open.design = JSON.parse(from[from.length - 1]);
  } else {
    const s = from.pop();
    to.push(s);
    boards.open.design = JSON.parse(s);
  }
  if (!curFace().layers.some((l) => l.id === boards.selected)) boards.selected = null;
  changed({ history: false });
  const h = shapeHeight(curShapeKey());
  if (h !== BOARD.H) {
    BOARD.H = h;
    renderEditor();
  } else {
    renderEditorParts();
  }
}

function syncUndoButtons() {
  const u = document.querySelector('[data-bd="undo"]');
  const r = document.querySelector('[data-bd="redo"]');
  if (u) u.disabled = boards.undo.length < 2;
  if (r) r.disabled = !boards.redo.length;
}

function setSaveNote(text) {
  const el = document.querySelector(".bd-save-note");
  if (el) el.textContent = text;
}

async function saveDesign() {
  clearTimeout(boards.saveTimer);
  if (!boards.open || !boards.dirty) return;
  const open = boards.open;
  boards.dirty = false;
  await document.fonts.ready;
  const top = facePicture(open.design.faces.top);
  const base = facePicture(open.design.faces.base);
  // the list's thumbnail: 320 × 96, the board centred in its proportions
  const thumb = document.createElement("canvas");
  thumb.width = 320;
  thumb.height = 96;
  const tc = thumb.getContext("2d");
  const th = Math.min(96, Math.round((320 * BOARD.H) / BOARD.W));
  tc.translate(0, (96 - th) / 2);
  boardOutline(tc, 320, th);
  tc.clip();
  paintFace(tc, open.design.faces.top, 320, th);
  const job = call("boards_save", {
    args: {
      id: open.meta.id,
      name: open.meta.name,
      riders: open.meta.riders,
      design: open.design,
      top: base64Of(top),
      base: base64Of(base),
      w: top.width,
      h: top.height,
      shape: open.design.shape || "standard",
      bindings: open.design.bindings || "",
      thumb: thumb.toDataURL("image/png"),
    },
  });
  boards.saving = job;
  try {
    const meta = await job;
    if (boards.open === open) {
      open.meta = { ...open.meta, ...meta };
      setSaveNote("Saved");
    }
    // the list's thumbnail and the status pill
    const fresh = await call("boards_state");
    boards.data = fresh;
    renderHeader();
    renderDesignList();
  } catch (e) {
    if (boards.open === open) {
      boards.dirty = true;
      setSaveNote("Not saved");
    }
  } finally {
    if (boards.saving === job) boards.saving = null;
  }
}

/* ---- assets ------------------------------------------------------------ */

function loadImage(src) {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("the picture cannot be read"));
    img.src = src;
  });
}

async function ensureImages(design, id) {
  const names = new Set();
  Object.values(design.faces).forEach((f) => f.layers.forEach((l) => l.kind === "image" && names.add(l.asset)));
  await Promise.all(
    [...names]
      .filter((n) => !boards.images.has(n))
      .map(async (n) => {
        try {
          const url = await call("boards_asset", { id, name: n });
          boards.images.set(n, await loadImage(url));
        } catch (e) {
          /* reported by call(); the layer stays empty */
        }
      }),
  );
}

/* A picture file from the computer: turned upright (EXIF), at most 2048 px,
   stored with the design. */
async function importPicture(file) {
  if (!boards.open) return;
  if (/heic|heif/i.test(file.type) || /\.(heic|heif)$/i.test(file.name)) {
    toast("HEIC pictures cannot be read here: save it as JPEG or PNG first", true);
    return;
  }
  let bitmap;
  try {
    bitmap = await createImageBitmap(file, { imageOrientation: "from-image" });
  } catch (e) {
    // Older web views: an <img> decodes it upright as well.
    const url = URL.createObjectURL(file);
    try {
      bitmap = await loadImage(url);
    } catch (e2) {
      toast(`${file.name}: this picture cannot be read (PNG, JPEG or WebP)`, true);
      return;
    } finally {
      URL.revokeObjectURL(url);
    }
  }
  const k = Math.min(1, 2048 / Math.max(bitmap.width, bitmap.height));
  const cv = document.createElement("canvas");
  cv.width = Math.max(1, Math.round(bitmap.width * k));
  cv.height = Math.max(1, Math.round(bitmap.height * k));
  cv.getContext("2d").drawImage(bitmap, 0, 0, cv.width, cv.height);
  const keepAlpha = /png|webp|gif/i.test(file.type);
  const url = keepAlpha ? cv.toDataURL("image/png") : cv.toDataURL("image/jpeg", 0.9);
  await addPictureLayer(url, cv.width / cv.height, file.name.replace(/\.[^.]+$/, ""));
}

async function addPictureLayer(url, aspect, label, fill = false) {
  const id = boards.open.meta.id;
  let name;
  try {
    name = await call("boards_put_asset", { id, data: url });
  } catch (e) {
    return;
  }
  if (!boards.open || boards.open.meta.id !== id) return;
  boards.images.set(name, await loadImage(url));
  // fit inside the board, or cover it
  const w = fill ? Math.max(BOARD.W, BOARD.H * aspect) : Math.min(BOARD.W * 0.6, BOARD.H * 0.9 * aspect);
  const layer = {
    id: newLayerId(),
    kind: "image",
    label: label || "Picture",
    asset: name,
    ratio: 1 / aspect,
    x: fill ? BOARD.W / 2 : newLayerSpot()[0],
    y: fill ? BOARD.H / 2 : newLayerSpot()[1],
    w: Math.round(w),
    rot: 0,
  };
  if (fill) curFace().layers.unshift(layer);
  else curFace().layers.push(layer);
  boards.selected = layer.id;
  changed();
  renderEditorParts();
}

/* ---- layer actions ----------------------------------------------------- */

/* Where a new layer goes: in 3D editing, the point last clicked on this
   face; otherwise the middle. */
function newLayerSpot() {
  const p = boards.lastPoint;
  if (boards.editMode === "3d" && p && p.face === boards.face) return [Math.round(p.x), Math.round(p.y)];
  return [BOARD.W / 2, BOARD.H / 2];
}

function addSticker(id) {
  const s = STICKERS.find((x) => x.id === id);
  const layer = {
    id: newLayerId(),
    kind: "sticker",
    label: s ? s.name : "Sticker",
    sticker: id,
    x: newLayerSpot()[0],
    y: newLayerSpot()[1],
    w: 200,
    rot: 0,
    fill: boards.stickerFill,
    stroke: "#0b2c4b",
    outline: 10,
  };
  curFace().layers.push(layer);
  boards.selected = layer.id;
  changed();
  renderEditorParts();
}

function addText() {
  const layer = {
    id: newLayerId(),
    kind: "text",
    label: "Text",
    text: "SHRED",
    font: "Bungee",
    size: 110,
    spacing: 4,
    fill: "#ffffff",
    stroke: "#03162b",
    outline: 8,
    x: newLayerSpot()[0],
    y: newLayerSpot()[1],
    rot: 0,
  };
  curFace().layers.push(layer);
  boards.selected = layer.id;
  changed();
  renderEditorParts();
  setTimeout(() => document.querySelector('[data-prop="text"]')?.select(), 0);
}

function removeLayer(id) {
  const f = curFace();
  f.layers = f.layers.filter((l) => l.id !== id);
  if (boards.selected === id) boards.selected = null;
  changed();
  renderEditorParts();
}

function layerAction(act, id) {
  const f = curFace();
  const i = f.layers.findIndex((l) => l.id === id);
  if (i < 0) return;
  const l = f.layers[i];
  switch (act) {
    case "up":
      if (i < f.layers.length - 1) [f.layers[i], f.layers[i + 1]] = [f.layers[i + 1], f.layers[i]];
      break;
    case "down":
      if (i > 0) [f.layers[i], f.layers[i - 1]] = [f.layers[i - 1], f.layers[i]];
      break;
    case "hide":
      l.hidden = !l.hidden;
      break;
    case "dup": {
      const c = { ...structuredClone(l), id: newLayerId(), x: l.x + 30, y: l.y + 30 };
      f.layers.splice(i + 1, 0, c);
      boards.selected = c.id;
      break;
    }
    case "copy": {
      const c = { ...structuredClone(l), id: newLayerId() };
      boards.open.design.faces[otherFaceName()].layers.push(c);
      toast(`Copied to the ${otherFaceName()}`);
      break;
    }
    case "cx":
      l.x = BOARD.W / 2;
      break;
    case "cy":
      l.y = BOARD.H / 2;
      break;
    case "fit":
    case "fill": {
      const [w, h] = layerSize(document.createElement("canvas").getContext("2d"), l);
      const aspect = w / h;
      l.rot = 0;
      l.x = BOARD.W / 2;
      l.y = BOARD.H / 2;
      const fitW = Math.min(BOARD.W, BOARD.H * aspect);
      const fillW = Math.max(BOARD.W, BOARD.H * aspect);
      l.w = Math.round(act === "fit" ? fitW : fillW);
      break;
    }
    case "flip":
      l.flip = !l.flip;
      break;
    case "delete":
      removeLayer(id);
      return;
    default:
      return;
  }
  changed();
  renderEditorParts();
}

/* ---- rendering the tab -------------------------------------------------- */

function statusPill(d) {
  const map = {
    not_installed: ["Plugin missing", "todo"],
    not_set_up: ["Not set up", "todo"],
    changes: ["Changes not in game", "warn"],
    in_game: [`In the game (${d.in_game} board${d.in_game === 1 ? "" : "s"})`, "ok"],
    empty: ["No boards yet", "todo"],
    off: ["Off", "off"],
  };
  const [label, cls] = map[d.status] || [d.status, "todo"];
  return `<span class="bd-pill ${cls}">${escapeHtml(label)}</span>`;
}

function renderHeader() {
  const head = document.querySelector(".bd-head");
  const d = boards.data;
  if (!head || !d) return;
  const canApply = d.installed && !d.busy && !d.game_running;
  const needsBuild = d.installed && !d.built;
  const action = needsBuild
    ? `<button class="bd-apply" data-bd="build" ${canApply ? "" : "disabled"}>Set up boards</button>`
    : `<button class="bd-apply" data-bd="apply" ${canApply && d.status !== "off" ? "" : "disabled"}>Apply to game</button>`;
  const note = !d.installed
    ? "The custom-boards plugin is not in the engine's plugin folder."
    : d.game_running
      ? "Close the game to apply."
      : d.busy
        ? d.progress
          ? `${escapeHtml(d.progress.label)} · ${d.progress.done}/${d.progress.total}`
          : "Working…"
        : needsBuild
          ? "One-time: builds the plugin into the game (a few minutes)."
          : d.status === "changes"
            ? "Your boards are saved. Apply puts them into the game."
            : d.status === "in_game"
              ? "In the game: Lodge → Equip Gear → Boards."
              : d.status === "off"
                ? "Switched off: the game starts without your boards."
                : "Make a board, then apply it.";
  head.innerHTML = `
    <div class="bd-title">
      <h3>Board editor</h3>
      ${statusPill(d)}
      <span class="muted bd-count">${d.designs.length} of ${d.max_designs} boards</span>
    </div>
    <div class="bd-actions">
      <label class="bd-switch">
        <span>Boards in game</span>
        <button class="pill-switch" role="switch" aria-checked="${d.enabled}" data-bd="enabled" aria-label="Custom boards in the game"><span class="knob"></span></button>
      </label>
      ${action}
    </div>
    <p class="bd-note ${d.busy ? "busy" : ""}">${note}</p>
    ${d.busy || /error|failed|cancelled/i.test(d.log) ? `<pre class="bd-log">${escapeHtml(d.log)}</pre>` : ""}`;
}

function renderDesignList() {
  const list = document.querySelector(".bd-list");
  const d = boards.data;
  if (!list || !d) return;
  const items = d.designs
    .map(
      (x) => `
      <li class="bd-item ${boards.open && boards.open.meta.id === x.id ? "active" : ""}" data-id="${x.id}">
        <button class="bd-item-open" data-bd="open" data-id="${x.id}" aria-label="Edit ${escapeHtml(x.name)}">
          ${x.thumb ? `<img src="${x.thumb}" alt="" />` : `<span class="bd-thumb-empty"></span>`}
          <span class="bd-item-name">${escapeHtml(x.name)}</span>
          <small>${x.in_game ? "in the game" : "not applied"}</small>
        </button>
        <div class="bd-item-acts">
          <button class="icon-btn" data-bd="dup" data-id="${x.id}" title="Duplicate" aria-label="Duplicate ${escapeHtml(x.name)}">⧉</button>
          <button class="icon-btn" data-bd="del" data-id="${x.id}" title="Delete" aria-label="Delete ${escapeHtml(x.name)}">✕</button>
        </div>
      </li>`,
    )
    .join("");
  list.innerHTML = `
    <button class="ghost bd-new" data-bd="new" ${d.designs.length >= d.max_designs ? "disabled" : ""}>+ New board</button>
    <ul>${items || `<li class="muted bd-empty">No boards yet.</li>`}</ul>`;
}

function colorField(prop, value, label) {
  const sw = SWATCHES.map(
    (c) => `<button class="bd-swatch ${c.toLowerCase() === String(value).toLowerCase() ? "on" : ""}" style="background:${c}" data-swatch="${prop}" data-color="${c}" aria-label="${c}"></button>`,
  ).join("");
  return `
    <div class="bd-field bd-color">
      <span class="bd-label">${label}</span>
      <div class="bd-swatches">${sw}</div>
      <div class="bd-hex"><input type="color" data-prop="${prop}" value="${value}" aria-label="${label}" /><input type="text" data-hex="${prop}" value="${value}" maxlength="7" spellcheck="false" aria-label="${label} hex" /></div>
    </div>`;
}

function numField(prop, value, label, min, max, step = 1, unit = "") {
  return `
    <label class="bd-field bd-num">
      <span class="bd-label">${label}</span>
      <input type="range" data-prop="${prop}" min="${min}" max="${max}" step="${step}" value="${value}" />
      <span class="bd-num-in"><input type="number" data-prop="${prop}" min="${min}" max="${max}" step="${step}" value="${value}" />${unit}</span>
    </label>`;
}

function renderInspector() {
  const box = document.querySelector(".bd-inspector");
  if (!box || !boards.open) return;
  const m = boards.open.meta;
  const riders = boards.data.riders
    .map((r) => {
      const on = m.riders.includes(r.index);
      const full = r.free <= 0 && !on;
      const tip = full ? `${r.name} has no free board slot` : on ? `${r.name} gets this board: click to leave ${r.name} out` : `${r.name} does not get this board: click to add`;
      return `<button class="bd-chip ${on ? "on" : ""}" data-rider="${r.index}" aria-pressed="${on}" ${full ? "disabled" : ""} title="${escapeHtml(tip)}"><span class="bd-chip-mark" aria-hidden="true">${on ? "✓" : "+"}</span>${escapeHtml(r.name)}</button>`;
    })
    .join("");
  const full = boards.data.riders.filter((r) => r.free <= 0).map((r) => r.name);
  const left = boards.data.riders.filter((r) => r.free > 0 && !m.riders.includes(r.index)).map((r) => r.name);
  const riderNote = left.length
    ? `<p class="bd-rider-note warn">Not for ${escapeHtml(left.join(", "))}: only the riders marked ✓ get this board.</p>`
    : `<p class="bd-rider-note">For every rider${full.length ? " with a free slot" : ""}.</p>`;
  const l = selLayer();
  const face = curFace();
  const key = curShapeKey();
  const known = boards.models?.shapes?.length ? boards.models.shapes : [{ key: "standard", name: "Standard", outline: null }];
  const shapeIcon = (sh) => {
    const h = Math.max(8, Math.min(22, (56 * (sh.width || 45.5)) / (sh.length || 193)));
    const pts = sh.outline && sh.outline.length > 2 ? sh.outline : OUTLINE_POINTS;
    const d = pts.map(([x, y], i) => `${i ? "L" : "M"}${(x * 56).toFixed(1)} ${(y * h + (24 - h) / 2).toFixed(1)}`).join(" ") + "Z";
    return `<svg viewBox="0 0 56 24" aria-hidden="true"><path d="${d}" /></svg>`;
  };
  const shapes = known
    .map((sh) => `<button class="bd-shape" data-shape="${sh.key}" aria-pressed="${sh.key === key}" title="${escapeHtml(sh.name)}">${shapeIcon(sh)}<span>${escapeHtml(sh.name)}</span></button>`)
    .join("");
  const cur = shapeOf(key);
  const hasBindings = key === "standard" || !!cur?.hardware?.length;
  const tint = boards.open.design.bindings || "";
  const boardSection = `
    <section class="bd-section">
      <span class="bd-label">Shape</span>
      <div class="bd-shapes" role="group" aria-label="Board shape">${shapes}</div>
      ${boards.models?.shapes?.length && key !== "standard" ? `<p class="bd-rider-note">In the game: Equip Gear → Boards → Special.</p>` : ""}
      ${
        hasBindings
          ? `<div class="bd-label-row"><span class="bd-label">Bindings</span>
              <button class="bd-mini" data-bindings-original aria-pressed="${!tint}">Original</button></div>
             ${colorField("bindings", tint || "#8a9aa8", tint ? "Colour" : "Colour (pick one to tint them)")}`
          : `<p class="muted small">This shape has no bindings to colour.</p>`
      }
    </section>`;
  let props = "";
  if (!l) {
    const bg = face.bg;
    props = `
      <h4>${boards.face === "top" ? "Top" : "Base"} background</h4>
      <div class="bd-seg" role="group" aria-label="Background">
        <button data-bg-type="solid" aria-pressed="${bg.type === "solid"}">Solid</button>
        <button data-bg-type="gradient" aria-pressed="${bg.type === "gradient"}">Gradient</button>
      </div>
      ${colorField("bg.a", bg.a, bg.type === "gradient" ? "From" : "Colour")}
      ${bg.type === "gradient" ? colorField("bg.b", bg.b, "To") + numField("bg.angle", bg.angle || 0, "Angle", -180, 180, 5, "°") : ""}
      ${key === "standard" && boards.data.stock ? stockPicker() : ""}`;
  } else {
    const common = `
      <div class="bd-row2">
        ${numField("x", Math.round(l.x), "Along", -400, BOARD.W + 400)}
        ${numField("y", Math.round(l.y), "Across", -300, BOARD.H + 300)}
      </div>
      ${numField("rot", l.rot || 0, "Rotation", -180, 180, 1, "°")}`;
    const acts = `
      <div class="bd-layer-acts">
        <button class="ghost small" data-layer-act="cx">Centre ↔</button>
        <button class="ghost small" data-layer-act="cy">Centre ↕</button>
        <button class="ghost small" data-layer-act="dup">Duplicate</button>
        <button class="ghost small" data-layer-act="copy">Copy to ${otherFaceName()}</button>
        <button class="ghost small danger" data-layer-act="delete">Delete</button>
      </div>`;
    if (l.kind === "text") {
      const texels = (l.size / 10).toFixed(0);
      props = `
        <h4>Text</h4>
        <label class="bd-field"><span class="bd-label">Text</span><input type="text" data-prop="text" value="${escapeHtml(l.text)}" maxlength="40" /></label>
        <label class="bd-field"><span class="bd-label">Font</span>
          <select data-prop="font">${BOARD_FONTS.map((f) => `<option value="${f.family}" ${f.family === l.font ? "selected" : ""} style="font-family:'${f.family}'">${f.label}</option>`).join("")}</select></label>
        ${numField("size", l.size, "Size", 20, 600)}
        <p class="bd-meter ${l.size < 80 ? "warn" : ""}">About ${texels} texels tall in the game${l.size < 80 ? ": hard to read below 8" : ""}</p>
        ${numField("spacing", l.spacing || 0, "Letter spacing", -20, 120)}
        ${colorField("fill", l.fill, "Colour")}
        ${numField("outline", l.outline || 0, "Outline", 0, 40)}
        ${l.outline > 0 ? colorField("stroke", l.stroke, "Outline colour") : ""}
        ${common}${acts}`;
    } else if (l.kind === "sticker") {
      props = `
        <h4>Sticker · ${escapeHtml(l.label)}</h4>
        ${numField("w", l.w, "Size", 20, 1600)}
        ${colorField("fill", l.fill, "Colour")}
        ${numField("outline", l.outline || 0, "Outline", 0, 40)}
        ${l.outline > 0 ? colorField("stroke", l.stroke, "Outline colour") : ""}
        ${common}${acts}`;
    } else {
      props = `
        <h4>Picture · ${escapeHtml(l.label || "")}</h4>
        <div class="bd-layer-acts">
          <button class="ghost small" data-layer-act="fit">Fit</button>
          <button class="ghost small" data-layer-act="fill">Fill</button>
          <button class="ghost small" data-layer-act="flip">Mirror</button>
        </div>
        ${numField("w", l.w, "Size", 20, 4000)}
        ${numField("opacity", Math.round((l.opacity ?? 1) * 100), "Opacity", 5, 100, 1, "%")}
        ${common}${acts}`;
    }
  }
  const layers = face.layers
    .slice()
    .reverse()
    .map(
      (x) => `
      <li class="${x.id === boards.selected ? "on" : ""} ${x.hidden ? "hidden-layer" : ""}">
        <button class="bd-layer-pick" data-pick="${x.id}">${{ text: "T", sticker: "★", image: "▣" }[x.kind]} ${escapeHtml(x.kind === "text" ? x.text : x.label || x.kind)}</button>
        <button class="icon-btn" data-layer-id="${x.id}" data-layer-act="up" title="Bring forward" aria-label="Bring forward">▲</button>
        <button class="icon-btn" data-layer-id="${x.id}" data-layer-act="down" title="Send backward" aria-label="Send backward">▼</button>
        <button class="icon-btn" data-layer-id="${x.id}" data-layer-act="hide" title="${x.hidden ? "Show" : "Hide"}" aria-pressed="${!!x.hidden}" aria-label="${x.hidden ? "Show" : "Hide"}">${x.hidden ? "◌" : "◉"}</button>
      </li>`,
    )
    .join("");
  box.innerHTML = `
    <section class="bd-section">
      <label class="bd-field"><span class="bd-label">Board name (in the game)</span>
        <input type="text" class="bd-name" value="${escapeHtml(m.name)}" maxlength="20" spellcheck="false" />
      </label>
      <p class="bd-name-err" hidden></p>
      <div class="bd-label-row">
        <span class="bd-label">Riders who get it</span>
        <button class="bd-mini" data-bd="all-riders" ${left.length ? "" : "disabled"}>All riders</button>
      </div>
      <div class="bd-chips" role="group" aria-label="Riders who get this board">${riders}</div>
      ${riderNote}
      ${full.length ? `<p class="muted small">No free slot: ${escapeHtml(full.join(", "))}</p>` : ""}
    </section>
    ${boardSection}
    <section class="bd-section bd-props">${props}</section>
    <section class="bd-section">
      <span class="bd-label">Layers · ${boards.face}</span>
      <ul class="bd-layers">${layers || `<li class="muted small">No layers. Add a picture, sticker or text.</li>`}</ul>
      ${l ? `<button class="ghost small" data-bd="deselect">Background</button>` : ""}
    </section>`;
  bindInspector(box);
}

function stockPicker() {
  const list = boards.stockList;
  if (!list || !list.riders) return "";
  const rider = boards.stockRider ?? 3;
  const r = list.riders.find((x) => x.rider === rider) || list.riders[0];
  return `
    <h4>Start from a stock board</h4>
    <div class="bd-stock">
      <select data-stock-rider>${list.riders.map((x) => `<option value="${x.rider}" ${x.rider === r.rider ? "selected" : ""}>${escapeHtml(x.name)}</option>`).join("")}</select>
      <select data-stock-board>${r.boards.map((b) => `<option value="${b.file}">${escapeHtml(b.name)}</option>`).join("")}</select>
      <button class="ghost small" data-bd="stock">Use</button>
    </div>
    <p class="muted small">Puts its top and base under your layers.</p>`;
}

function syncInspectorNumbers() {
  const l = selLayer();
  if (!l) return;
  document.querySelectorAll(".bd-inspector [data-prop]").forEach((el) => {
    const p = el.dataset.prop;
    if (["x", "y", "rot", "w", "size"].includes(p) && document.activeElement !== el) el.value = Math.round(l[p] ?? 0);
  });
}

function setProp(path, value) {
  const l = selLayer();
  if (path === "bindings") {
    boards.open.design.bindings = value;
  } else if (path.startsWith("bg.")) {
    curFace().bg[path.slice(3)] = value;
  } else if (l) {
    l[path] = value;
  }
}

function bindInspector(box) {
  const nameInput = box.querySelector(".bd-name");
  const nameErr = box.querySelector(".bd-name-err");
  nameInput.addEventListener("input", () => {
    const v = nameInput.value.trim();
    const bad = [...v].filter((c) => !/[A-Za-z0-9 '!&.\-]/.test(c));
    const msg = !v ? "Give the board a name." : bad.length ? `The game cannot draw ${[...new Set(bad)].join(" ")}` : "";
    nameErr.hidden = !msg;
    nameErr.textContent = msg;
    if (!msg) {
      boards.open.meta.name = v;
      changed({ history: false });
    }
  });
  box.querySelectorAll("[data-rider]").forEach((b) =>
    b.addEventListener("click", () => {
      const r = Number(b.dataset.rider);
      const m = boards.open.meta;
      const on = m.riders.includes(r);
      if (on && m.riders.length === 1) {
        toast("A board needs at least one rider");
        return;
      }
      m.riders = on ? m.riders.filter((x) => x !== r) : [...m.riders, r].sort((a, b2) => a - b2);
      changed({ history: false });
      renderInspector();
    }),
  );
  const all = box.querySelector('[data-bd="all-riders"]');
  if (all)
    all.addEventListener("click", () => {
      const m = boards.open.meta;
      m.riders = boards.data.riders.filter((r) => r.free > 0 || m.riders.includes(r.index)).map((r) => r.index);
      changed({ history: false });
      renderInspector();
    });
  const numeric = new Set(["x", "y", "rot", "w", "size", "spacing", "outline", "bg.angle", "opacity"]);
  box.querySelectorAll("[data-prop]").forEach((el) => {
    const apply = (commit) => {
      const p = el.dataset.prop;
      let v = el.value;
      if (numeric.has(p)) {
        v = Number(v);
        if (!Number.isFinite(v)) return;
        if (p === "opacity") v = Math.max(0.05, Math.min(1, v / 100));
        // keep the range and the number box together
        box.querySelectorAll(`[data-prop="${p}"]`).forEach((o) => o !== el && (o.value = el.value));
      }
      if (el.type === "color") box.querySelectorAll(`[data-hex="${p}"]`).forEach((o) => (o.value = v));
      setProp(p, v);
      redraw();
      if (p === "size") {
        const meter = box.querySelector(".bd-meter");
        if (meter) {
          meter.textContent = `About ${(v / 10).toFixed(0)} texels tall in the game${v < 80 ? ": hard to read below 8" : ""}`;
          meter.classList.toggle("warn", v < 80);
        }
      }
      if (commit) {
        changed();
        if (p === "outline" || p === "font") renderInspector();
      }
    };
    el.addEventListener("input", () => apply(false));
    el.addEventListener("change", () => apply(true));
    if (el.dataset.prop === "font") {
      el.addEventListener("change", async () => {
        await document.fonts.load(`40px "${el.value}"`);
        redraw();
      });
    }
  });
  box.querySelectorAll("[data-hex]").forEach((el) =>
    el.addEventListener("change", () => {
      const v = el.value.trim();
      if (!/^#[0-9a-fA-F]{6}$/.test(v)) {
        toast("Colours are written like #ee6a11", true);
        return;
      }
      setProp(el.dataset.hex, v.toLowerCase());
      changed();
      renderInspector();
      redraw();
    }),
  );
  box.querySelectorAll("[data-swatch]").forEach((b) =>
    b.addEventListener("click", () => {
      setProp(b.dataset.swatch, b.dataset.color);
      changed();
      renderInspector();
      redraw();
    }),
  );
  box.querySelectorAll("[data-shape]").forEach((b) =>
    b.addEventListener("click", () => {
      if (b.dataset.shape === curShapeKey()) return;
      setShape(b.dataset.shape);
      changed();
      renderEditor();
    }),
  );
  box.querySelector("[data-bindings-original]")?.addEventListener("click", () => {
    if (!boards.open.design.bindings) return;
    boards.open.design.bindings = "";
    changed();
    renderInspector();
    redraw();
  });
  box.querySelectorAll("[data-bg-type]").forEach((b) =>
    b.addEventListener("click", () => {
      curFace().bg.type = b.dataset.bgType;
      changed();
      renderInspector();
      redraw();
    }),
  );
  box.querySelectorAll("[data-layer-act]").forEach((b) =>
    b.addEventListener("click", () => layerAction(b.dataset.layerAct, b.dataset.layerId || boards.selected)),
  );
  box.querySelectorAll("[data-pick]").forEach((b) =>
    b.addEventListener("click", () => {
      boards.selected = b.dataset.pick;
      renderInspector();
      redraw();
    }),
  );
  box.querySelector('[data-bd="deselect"]')?.addEventListener("click", () => {
    boards.selected = null;
    renderInspector();
    redraw();
  });
  const sr = box.querySelector("[data-stock-rider]");
  sr?.addEventListener("change", () => {
    boards.stockRider = Number(sr.value);
    renderInspector();
  });
  box.querySelector('[data-bd="stock"]')?.addEventListener("click", () => {
    const rider = Number(box.querySelector("[data-stock-rider]").value);
    const file = box.querySelector("[data-stock-board]").value;
    const name = box.querySelector("[data-stock-board]").selectedOptions[0]?.textContent || "Stock board";
    useStockBoard(rider, file, name);
  });
}

async function useStockBoard(rider, file, name) {
  let url;
  try {
    url = await call("boards_stock", { rider, file });
  } catch (e) {
    return;
  }
  const img = await loadImage(url);
  // top: x 48–95; base: x 0–47, stored mirrored
  const faces = { top: lyingFromTexture(img, 48, false), base: lyingFromTexture(img, 0, true) };
  const keep = boards.face;
  for (const [face, canvas] of Object.entries(faces)) {
    boards.face = face;
    await addPictureLayer(canvas.toDataURL("image/png"), BOARD.W / BOARD.H, name, true);
  }
  boards.face = keep;
  boards.selected = null;
  renderEditorParts();
}

function renderStickers() {
  const box = document.querySelector(".bd-stickers");
  if (!box) return;
  const groups = [...new Set(STICKERS.map((s) => s.group))];
  box.innerHTML = `
    <div class="bd-sticker-bar">
      <div class="bd-seg small" role="tablist">${groups.map((g) => `<button role="tab" aria-selected="${g === boards.stickerGroup}" aria-pressed="${g === boards.stickerGroup}" data-group="${g}">${g}</button>`).join("")}</div>
      <div class="bd-sticker-colors" role="group" aria-label="Colour of new stickers" title="Colour of new stickers. A placed sticker: select it and change it on the right.">
        ${SWATCHES.slice(0, 16)
          .map((c) => `<button class="bd-swatch ${c === boards.stickerFill ? "on" : ""}" style="background:${c}" data-sticker-fill="${c}" aria-label="${c}"></button>`)
          .join("")}
      </div>
    </div>
    <div class="bd-sticker-grid">${STICKERS.filter((s) => s.group === boards.stickerGroup)
      .map((s) => `<button class="bd-sticker" data-sticker="${s.id}" title="${s.name}" aria-label="Add ${s.name}">${stickerSvg(s, boards.stickerFill)}</button>`)
      .join("")}</div>`;
  box.querySelectorAll("[data-group]").forEach((b) =>
    b.addEventListener("click", () => {
      boards.stickerGroup = b.dataset.group;
      renderStickers();
    }),
  );
  box.querySelectorAll("[data-sticker]").forEach((b) => b.addEventListener("click", () => addSticker(b.dataset.sticker)));
  box.querySelectorAll("[data-sticker-fill]").forEach((b) =>
    b.addEventListener("click", () => {
      boards.stickerFill = b.dataset.stickerFill;
      localStorage.setItem("boardsStickerFill", boards.stickerFill);
      // a selected sticker takes the colour too
      const l = selLayer();
      if (l && l.kind === "sticker") {
        l.fill = boards.stickerFill;
        changed();
        renderInspector();
        redraw();
      }
      renderStickers();
    }),
  );
}

/* The editor's parts that follow the design (not the canvas element). */
function renderEditorParts() {
  document.querySelectorAll("[data-face]").forEach((b) => {
    const on = b.dataset.face === boards.face;
    b.setAttribute("aria-pressed", String(on));
  });
  renderInspector();
  syncUndoButtons();
  redraw();
}

function renderEditor() {
  const ed = document.querySelector(".bd-editor");
  if (!ed) return;
  if (!boards.open) {
    ed.innerHTML = `<div class="bd-blank"><p>${boards.data.designs.length ? "Choose a board on the left." : "Make your first board."}</p>
      <button class="bd-apply" data-bd="new">+ New board</button></div>`;
    document.querySelector(".bd-inspector").innerHTML = "";
    return;
  }
  // 3D editing needs the shape's model; without it the flat editor is it
  const has3d = !!shapeOf(curShapeKey())?.deck;
  const mode3d = boards.editMode === "3d" && has3d;
  ed.innerHTML = `
    <div class="bd-toolbar">
      <div class="bd-seg bd-mode" role="group" aria-label="Edit on">
        <button data-edit-mode="flat" aria-pressed="${!mode3d}" title="Edit the faces flat, the 3D board above">Flat</button>
        <button data-edit-mode="3d" aria-pressed="${mode3d}" ${has3d ? `title="Edit on the 3D board"` : `disabled title="${escapeAttr(boards.previewNote || "No 3D model of this shape yet")}"`}>3D</button>
      </div>
      <div class="bd-seg" role="group" aria-label="Face">
        <button data-face="top" aria-pressed="${boards.face === "top"}">Top</button>
        <button data-face="base" aria-pressed="${boards.face === "base"}">Base</button>
      </div>
      <button class="ghost small" data-bd="picture">+ Picture</button>
      <button class="ghost small" data-bd="text">+ Text</button>
      <span class="bd-spacer"></span>
      <button class="icon-btn" data-bd="undo" title="Undo (Ctrl+Z)" aria-label="Undo">↶</button>
      <button class="icon-btn" data-bd="redo" title="Redo (Ctrl+Shift+Z)" aria-label="Redo">↷</button>
      <span class="muted bd-save-note">Saved</span>
      <input type="file" class="bd-file" accept="image/png,image/jpeg,image/webp,.heic,.heif" multiple hidden />
    </div>
    <div class="bd-work ${mode3d ? "mode-3d" : "mode-flat"}">
    <div class="bd-previews">
      <p class="bd-3d-msg" ${boards.previewNote ? "" : "hidden"}>${escapeHtml(boards.previewNote)}</p>
      <figure class="bd-3d-fig"><div class="bd-3d-wrap"><canvas class="bd-3d" width="900" height="${mode3d ? 480 : 300}" ${mode3d ? 'tabindex="0"' : ""} aria-label="${mode3d ? "The board in 3D: click a layer to select it, drag to move it, drag beside the board to turn it" : "The board in 3D at the game's resolution: drag to turn it"}"></canvas><canvas class="bd-3d-over" aria-hidden="true"></canvas></div>
        <figcaption><span>${escapeHtml(shapeOf(curShapeKey())?.name || "Standard")} · as the game draws it · drag to turn</span>
        <span class="bd-3d-acts"><button class="bd-mini" data-view="top">Top</button><button class="bd-mini" data-view="base">Base</button><button class="bd-mini" data-view="spin" aria-pressed="${view3d.spin}">Spin</button></span></figcaption></figure>
      <div class="bd-flat" hidden>
        <figure><canvas data-preview="top" width="480" height="114"></canvas><figcaption>Top · as the game draws it</figcaption></figure>
        <figure><canvas data-preview="base" width="480" height="114"></canvas><figcaption>Base · as the game draws it</figcaption></figure>
      </div>
    </div>
    <div class="bd-flatbox" ${mode3d ? "hidden" : ""}>
      <div class="bd-stage">
        <canvas class="bd-canvas" width="${CANVAS_W}" height="${canvasH()}" style="aspect-ratio:${CANVAS_W} / ${canvasH()}" tabindex="0" aria-label="Board ${boards.face}: click a layer to select it, drag to move, arrows to nudge, Delete to remove"></canvas>
      </div>
    </div>
    <div class="bd-drop-hint">Drop pictures here</div>
    </div>
    <div class="bd-stickers"></div>`;
  bindCanvas(ed.querySelector(".bd-canvas"));
  view3d.bind(ed.querySelector(".bd-3d"));
  ed.querySelectorAll("[data-edit-mode]").forEach((b) => b.addEventListener("click", () => setEditMode(b.dataset.editMode)));
  ed.querySelectorAll("[data-face]").forEach((b) =>
    b.addEventListener("click", () => {
      boards.face = b.dataset.face;
      boards.selected = null;
      if (boards.editMode === "3d") view3d.faceTo(boards.face);
      renderEditorParts();
    }),
  );
  const file = ed.querySelector(".bd-file");
  ed.querySelector('[data-bd="picture"]').addEventListener("click", () => file.click());
  file.addEventListener("change", async () => {
    for (const f of file.files) await importPicture(f);
    file.value = "";
  });
  ed.querySelector('[data-bd="text"]').addEventListener("click", addText);
  ed.querySelector('[data-bd="undo"]').addEventListener("click", () => undoStep(-1));
  ed.querySelector('[data-bd="redo"]').addEventListener("click", () => undoStep(1));
  const stage = ed.querySelector(".bd-work"); // pictures drop on the flat or the 3D board
  stage.addEventListener("dragover", (e) => {
    if ([...(e.dataTransfer?.items || [])].some((i) => i.kind === "file")) {
      e.preventDefault();
      e.stopPropagation();
      stage.classList.add("drop");
    }
  });
  stage.addEventListener("dragleave", () => stage.classList.remove("drop"));
  stage.addEventListener("drop", async (e) => {
    e.preventDefault();
    e.stopPropagation();
    stage.classList.remove("drop");
    for (const f of e.dataTransfer.files) await importPicture(f);
  });
  renderStickers();
  renderEditorParts();
}

async function openDesign(id) {
  if (boards.open && boards.open.meta.id === id) return;
  await flushSave();
  let loaded;
  try {
    loaded = await call("boards_load", { id });
  } catch (e) {
    return;
  }
  const design = loaded.design && loaded.design.faces ? upgradeDesign(loaded.design) : defaultDesign();
  const upgraded = (loaded.design && loaded.design.version !== design.version) || !loaded.w;
  const { design: _d, ...meta } = loaded;
  BOARD.H = shapeHeight(design.shape || "standard");
  await ensureImages(design, id);
  boards.open = { meta, design };
  boards.face = "top";
  boards.lastPoint = null;
  boards.selected = null;
  boards.undo = [JSON.stringify(design)];
  boards.redo = [];
  boards.dirty = !loaded.design || upgraded;
  localStorage.setItem("boardOpen", id);
  renderEditor();
  renderDesignList();
  if (boards.dirty) saveDesign();
}

async function flushSave() {
  if (boards.dirty) await saveDesign();
  if (boards.saving) await boards.saving.catch(() => {});
}

async function boardsAction(act, id) {
  const d = boards.data;
  switch (act) {
    case "new": {
      let meta;
      try {
        meta = await call("boards_create", { name: "New board" });
      } catch (e) {
        return;
      }
      boards.data = await call("boards_state");
      await openDesign(meta.id);
      renderHeader();
      document.querySelector(".bd-name")?.select();
      break;
    }
    case "open":
      await openDesign(id);
      break;
    case "dup": {
      await flushSave();
      try {
        const meta = await call("boards_duplicate", { id });
        boards.data = await call("boards_state");
        await openDesign(meta.id);
        renderHeader();
      } catch (e) {
        /* reported */
      }
      break;
    }
    case "del": {
      const name = d.designs.find((x) => x.id === id)?.name || "Board";
      if (boards.open && boards.open.meta.id === id) {
        clearTimeout(boards.saveTimer);
        boards.dirty = false;
        if (boards.saving) await boards.saving.catch(() => {});
        boards.open = null;
      }
      try {
        boards.data = await call("boards_delete", { id });
      } catch (e) {
        return;
      }
      renderBoardsPane();
      toast(`${name} deleted`, false, {
        label: "Undo",
        run: async () => {
          try {
            boards.data = await call("boards_restore", { id });
            renderBoardsPane();
            openDesign(id);
            $("toast").classList.remove("show");
          } catch (e) {
            /* reported */
          }
        },
      });
      break;
    }
    case "apply":
    case "build": {
      await flushSave();
      try {
        boards.data = await call(act === "apply" ? "boards_apply" : "boards_build");
      } catch (e) {
        return;
      }
      boards.applying = act;
      renderHeader();
      pollBoards();
      break;
    }
    case "enabled":
      try {
        boards.data = await call("boards_set_enabled", { enabled: !d.enabled });
      } catch (e) {
        return;
      }
      renderHeader();
      break;
    default:
  }
}

function pollBoards() {
  clearTimeout(boards.poll);
  boards.poll = setTimeout(async () => {
    if (activeMain !== "boards") return;
    let fresh;
    try {
      fresh = await call("boards_state");
    } catch (e) {
      return;
    }
    const was = boards.data;
    boards.data = fresh;
    renderHeader();
    if (fresh.busy) {
      pollBoards();
      return;
    }
    if (boards.applying) {
      const act = boards.applying;
      boards.applying = null;
      const failed = /error|failed|cancelled|Traceback/i.test(fresh.log);
      if (failed) {
        toast(act === "build" ? "Setting up the boards failed: see the log below" : "The boards could not be put into the game: see the log below", true);
      } else if (act === "build") {
        toast("Boards are set up: apply them to put them into the game");
      } else {
        const names = fresh.riders.filter((r) => fresh.designs.some((x) => x.riders.includes(r.index))).map((r) => r.name);
        toast(fresh.designs.length ? `In the game: Equip Gear → Boards for ${names.join(", ")}` : "No custom boards in the game");
        boards.stockList = await call("boards_stock_list").catch(() => null);
        const hadModels = !!boards.models?.shapes?.length;
        boards.models = await call("boards_models").catch(() => null);
        if (boards.open && !hadModels && boards.models?.shapes?.length) renderEditor();
      }
      renderDesignList();
      if (boards.open && !was.stock && fresh.stock) renderInspector();
    }
  }, 1500);
}

function renderBoardsPane() {
  renderHeader();
  renderDesignList();
  if (boards.open && !boards.data.designs.some((x) => x.id === boards.open.meta.id)) boards.open = null;
  renderEditor();
}

async function renderBoards(el) {
  const token = ++boards.token;
  let data;
  try {
    data = await call("boards_state");
  } catch (e) {
    el.innerHTML = `<div class="tex-pane"><p class="tex-empty">${escapeHtml(String(e))}</p></div>`;
    return;
  }
  if (token !== boards.token || activeMain !== "boards") return;
  boards.data = data;
  boards.stockList = data.stock ? await call("boards_stock_list").catch(() => null) : null;
  boards.models = await call("boards_models").catch(() => null);
  // the fonts before any text is drawn
  await Promise.all(BOARD_FONTS.map((f) => document.fonts.load(`40px "${f.family}"`).catch(() => null)));
  el.innerHTML = `
    <div class="boards-pane">
      <header class="bd-head"></header>
      <aside class="bd-list"></aside>
      <section class="bd-editor"></section>
      <aside class="bd-inspector"></aside>
    </div>`;
  const pane = el.querySelector(".boards-pane");
  pane.addEventListener("click", (e) => {
    const b = e.target.closest("[data-bd]");
    if (!b || !pane.contains(b)) return;
    const act = b.dataset.bd;
    if (["new", "open", "dup", "del", "apply", "build", "enabled"].includes(act)) {
      e.preventDefault();
      boardsAction(act, b.dataset.id);
    }
  });
  renderHeader();
  renderDesignList();
  const last = localStorage.getItem("boardOpen");
  boards.open = null;
  const first = data.designs.find((x) => x.id === last) || data.designs[0];
  if (first) await openDesign(first.id);
  else renderEditor();
  if (data.busy) pollBoards();
  ensurePreview();
}

/* Undo/redo keys while the tab is open (not while typing in a field). */
document.addEventListener("keydown", (e) => {
  if (activeMain !== "boards" || !boards.open) return;
  if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "z" && e.key.toLowerCase() !== "y") return;
  const t = e.target;
  if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT")) return;
  e.preventDefault();
  undoStep(e.key.toLowerCase() === "y" || e.shiftKey ? 1 : -1);
});

window.addEventListener("beforeunload", () => {
  if (boards.dirty) saveDesign();
});

/* The fonts for the canvas: loaded once, before the tab draws text. */
(function loadBoardFonts() {
  const css = BOARD_FONTS.filter((f) => f.file)
    .map((f) => `@font-face{font-family:"${f.family}";src:url("${f.file}") format("truetype");font-display:block;}`)
    .join("");
  const style = document.createElement("style");
  style.textContent = css;
  document.head.append(style);
})();
