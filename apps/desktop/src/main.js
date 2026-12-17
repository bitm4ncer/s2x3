const hasTauri = !!window.__TAURI__;
const invoke = hasTauri ? window.__TAURI__.core.invoke : null;

const $ = (id) => document.getElementById(id);
const forcedSetup = () =>
  location.search.includes("setup") || localStorage.getItem("setupPreview") === "1";
let state = null;
let saveTimer = null;
/* Notices. Plain ones fade; errors stay until dismissed (they are usually
   the one thing the player has to read) and can carry an action. */
function toast(text, bad = false, action = null) {
  const el = $("toast");
  clearTimeout(toast._t);
  el.innerHTML = "";
  const msg = document.createElement("span");
  msg.className = "toast-text";
  msg.textContent = text;
  el.append(msg);
  if (action) {
    const b = document.createElement("button");
    b.className = "toast-action";
    b.textContent = action.label;
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      action.run();
    });
    el.append(b);
  }
  if (bad) {
    const x = document.createElement("button");
    x.className = "toast-close";
    x.setAttribute("aria-label", "Dismiss");
    x.textContent = "×";
    el.append(x);
  }
  el.classList.toggle("bad", bad);
  el.classList.toggle("sticky", bad);
  el.classList.add("show");
  if (!bad) toast._t = setTimeout(() => el.classList.remove("show"), 3200);
}

/* In-app dialogs instead of prompt()/confirm(): those look foreign, block
   the web view and are not available in every one. Each resolves with the
   answer, or null/false when dismissed. */
function openDialog({ title, body = "", input = null, ok = "OK", danger = false, content = null }) {
  return new Promise((resolve) => {
    const back = $("dialog");
    const prev = document.activeElement;
    back.innerHTML = `
      <div class="dialog-box" role="dialog" aria-modal="true" aria-labelledby="dialog-title">
        <h3 id="dialog-title">${escapeHtml(title)}</h3>
        ${body ? `<p>${escapeHtml(body)}</p>` : ""}
        ${input !== null ? `<input type="text" id="dialog-input" spellcheck="false" value="${escapeAttr(input)}">` : ""}
        <div class="dialog-content"></div>
        <div class="dialog-actions">
          <button class="ghost small" data-cancel>${content && !ok ? "Close" : "Cancel"}</button>
          ${ok ? `<button class="ghost small ${danger ? "danger" : "primary"}" data-ok>${escapeHtml(ok)}</button>` : ""}
        </div>
      </div>`;
    if (content) back.querySelector(".dialog-content").append(content);
    const field = back.querySelector("#dialog-input");
    const done = (value) => {
      back.hidden = true;
      back.innerHTML = "";
      document.removeEventListener("keydown", onKey, true);
      prev?.focus?.();
      resolve(value);
    };
    const accept = () => done(field ? field.value.trim() || null : true);
    const dismiss = () => done(field ? null : false);
    const onKey = (e) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        dismiss();
      } else if (e.key === "Enter" && ok && e.target.tagName !== "BUTTON") {
        e.preventDefault();
        e.stopPropagation();
        accept();
      }
    };
    document.addEventListener("keydown", onKey, true);
    back.querySelector("[data-cancel]").addEventListener("click", dismiss);
    back.querySelector("[data-ok]")?.addEventListener("click", accept);
    back.addEventListener("click", (e) => e.target === back && dismiss(), { once: false });
    back.hidden = false;
    back._close = dismiss;
    (field ?? back.querySelector("[data-ok]") ?? back.querySelector("[data-cancel]")).focus();
    field?.select();
  });
}
const askText = (title, value = "", body = "") => openDialog({ title, body, input: value });
const askConfirm = (title, body, ok = "OK", danger = false) =>
  openDialog({ title, body, ok, danger });
const dialogOpen = () => !$("dialog").hidden;

/* Browser preview (`python3 -m http.server` in this folder): mock data so the
   UI can be styled without starting the engine. The desktop app always uses
   the real commands. */
const mockState = {
  version: "0.0.1",
  platform: "linux",
  config_path: "~/.config/s2x3/config.toml",
  engine_id: "ps2-rust",
  engine_name: "SSX 3 (PlayStation 2, Rust port)",
  engine_root: "/home/player/Projects/ssx3/ssx3-decomp",
  iso: "/run/media/disc/SSX 3 (USA).iso",
  saves: "/home/player/Games/SSX3-ps2/saves",
  binary: { state: "ready", detail: "target/game/ssx3" },
  disc: { state: "ready", detail: "SLUS_207.72, 2.8 GB" },
  notes: [],
  capabilities: {
    platforms: ["linux", "windows", "macos"],
    needs_disc: true,
    plugins: true,
    netplay: false,
    splitscreen: false,
    max_tick_hz: 240,
    notes: [],
  },
  schema: [
    { key: "SSX3_TICK_HZ", label: "Game rate", help: "Game updates per second. 60 is the original.", kind: "choice", group: "display", choices: ["", "120", "144", "240"], choice_labels: ["60 Hz", "120 Hz (exp.)", "144 Hz (exp.)", "240 Hz (exp.)"], default: "", min: null, max: null , basic: true, scope: "engine" },
    { key: "SSX3_MENU_ASPECT", label: "Menu aspect", help: "How the 4:3 menus use a wide window.", kind: "choice", group: "display", choices: ["", "4:3", "dynamic"], choice_labels: ["Fill (16:9)", "Stock (4:3)", "Dynamic"], default: "", min: null, max: null , basic: true, scope: "engine" },
    { key: "SSX3_FULLSCREEN", label: "Fullscreen", help: "Start borderless (F11 toggles).", kind: "bool", group: "display", default: "0", choices: [], choice_labels: [], min: null, max: null , basic: true, scope: "engine" },
    { key: "SSX3_SKIP_MOVIES", label: "Skip intro movies", help: "Skip the EA, THX and intro movies.", kind: "bool", group: "display", default: "0", choices: [], choice_labels: [], min: null, max: null , basic: true, scope: "engine" },
    { key: "SSX3_RENDER_SCALE", label: "Internal resolution", help: "N times the game's resolution (1-8).", kind: "int", group: "graphics", section: "picture", min: 1, max: 8, default: "1", choices: [], choice_labels: [] , basic: true, scope: "engine" },
    { key: "SSX3_RENDER_SIZE", label: "Render size", help: "Fixed output size, e.g. 2560x1080. Empty: follow the window.", kind: "size", group: "graphics", section: "picture", default: "", choices: [], choice_labels: [], min: null, max: null , basic: false, scope: "engine" },
    { key: "SSX3_FOV", label: "Field of view", help: "Relative to the game's FOV (1.2 = 20% wider).", kind: "decimal", group: "graphics", section: "picture", default: "", choices: [], choice_labels: [], min: 0.5, max: 2 , basic: false, scope: "engine" },
    { key: "SSX3_AA", label: "Anti-aliasing", help: "Smooths edges in the modern renderer.", kind: "choice", group: "graphics", section: "picture", choices: ["", "fxaa"], choice_labels: ["Off", "FXAA"], default: "", min: null, max: null , basic: false, scope: "engine" },
    { key: "SSX3_AO", label: "Ambient occlusion", help: "Soft contact shadows.", kind: "choice", group: "graphics", section: "light", choices: ["", "fast", "1"], choice_labels: ["Off", "Fast", "Full"], default: "", min: null, max: null , basic: false, scope: "engine" },
    { key: "SSX3_SNOW", label: "Snow sparkle", help: "The glitter on the snow surface.", kind: "bool", group: "graphics", section: "effects", default: "0", choices: [], choice_labels: [], min: null, max: null , basic: false, scope: "engine" },
    { key: "SSX3_STICK_TRICKS", label: "Trick spin controls", help: "Cross Pad is the original scheme. Left Stick or Right Stick also presses the d-pad.", kind: "choice", group: "controls", choices: ["", "left", "right"], choice_labels: ["Cross Pad (default)", "Left Stick", "Right Stick"], default: "", min: null, max: null , basic: true, scope: "engine" },
    { key: "SSX3_PAD2", label: "Second controller", help: "Plug in pad 2 for Multi Play.", kind: "bool", group: "controls", default: "0", choices: [], choice_labels: [], min: null, max: null , basic: false, scope: "engine" },
    { key: "SSX3_RENDER", label: "Renderer", help: "Native wgpu renderer or the emulated GS.", kind: "choice", group: "advanced", choices: ["", "emu"], choice_labels: ["Native (wgpu)", "Emulated GS"], default: "", min: null, max: null , basic: false, scope: "engine" },
    { key: "ui.buttons", label: "Button prompts", help: "Which controller's buttons the game and launcher show.", kind: "choice", group: "controls", choices: ["xbox", "ps2"], choice_labels: ["Xbox", "PlayStation"], default: "xbox", min: null, max: null, basic: true, scope: "launcher" },
  ],
  presets: [
    { id: "original", label: "Original", help: "The game as it was: 60 Hz, native resolution.", values: { SSX3_TICK_HZ: "", SSX3_RENDER_SCALE: "1", SSX3_RESOLUTION: "", SSX3_AA: "", SSX3_AO: "", SSX3_SNOW: "0" } },
    { id: "enhanced", label: "Enhanced", help: "2x resolution, FXAA, ambient occlusion, snow sparkle.", values: { SSX3_RENDER_SCALE: "2", SSX3_RESOLUTION: "", SSX3_AA: "fxaa", SSX3_AO: "fast", SSX3_SNOW: "1" } },
    { id: "performance", label: "Performance", help: "For weak GPUs: 75% resolution, no extra effects.", values: { SSX3_RENDER_SCALE: "1", SSX3_RESOLUTION: "75", SSX3_AA: "", SSX3_AO: "", SSX3_SNOW: "0" } },
  ],
  variants: [
    { id: "windowed", label: "Play windowed", help: "This session in a window." },
    { id: "fullscreen", label: "Play fullscreen", help: "This session borderless fullscreen." },
    { id: "safe", label: "Safe mode", help: "Emulated renderer and sound." },
  ],
  values: {
    SSX3_RENDER_SCALE: "2",
    SSX3_FOV: "1.1",
    SSX3_SKIP_MOVIES: "1",
    SSX3_FULLSCREEN: "1",
    SSX3_AA: "fxaa",
  },
  buttons: "xbox",
  ui_mode: new URLSearchParams(location.search).get("mode") || "minimal",
  texreplace: "/home/player/Games/SSX3-ps2/texreplace",
  texreplace_present: true,
  log_path: "…/saves/launcher.log",
  launch: { wrapper: "", env: "" },
  game: {
    running: false,
    pid: 0,
    started_at: 0,
    last_exit: null,
    play_seconds: 45240,
    sessions: 31,
    last_played: Math.floor(Date.now() / 1000) - 7200,
  },
};
// file:///…/index.html?running previews a running session
if (location.search.includes("running")) {
  Object.assign(mockState.game, {
    running: true,
    pid: 4242,
    started_at: Math.floor(Date.now() / 1000) - 754,
  });
}

let mockUpdated = false;
let mockBuildTicks = 0;

const mockPacks = [
  {
    id: "xbox-buttons",
    name: "Xbox Buttons",
    author: "s2x3",
    version: "1.0.0",
    kind: "upscale",
    texture_count: 2,
    enabled: true,
    error: null,
    conflicts: 0,
    managed: true,
    previews: [],
  },
  {
    id: "hd-upscale",
    name: "HD Upscale",
    author: "s2x3",
    version: "1.0.0",
    kind: "upscale",
    texture_count: 0,
    enabled: false,
    error: null,
    conflicts: 0,
    managed: false,
    previews: [],
  },
];

const mockTexStatus = {
  dump_path: "/home/player/Games/SSX3-ps2/textures/dump",
  dump_count: 22148,
  read_at: 1793640456,
  needs_read: false,
  up_to_date: true,
  reason: "Textures ready",
  iso_present: true,
  iso_name: "SSX 3 (USA).iso",
  hd_count: 0,
  hd_enabled: false,
};

const mockCards = [
  {
    name: "career",
    path: "/home/player/Games/SSX3-ps2/cards/career.ps2",
    size: 8650752,
    modified: Math.floor(Date.now() / 1000) - 3600,
    active: true,
    exists: true,
    saves: [
      { name: "BASLUS-20772-SET0001", files: 3, bytes: 74420 },
    ],
    data_bytes: 74420,
    records: [
      { event: "ssx3/ARA1:0", game: "ssx3", kind: "race", name: "Snow Jam", discipline: "Race", time_ms: 171250, time: "2:51.25", rider: "Mac", score: 15200, place: 1, runs: 6, last: Math.floor(Date.now() / 1000) - 1800 },
      { event: "ssx3/ARA1:0", game: "ssx3", kind: "race", name: "Snow Jam", discipline: "Race", time_ms: 175900, time: "2:55.90", rider: "Kaori", score: 9100, place: 3, runs: 2, last: Math.floor(Date.now() / 1000) - 90000 },
      { event: "ssx3/ARA1:0", game: "ssx3", kind: "race", name: "Snow Jam", discipline: "Race", time_ms: 190020, time: "3:10.02", rider: "Psymon", score: 22100, place: 5, runs: 1, last: Math.floor(Date.now() / 1000) - 200000 },
      { event: "ssx3/ABA1:3", game: "ssx3", kind: "freestyle", name: "Crow's Nest", discipline: "Big Air", time_ms: null, time: null, score: 312400, rider: "Kaori", place: 2, runs: 3, last: Math.floor(Date.now() / 1000) - 5000 },
      { event: "ssx3/ABC1:4", game: "ssx3", kind: "race", name: "Happiness", discipline: "Backcountry race", time_ms: 301100, time: "5:01.10", rider: "Mac", score: 4000, place: 4, runs: 1, last: Math.floor(Date.now() / 1000) - 400000 },
      { event: "tricky/garibaldi", game: "tricky", kind: "race", name: "Garibaldi", time_ms: 232417, time: "3:52.41", rider: "Zoe", score: 11342, place: 2, runs: 4, last: Math.floor(Date.now() / 1000) - 7200 },
      { event: "tricky/garibaldi-showoff", game: "tricky", kind: "freestyle", name: "Garibaldi", time_ms: null, time: null, score: 188450, rider: "Psymon", place: 1, runs: 2, last: Math.floor(Date.now() / 1000) - 3600 },
      { event: "tricky/snowdream", game: "tricky", kind: "race", name: "Snowdream", time_ms: 151030, time: "2:31.03", score: 9200, place: 3, runs: 1, last: Math.floor(Date.now() / 1000) - 90000 },
    ],
  },
  {
    name: "party",
    path: "/home/player/Games/SSX3-ps2/cards/party.ps2",
    size: 0,
    modified: 0,
    active: false,
    exists: false,
    saves: [],
    data_bytes: 0,
  },
];

const mockTricky = {
  engine_ready: true,
  tricky: {
    installed: true,
    plugin_dir: "/games/ssx3-decomp/plugins/tricky",
    engine_root: "/games/ssx3-decomp",
    iso: "/run/media/disc/SSX Tricky (USA).iso",
    serial: "SLUS_203.26",
    iso_ok: !location.search.includes("notricky"),
    iso_note: "",
    enabled: true,
    prepared: true,
    custom_built: true,
    music_installed: true,
    music_note: "",
    music_prepared: true,
    music_on: true,
    hud_installed: true,
    hud_prepared: true,
    hud: true,
    hud_parts: { meter: true, layout: true, font: false },
    menu_installed: true,
    menu_prepared: true,
    menu: { enabled: true, colours: true, panels: true, selection: false, rows: true, graphics: true },
    menu_graphics_built: false,
    menu_logo: true,
    music: "courses",
    peak: "Peak Tricky",
    events: 19,
    busy: false,
    progress: null,
    log: "",
  },
};
// file:///…/index.html?trickybusy previews a running course import
if (location.search.includes("trickybusy")) {
  Object.assign(mockTricky.tricky, {
    prepared: false,
    custom_built: false,
    busy: true,
    progress: location.search.includes("trickybusy=build")
      ? { done: 78, total: 347, label: "Compiling ssx3-gfx" }
      : { done: 7, total: 19, label: "Importing Mesablanca / freestyle" },
    log: "  121894912 bytes; 1592 texture slots; original Tricky sky\nImporting Mesablanca / freestyle",
  });
}

function mockInvoke(cmd, args) {
  if (cmd.startsWith("boards_")) return mockBoards(cmd, args);
  if (cmd === "state") {
    if (location.search.includes("setup")) {
      return Promise.resolve({
        ...structuredClone(mockState),
        binary: { state: "missing", detail: "target/game/ssx3" },
        disc: { state: "missing", detail: "no disc image" },
      });
    }
    return Promise.resolve(structuredClone(mockState));
  }
  if (cmd === "choose_iso" || cmd === "set_iso") {
    mockState.iso = "/run/media/disc/SSX 3 (USA).iso";
    mockState.disc = { state: "ready", detail: "SLUS_207.72, 2.8 GB" };
    return Promise.resolve(structuredClone(mockState));
  }
  if (cmd.startsWith("tricky_")) {
    if (cmd === "tricky_set_enabled") mockTricky.tricky.enabled = !!args?.enabled;
    if (cmd === "tricky_music_prepare") mockTricky.tricky.music_prepared = true;
    if (cmd === "tricky_set_music") mockTricky.tricky.music = args?.mode || "courses";
    if (cmd === "tricky_set_music_on") mockTricky.tricky.music_on = !!args?.enabled;
    if (cmd === "tricky_set_hud") {
      if (args?.part === "enabled") mockTricky.tricky.hud = !!args?.enabled;
      else mockTricky.tricky.hud_parts[args?.part] = !!args?.enabled;
    }
    if (cmd === "tricky_hud_prepare") mockTricky.tricky.hud_prepared = true;
    if (cmd === "tricky_set_menu") mockTricky.tricky.menu[args?.part] = !!args?.enabled;
    if (cmd === "tricky_menu_prepare") mockTricky.tricky.menu_prepared = true;
    if (cmd === "tricky_menu_graphics") mockTricky.tricky.menu_graphics_built = true;
    if (cmd === "tricky_set_iso") {
      mockTricky.tricky.iso = args?.iso || mockTricky.tricky.iso;
      mockTricky.tricky.iso_ok = true;
      mockTricky.tricky.serial = "SLUS_203.26";
    }
    return Promise.resolve(structuredClone(mockTricky));
  }
  if (cmd === "game_status") return Promise.resolve(structuredClone(mockState.game));
  if (cmd === "game_stop") {
    Object.assign(mockState.game, { running: false, pid: 0, started_at: 0 });
    return Promise.resolve(true);
  }
  if (cmd === "apply_preset") {
    const preset = mockState.presets.find((p) => p.id === args.id);
    for (const [k, v] of Object.entries(preset.values)) {
      if (v === "") delete mockState.values[k];
      else mockState.values[k] = v;
    }
    return Promise.resolve(structuredClone(mockState));
  }
  if (cmd === "set_launch_options") {
    mockState.launch = { wrapper: args.wrapper.trim(), env: args.env.trim() };
    return Promise.resolve(structuredClone(mockState));
  }
  if (cmd === "preflight")
    return Promise.resolve({
      ok: !location.search.includes("notools"),
      checks: [
        { id: "git", label: "Git", ok: true, detail: "git version 2.47.1", hint: "", required: true },
        { id: "cargo", label: "Rust", ok: !location.search.includes("notools"), detail: location.search.includes("notools") ? "not found" : "cargo 1.84.0", hint: "Install Rust with rustup (rustup.rs) - the engine is built on this PC.", required: true },
        { id: "python", label: "Python 3", ok: true, detail: "Python 3.13.1", hint: "", required: true },
        { id: "disk", label: "Disk space", ok: true, detail: "212 GB free", hint: "", required: false },
      ],
    });
  if (cmd === "build_status") {
    mockBuildTicks += 1;
    const running = mockBuildTicks < 4;
    return Promise.resolve({
      running,
      ok: !running,
      cancelled: false,
      progress: running ? { done: mockBuildTicks * 90, total: 347, label: "Compiling ssx3-gfx" } : null,
      log: "[setup] cloning ssx3-decomp…\n   Compiling ssx3-gfx v0.1.0",
    });
  }
  if (cmd === "job_cancel") return Promise.resolve(true);
  if (cmd === "rollback_engine") return Promise.resolve("321776e0");
  if (cmd === "check_launcher_update")
    return Promise.resolve({ current: "0.0.1", latest: "0.0.1", available: false, url: "https://github.com/bitm4ncer/s2x3/releases/latest" });
  if (cmd === "diagnostics") return Promise.resolve("s2X3 0.0.1 (linux x86_64)\nengine: …");
  if (cmd === "pick_folder" || cmd === "pick_iso_path") return Promise.reject("cancelled");
  if (cmd === "open_saves_folder") return Promise.resolve(null);
  if (cmd === "card_backups")
    return Promise.resolve([
      { file: `${args.name}-1793640456.ps2`, taken: Math.floor(Date.now() / 1000) - 5400, size: 8650752, saves: ["BASLUS-20772-SET0001"], data_bytes: 74420 },
      { file: `${args.name}-1793554056.ps2`, taken: Math.floor(Date.now() / 1000) - 91800, size: 8650752, saves: ["BASLUS-20772-SET0001"], data_bytes: 70112 },
    ]);
  if (cmd === "card_restore") return Promise.resolve(structuredClone(mockCards));
  if (cmd === "textures_move") return Promise.resolve(structuredClone(mockPacks));
  if (cmd === "bootstrap_engine" || cmd === "update_engine" || cmd === "install") {
    if (cmd === "update_engine") mockUpdated = true;
    mockBuildTicks = 0;
    return Promise.resolve(777);
  }
  if (cmd === "check_engine_update")
    return Promise.resolve(
      mockUpdated
        ? { checkout: true, available: false, local: "9f31c20", remote: "9f31c20", behind: 0, detail: "up to date", commits: [], rollback: true, rollback_commit: "321776e0" }
        : { checkout: true, available: true, local: "321776e", remote: "9f31c20", behind: 12, detail: "12 commits behind", commits: ["HUD aspect: a centred 16:9 race HUD (#183)", "SSX3_MENU_ASPECT: Dynamic lays the menus out (#151)", "Batch upscaler (#108)"], rollback: false, rollback_commit: "" },
    );
  if (cmd === "save_profiles")
    return Promise.resolve(structuredClone(mockCards));
  if (cmd === "textures_list") return Promise.resolve(structuredClone(mockPacks));
  if (cmd === "textures_toggle") {
    const pack = mockPacks.find((x) => x.id === args.id);
    if (pack) pack.enabled = args.enabled;
    return Promise.resolve(structuredClone(mockPacks));
  }
  if (cmd === "textures_remove") {
    const i = mockPacks.findIndex((x) => x.id === args.id);
    if (i >= 0) mockPacks.splice(i, 1);
    return Promise.resolve(structuredClone(mockPacks));
  }
  if (cmd === "textures_pick_import" || cmd === "textures_pick_import_folder" || cmd === "textures_import")
    return Promise.resolve(structuredClone(mockPacks));
  if (cmd === "textures_extract" || cmd === "textures_upscale")
    return Promise.resolve("started");
  if (cmd === "textures_status") return Promise.resolve(structuredClone(mockTexStatus));
  if (cmd === "textures_dump_stale") return Promise.resolve(mockTexStatus.needs_read);
  if (cmd === "textures_open_folder") return Promise.resolve(null);
  if (cmd === "card_new" || cmd === "card_import_file" || cmd === "card_import")
    return Promise.resolve(structuredClone(mockCards));
  if (cmd === "card_export")
    return Promise.resolve({
      file: "/home/player/Games/SSX3-ps2/cards/career.ps2.gz",
      hash: "450fc3021ee3bf25",
    });
  if (cmd === "card_hash_copy")
    return Promise.resolve(
      "n=career&h=450fc3021ee3bf25&d=H4sIAAAAAAAAE…"
    );
  if (cmd === "launch") {
    Object.assign(mockState.game, { running: true, pid: 4242, started_at: Math.floor(Date.now() / 1000) });
    return Promise.resolve(4242);
  }
  if (cmd === "install") return Promise.resolve(777);
  if (cmd === "saves_info")
    return Promise.resolve({
      path: "/home/player/Games/SSX3-ps2/saves/ssx3-mc0.ps2",
      exists: true,
      size: 8650752,
    });
  if (cmd === "export_saves") return Promise.resolve("/home/player/Desktop/ssx3-mc0.ps2");
  if (cmd === "import_saves") return Promise.resolve("/home/player/Games/SSX3-ps2/saves/ssx3-mc0.ps2");
  if (cmd === "log_tail") return Promise.resolve("[ssx3] 8082 hand-written functions installed\n[window] display 60 Hz, game 60 Hz");
  if (cmd === "set_ui_mode") {
    if (!["minimal", "advanced"].includes(args.mode)) return Promise.reject("unknown launcher mode");
    mockState.ui_mode = args.mode;
    return Promise.resolve(structuredClone(mockState));
  }
  if (cmd === "set_buttons") {
    mockState.buttons = args.value;
    return Promise.resolve(structuredClone(mockState));
  }
  if (cmd === "save_settings") {
    for (const [k, v] of Object.entries(args.values)) {
      if (v === "") delete mockState.values[k];
      else mockState.values[k] = v;
    }
    return Promise.resolve(structuredClone(mockState));
  }
  return Promise.resolve(structuredClone(mockState));
}

async function call(cmd, args) {
  try {
    return await (invoke ? invoke(cmd, args) : mockInvoke(cmd, args));
  } catch (e) {
    if (!/cancelled/i.test(String(e))) toast(String(e), true);
    throw e;
  }
}

/* The board editor's commands against an in-memory store (browser preview). */
const mockBoardStore = { next: 0, designs: [], files: {}, enabled: true, applied: [] };
function mockBoardState() {
  const b = mockBoardStore;
  const same = b.applied.length === b.designs.length && b.designs.every((d) => b.applied.includes(d.id + d.hash));
  return {
    designs: b.designs.map((d) => ({ ...d, thumb: b.files[d.id]?.thumb || "", in_game: b.applied.includes(d.id + d.hash) })),
    riders: ["Moby", "Kaori", "Allegra", "Mac", "Zoe", "Griff", "Elise", "Nate", "Psymon", "Viggo"].map((name, index) => ({ index, name, free: index === 0 ? 0 : 20 })),
    status: !b.enabled ? "off" : !same ? "changes" : b.designs.length ? "in_game" : "empty",
    in_game: b.applied.length,
    enabled: b.enabled,
    installed: true,
    prepared: true,
    built: true,
    busy: false,
    progress: null,
    log: "",
    game_running: false,
    max_designs: 20,
    stock: false,
  };
}
function mockBoards(cmd, args) {
  const b = mockBoardStore;
  const find = (id) => b.designs.find((d) => d.id === id);
  const ok = (v) => Promise.resolve(structuredClone(v));
  switch (cmd) {
    case "boards_state":
      return ok(mockBoardState());
    case "boards_create": {
      const d = { id: (Math.random().toString(16).slice(2) + "0000000000000000").slice(0, 16), slot: b.next++, name: args.name, riders: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9], updated: 0, hash: "" };
      b.designs.push(d);
      return ok(d);
    }
    case "boards_save": {
      const d = find(args.args.id);
      Object.assign(d, { name: args.args.name, riders: args.args.riders, shape: args.args.shape, bindings: args.args.bindings, w: args.args.w, h: args.args.h, hash: String(args.args.top.length + args.args.thumb.length + args.args.name + args.args.shape + args.args.bindings) });
      b.files[d.id] = { design: args.args.design, thumb: args.args.thumb };
      return ok(d);
    }
    case "boards_load": {
      const d = find(args.id);
      return d ? ok({ ...d, design: b.files[d.id]?.design ?? null }) : Promise.reject("this board was deleted");
    }
    case "boards_put_asset": {
      const name = `a${Object.keys(b.files).length}${Math.random().toString(16).slice(2, 8)}`;
      b.files[name] = args.data;
      return ok(name);
    }
    case "boards_asset":
      return ok(b.files[args.name]);
    case "boards_delete":
      b.trash = find(args.id);
      b.designs = b.designs.filter((d) => d.id !== args.id);
      return ok(mockBoardState());
    case "boards_restore":
      if (b.trash) b.designs.push(b.trash);
      return ok(mockBoardState());
    case "boards_duplicate": {
      const src = find(args.id);
      const d = { ...src, id: (Math.random().toString(16).slice(2) + "0000000000000000").slice(0, 16), slot: b.next++, name: `${src.name} 2` };
      b.designs.push(d);
      b.files[d.id] = structuredClone(b.files[src.id] || {});
      return ok(d);
    }
    case "boards_apply":
      b.applied = b.designs.map((d) => d.id + d.hash);
      return ok(mockBoardState());
    case "boards_set_enabled":
      b.enabled = args.enabled;
      return ok(mockBoardState());
    case "boards_stock_list":
      return ok(null);
    case "boards_preview":
      if (location.search.includes("nopreview")) return Promise.reject("choose the SSX 3 disc in Setup to see the boards in 3D");
      return Promise.resolve(window.__mockBoardModels ?? null);
    case "boards_models":
      // a test page may hand in the importer's shapes from a local run;
      // before an apply (no ?applied) only the preview run has them
      return ok(location.search.includes("applied") ? window.__mockBoardModels ?? null : null);
    default:
      return Promise.reject(`${cmd} is not in the preview`);
  }
}

/* Button glyphs: "PlayStation Buttons" by Medevenx, cropped sprite art.
   The art is third party and not in the repository, so a checkout without it
   falls back to the inline shapes below instead of broken images. */

const XBOX_COLORS = { A: "#3fbf5f", B: "#e5484d", X: "#3b82f6", Y: "#f2c744" };

const PS_SHAPES = {
  triangle: '<path d="M10 3.2 17 16H3z" fill="#3fbf5f" />',
  circle: '<circle cx="10" cy="10" r="6.6" fill="none" stroke="#e5484d" stroke-width="2.8" />',
  cross: '<path d="M4.2 4.2 15.8 15.8M15.8 4.2 4.2 15.8" stroke="#5b8fd6" stroke-width="3" />',
  square: '<rect x="3.6" y="3.6" width="12.8" height="12.8" rx="1.5" fill="none" stroke="#e88bb0" stroke-width="2.8" />',
};

function glyph(button) {
  return `<img class="btn-glyph" data-glyph="${button}" src="assets/buttons/xbox-${button.toLowerCase()}.png" alt="${button}" />`;
}

function psGlyph(kind) {
  return `<img class="ps-glyph" data-glyph="${kind}" src="assets/buttons/ps2-${kind}.png" alt="" />`;
}

function inlineGlyph(cls, name) {
  if (cls === "ps-glyph") {
    return `<svg class="ps-glyph" viewBox="0 0 20 20" aria-hidden="true">${PS_SHAPES[name] ?? ""}</svg>`;
  }
  return `<svg class="btn-glyph" viewBox="0 0 20 20" role="img" aria-label="${name}">
    <circle cx="10" cy="10" r="8.4" fill="${XBOX_COLORS[name] ?? XBOX_COLORS.A}" />
    <text x="10" y="14" text-anchor="middle" font-family="Inter, 'Segoe UI', sans-serif"
      font-size="11" font-weight="800" fill="#fff">${name}</text>
  </svg>`;
}

// error events do not bubble, so listen in the capture phase
document.addEventListener(
  "error",
  (e) => {
    const img = e.target;
    if (img instanceof HTMLImageElement && img.dataset.glyph) {
      img.outerHTML = inlineGlyph(img.className, img.dataset.glyph);
    }
  },
  true,
);

function dpadGlyph() {
  return `<svg width="18" height="18" viewBox="0 0 20 20" aria-hidden="true">
    <rect x="7" y="1" width="6" height="6" rx="1" fill="#7c8ea0"/>
    <rect x="7" y="13" width="6" height="6" rx="1" fill="#7c8ea0"/>
    <rect x="1" y="7" width="6" height="6" rx="1" fill="#7c8ea0"/>
    <rect x="13" y="7" width="6" height="6" rx="1" fill="#7c8ea0"/>
  </svg>`;
}

function hints() {
  const ps = state?.buttons === "ps2";
  const play = ps ? psGlyph("cross") : glyph("A");
  const back = ps ? psGlyph("circle") : glyph("B");
  $("play-glyph").innerHTML = play;
  $("hints").innerHTML = `
    <span class="hint">${play} Select</span>
    <span class="hint">${dpadGlyph()} Navigate</span>
    <span class="hint">${back} Back</span>
    <span class="hint"><kbd>LB</kbd><kbd>RB</kbd> Tabs</span>
    ${activeMain === "settings" ? `<span class="hint"><kbd>LT</kbd><kbd>RT</kbd> Sections</span>` : ""}
    ${activeMain === "boards" ? `<span class="hint"><kbd>LT</kbd><kbd>RT</kbd> Top/Base</span>` : ""}
  `;
}

/* The Settings sub-tabs. Which field sits where is the schema's `group`
   (logic.js `fieldTab`); `textures`, `menu` and `tricky` are panes of their
   own (`menu` and `tricky` list plugins and share one pane's code). A group
   the UI does not know lands in "engine", so a new engine setting always
   shows up somewhere. */
const TABS = SETTINGS_TABS;
const PANES = new Set(["textures", "menu"]);
/* Which plugin pane is showing: the Tricky main tab, Settings' Menu
   sub-tab, or none. */
function pluginView() {
  if (activeMain === "tricky") return "tricky";
  if (activeMain === "settings" && activeTab === "menu") return "menu";
  return null;
}
/* The element a plugin pane renders into. */
function pluginHost() {
  return pluginView() === "tricky" ? $("tricky-host") : $("fields");
}
const groupOf = fieldTab;
// ?tab=<id> opens a tab directly (browser previews against the mock)
// (the Engine sub-tab was called "advanced" before the main tabs)
let activeTab =
  [new URLSearchParams(location.search).get("tab"), localStorage.getItem("settingsTab")]
    .map((t) => (t === "advanced" ? "engine" : t))
    .find((t) => TABS.includes(t)) || "display";

/* A tab's fields under their schema sections (in the order the sections
   first appear), each dependent field right after the switch it needs. */
const SECTION_LABELS = { picture: "Picture", light: "Light", effects: "Snow & effects" };
function renderFieldList(box, list) {
  const keys = new Set(list.map((f) => f.key));
  const order = [];
  const bySection = new Map();
  list.forEach((f) => {
    const s = f.section || "";
    if (!bySection.has(s)) {
      bySection.set(s, []);
      order.push(s);
    }
    bySection.get(s).push(f);
  });
  order.forEach((s) => {
    if (s) {
      const head = document.createElement("h4");
      head.className = "field-section";
      head.textContent = SECTION_LABELS[s] ?? s.charAt(0).toUpperCase() + s.slice(1);
      box.append(head);
    }
    const group = bySection.get(s);
    const dependents = (key) => group.filter((g) => g.requires === key);
    // (A switch with dependents leads its section, so they sit together.)
    group
      .slice()
      .sort((x, y) => (dependents(y.key).length > 0) - (dependents(x.key).length > 0))
      .filter((f) => !f.requires || !keys.has(f.requires) || !group.some((g) => g.key === f.requires))
      .forEach((f) => {
        box.append(field(f));
        dependents(f.key).forEach((d) => {
          const row = field(d);
          row.classList.add("field-dep");
          box.append(row);
        });
      });
  });
  syncDependents(box);
  if (!box.dataset.depSync) {
    box.dataset.depSync = "1";
    box.addEventListener("change", () => syncDependents(box));
  }
}

/* Grey out fields whose switch is off (they keep their values). */
function syncDependents(box) {
  box.querySelectorAll(".field-dep").forEach((row) => {
    const f = state.schema.find((x) => x.key === row.dataset.field);
    const sw = box.querySelector(`[data-key="${f?.requires}"]`);
    const on = !sw || (sw.type === "checkbox" ? sw.checked : sw.value && sw.value !== "0");
    row.classList.toggle("off", !on);
    row.querySelectorAll("[data-key]").forEach((el) => (el.disabled = !on));
  });
}

/* The value the engine uses for a field: what is saved, else its default. */
function fieldValue(f) {
  if (f.key === "ui.buttons") return state.buttons;
  return state.values[f.key] ?? f.default ?? "";
}

/* A field is "changed" when its saved value differs from the engine's
   default. Bools compare as on/off: unset and "0" are both off. */
function isChanged(f, value = fieldValue(f)) {
  if (f.kind === "bool") return (value && value !== "0") !== (f.default && f.default !== "0");
  return (value ?? "") !== (f.default ?? "");
}

function field(f) {
  const row = document.createElement("div");
  row.className = "field";
  row.dataset.field = f.key;
  // a switch other fields hang on starts its own row, they follow it
  if (state.schema.some((x) => x.requires === f.key)) row.classList.add("field-parent");

  const label = document.createElement("div");
  label.className = "label";
  const tag = f.experimental ? ` <span class="field-tag">experimental</span>` : "";
  label.innerHTML = `<b>${escapeHtml(f.label)}${tag}</b>`;
  if (f.help) label.querySelector("b").after(infoButton(f.help));

  const control = document.createElement("div");
  control.className = "control";
  const value = fieldValue(f);

  if (f.key === "ui.buttons") {
    // the two glyph sets as cards, as the game will show them
    const ps2 = value === "ps2";
    control.innerHTML = `<div class="prompt-cards" role="group" aria-label="Button prompts">
      <button type="button" class="prompt-card ${ps2 ? "" : "active"}" data-set="xbox" aria-pressed="${!ps2}">
        <span class="glyphs">${glyph("A")}${glyph("B")}${glyph("X")}${glyph("Y")}</span><b>Xbox</b></button>
      <button type="button" class="prompt-card ${ps2 ? "active" : ""}" data-set="ps2" aria-pressed="${ps2}">
        <span class="glyphs">${psGlyph("cross")}${psGlyph("circle")}${psGlyph("square")}${psGlyph("triangle")}</span><b>PlayStation</b></button>
    </div>`;
    control.querySelectorAll("[data-set]").forEach((b) =>
      b.addEventListener("click", async () => {
        if (b.dataset.set === state.buttons) return;
        try {
          render(await call("set_buttons", { value: b.dataset.set }), true);
          toast(`Button prompts: ${b.querySelector("b").textContent}`);
        } catch (e) {}
      }),
    );
    row.append(label, control);
    return row; // a launcher setting: no engine value, no reset
  } else if (f.kind === "bool") {
    control.innerHTML = `<label class="switch">
      <input type="checkbox" data-key="${f.key}" ${value && value !== "0" ? "checked" : ""}>
      <span></span></label>`;
  } else if (f.kind === "choice") {
    const options = f.choices
      .map((c, i) => {
        const label = f.choice_labels?.[i] ?? (c === "" ? "Auto" : c);
        return `<option value="${escapeAttr(c)}" ${c === value ? "selected" : ""}>${escapeHtml(label)}</option>`;
      })
      .join("");
    control.innerHTML = `<select data-key="${f.key}">${options}</select>`;
    // A saved value the engine no longer offers shows as the default,
    // which is what the engine does with it.
    if (!f.choices.includes(value)) control.firstChild.value = f.default ?? "";
  } else if (f.kind === "int") {
    control.innerHTML = `<input type="number" data-key="${f.key}"
      min="${f.min ?? ""}" max="${f.max ?? ""}" value="${escapeAttr(value ?? "")}">`;
  } else {
    const hint = f.kind === "decimal" ? `${f.min}–${f.max}` : f.kind === "size" ? "1920x1080" : "";
    control.innerHTML = `<input type="text" data-key="${f.key}" data-kind="${f.kind}" spellcheck="false"
      placeholder="${hint}" value="${escapeAttr(value ?? "")}">`;
  }
  control.querySelector("[data-key]").dataset.scope = f.scope || "engine";
  const reset = document.createElement("button");
  reset.className = "field-reset";
  reset.title = "Back to the default";
  reset.setAttribute("aria-label", `Reset ${f.label}`);
  reset.innerHTML = texIcon("undo", 14);
  reset.addEventListener("click", () => {
    const el = control.querySelector("[data-key]");
    if (el.type === "checkbox") el.checked = !!f.default && f.default !== "0";
    else el.value = f.default ?? "";
    el.dispatchEvent(new Event("change", { bubbles: true }));
  });
  control.append(reset);
  row.classList.toggle("changed", isChanged(f));

  row.append(label, control);
  return row;
}

/* Does the text field hold something the engine can use? Empty always is
   (engine default); the backend checks again on save. */
function inputValid(f, value) {
  if (value === "") return true;
  if (f.kind === "decimal") {
    const n = Number(value);
    return /^\d+(\.\d+)?$/.test(value) && n >= f.min && n <= f.max;
  }
  if (f.kind === "size") return /^\d{2,5}[xX]\d{2,5}$/.test(value);
  if (f.kind === "int") {
    const n = Number(value);
    return Number.isInteger(n) && n >= f.min && n <= f.max;
  }
  return true;
}

/* Refresh the "changed" dots and the invalid marks from what the controls
   show right now. */
function markChanged() {
  document.querySelectorAll("#fields .field[data-field]").forEach((row) => {
    const f = state.schema.find((x) => x.key === row.dataset.field);
    const el = row.querySelector("[data-key]");
    if (!f || !el) return;
    const value = el.type === "checkbox" ? (el.checked ? "1" : "0") : el.value.trim();
    row.classList.toggle("changed", isChanged(f, value));
    row.classList.toggle("invalid", !inputValid(f, value));
  });
}

/* Presets: the adapter's ready-made combinations, as tiles above the
   sub-tabs. A tile is marked when the settings match all of its values. */
function presetMatches(p) {
  return Object.entries(p.values || {}).every(([k, v]) => {
    const f = state.schema.find((x) => x.key === k);
    const now = state.values[k] ?? "";
    if (f?.kind === "bool") return (now !== "" && now !== "0") === (v !== "" && v !== "0");
    return now === v || (v === "" && f && now === (f.default ?? ""));
  });
}

function presetTiles() {
  const wrap = document.createElement("div");
  wrap.className = "preset-tiles";
  wrap.innerHTML = state.presets
    .map(
      (p) => `<button class="preset-tile ${presetMatches(p) ? "on" : ""}" data-preset="${escapeAttr(p.id)}">
        <b>${escapeHtml(p.label)}</b><small>${escapeHtml(p.help)}</small></button>`,
    )
    .join("");
  wrap.querySelectorAll("[data-preset]").forEach((b) =>
    b.addEventListener("click", async () => {
      clearTimeout(saveTimer);
      saveTimer = null;
      try {
        const next = await call("apply_preset", { id: b.dataset.preset });
        render(next, true);
        toast(`Preset: ${b.querySelector("b").textContent}`);
      } catch (e) {
        /* call() already showed the message */
      }
    }),
  );
  return wrap;
}

/* How the engine process is started: wrapper programs and extra
   environment. Launcher data, not engine settings. */
function launchOptions() {
  const wrap = document.createElement("div");
  wrap.className = "launch-options";
  const example = state.platform === "linux" ? "gamemoderun mangohud" : "";
  wrap.innerHTML = `
    <div class="field">
      <div class="label"><b>Start through</b><small>Programs to start the game through${example ? `, e.g. <code>${example}</code>` : ""}.</small></div>
      <div class="control"><input type="text" id="launch-wrapper" spellcheck="false" placeholder="${example}" value="${escapeAttr(state.launch.wrapper)}"></div>
    </div>
    <div class="field tall">
      <div class="label"><b>Extra environment</b><small><code>KEY=VALUE</code> per line, for options without a switch.</small></div>
      <div class="control"><textarea id="launch-env" rows="3" spellcheck="false" placeholder="SSX3_OPTION=1">${escapeHtml(state.launch.env)}</textarea></div>
    </div>
    <div class="launch-actions">
      <button class="ghost small" id="launch-save">Apply</button>
    </div>`;
  wrap.querySelector("#launch-save").addEventListener("click", async () => {
    try {
      const next = await call("set_launch_options", {
        wrapper: wrap.querySelector("#launch-wrapper").value,
        env: wrap.querySelector("#launch-env").value,
      });
      state = next;
      lastStateJson = JSON.stringify(next);
      toast("Launch options saved");
    } catch (e) {
      /* call() already showed the message */
    }
  });
  return wrap;
}

function escapeHtml(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}

function escapeAttr(s) {
  return escapeHtml(s).replace(/"/g, "&quot;");
}

function collect() {
  const values = {};
  document.querySelectorAll("#fields [data-key]").forEach((el) => {
    const key = el.dataset.key;
    if (el.dataset.scope === "launcher") return;
    if (el.type === "checkbox") {
      values[key] = el.checked ? "1" : "0";
    } else {
      values[key] = el.value.trim();
    }
  });
  return values;
}

let lastStateJson = "";

/* Draw the state. The periodic refresh passes the same data most of the
   time: then nothing is rebuilt (no flicker, no lost focus or scroll). */
function render(next, force = false) {
  const json = JSON.stringify(next);
  const same = json === lastStateJson && !force;
  state = next;
  lastStateJson = json;
  renderSession();
  if (same) return;
  document.querySelectorAll(".prompt-set, .preset-tiles, .launch-options, .more-advanced").forEach((el) => el.remove());

  const preview = forcedSetup();
  const engineReady = !preview && state.binary.state === "ready";
  const discReady = !preview && state.disc.state === "ready";
  const ready = engineReady && discReady;
  renderShell(state);


  $("rig-engine").textContent = state.engine_root;
  $("rig-disc").textContent = state.disc.detail;
  const discPill = $("rig-disc-pill");
  discPill.textContent = discReady ? "ok" : "missing";
  discPill.classList.toggle("bad", !discReady);
  // During the first-run setup its own boxes stand for these two.
  $("rig-disc-box").hidden = !discReady;
  // during setup the paths are for everyone: an engine checkout may already exist
  document.querySelector(".rig-paths")?.toggleAttribute("data-advanced", discReady && engineReady);
  $("rig-engine-box").hidden = !engineReady;
  if (activeMain === "rig") renderRigTricky();
  $("rig-saves").textContent = state.saves;
  const g = state.game;
  $("rig-played").textContent = g.sessions
    ? `${playTime(g.play_seconds)} · ${g.sessions} ${g.sessions === 1 ? "session" : "sessions"}`
    : "not yet";
  $("rig-played").title = g.last_played ? `last played ${humanDate(g.last_played)}` : "";
  $("path-engine").value = state.engine_root;
  $("path-iso").value = state.iso;
  $("path-saves").value = state.saves;

  $("caps").innerHTML = [
    state.capabilities.plugins ? "Plugins" : null,
    state.capabilities.splitscreen ? "Splitscreen" : null,
    state.capabilities.netplay ? "Netplay" : null,
    state.capabilities.max_tick_hz > 60 ? `${state.capabilities.max_tick_hz} Hz` : null,
  ]
    .filter(Boolean)
    // plugins/hz stay hidden until the launcher actually surfaces them
    .filter((c) => c !== "Plugins" && !c.endsWith(" Hz"))
    .map((c) => `<span>${c}</span>`)
    .join("");

  const tabs = $("tabs");
  tabs.innerHTML = "";
  const subTabs = visibleSubTabs(uiMode());
  if (!subTabs.includes(activeTab)) activeTab = "display";
  if (state.presets.length) tabs.before(presetTiles());
  subTabs.forEach((id) => {
    const b = document.createElement("button");
    b.className = "tab" + (id === activeTab ? " active" : "");
    b.textContent = id;
    b.dataset.tab = id;
    b.addEventListener("click", () => selectTab(id));
    tabs.append(b);
  });

  const fields = $("fields");
  const texturesTab = activeTab === "textures";
  const trickyTab = activeTab === "menu";
  fields.classList.toggle("textures-pane", texturesTab);
  // The Tricky main tab: kept across the state refresh like the panes above.
  const trickyHost = $("tricky-host");
  if (activeMain === "tricky" && ready) {
    if (!trickyHost.querySelector('.tricky-pane[data-view="tricky"]')) {
      trickyHost.innerHTML = `<div class="tex-pane tricky-pane" data-view="tricky"><p class="muted">Loading…</p></div>`;
      renderTricky(trickyHost);
    }
  } else if (trickyHost.firstChild) {
    trickyHost.innerHTML = "";
  }
  const host = $("boards-host");
  if (activeMain === "boards" && ready) {
    // Kept across the state refresh: it holds the editor and its canvas.
    if (!host.querySelector(".boards-pane, .tex-pane")) {
      host.innerHTML = `<div class="tex-pane"><p class="muted">Loading…</p></div>`;
      renderBoards(host);
    }
  } else if (host.querySelector(".boards-pane, .tex-pane")) {
    host.innerHTML = "";
  }
  if (texturesTab) {
    // Keep the pane when the 5s state refresh runs: rebuilding it would lose
    // the scroll position and flicker while a texture job is streaming.
    if (!fields.querySelector(".tex-textures-pane")) {
      fields.innerHTML = "";
      renderTextures(fields);
    }
  } else if (trickyTab) {
    // Same for the menu pane: a job is streaming its log into it.
    if (!fields.querySelector(`.tricky-pane[data-view="menu"]`)) {
      fields.innerHTML = `<div class="tex-pane tricky-pane" data-view="menu"><p class="muted">Loading…</p></div>`;
      renderTricky(fields);
    }
  } else {
    fields.innerHTML = "";
    renderFieldList(fields, visibleFields(state.schema, uiMode(), activeTab));
    if (activeTab === "engine") fields.after(launchOptions());
    const more = hiddenCount(state.schema, uiMode(), activeTab);
    if (more) {
      const b = document.createElement("button");
      b.className = "more-advanced";
      b.textContent = `${more} more in Advanced`;
      b.addEventListener("click", () => setUiMode("advanced"));
      fields.after(b);
    }
  }

  fields.querySelectorAll("[data-key]").forEach((el) => {
    if (el.dataset.scope === "launcher") {
      el.addEventListener("change", () => saveLauncherField(el));
      return;
    }
    el.addEventListener("change", () => {
      markChanged();
      scheduleSave();
    });
    if (el.tagName === "INPUT" && el.type === "text") {
      el.addEventListener("input", () => {
        markChanged();
        scheduleSave();
      });
    }
  });

  $("setup").hidden = ready;
  $("install-engine").hidden = engineReady;
  $("engine-note").hidden = engineReady;
  if (!engineReady) {
    $("update-engine").hidden = true;
    $("update-note").hidden = true;
  }
  const dropEl = $("drop");
  dropEl.classList.toggle("has-disc", discReady);
  $("drop-badge").textContent = discReady ? "✓" : "ISO";
  $("drop-title").textContent = discReady
    ? state.disc.detail
    : "Drop your SSX 3 disc image";
  $("drop-sub").hidden = discReady;
  $("browse-iso").hidden = discReady;
  $("drop-note").textContent = discReady
    ? "click or drop another file to replace it"
    : "or drag the file anywhere into this window";
  $("drop-search").hidden = discReady;

  hints();
  if (engineReady && !checkEngineUpdate.done) {
    checkEngineUpdate.done = true;
    setTimeout(checkEngineUpdate, 400);
  }
  if (!engineReady) checkPreflight();
  renderSession();
}

/* ---- Texture packs -------------------------------------------------- */

// One coherent icon set for the texture pane: 24px grid, 1.8 stroke.
const TEX_ICONS = {
  disc: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.4"/>',
  refresh: '<path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/>',
  folder:
    '<path d="M3.5 6.5A1.5 1.5 0 0 1 5 5h4l2 2.5h8A1.5 1.5 0 0 1 20.5 9v8.5A1.5 1.5 0 0 1 19 19H5a1.5 1.5 0 0 1-1.5-1.5z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  chevron: '<path d="M6 9l6 6 6-6"/>',
  trash:
    '<path d="M4 7h16M9.5 7V4.5h5V7M6.5 7l1 12.5A1.5 1.5 0 0 0 9 21h6a1.5 1.5 0 0 0 1.5-1.5l1-12.5"/><path d="M10 11v6M14 11v6"/>',
  sparkles:
    '<path d="M11 3l1.7 4.6L17 9.3l-4.3 1.7L11 15.6l-1.7-4.6L5 9.3l4.3-1.7z"/><path d="M18 15l.9 2.1L21 18l-2.1.9L18 21l-.9-2.1L15 18l2.1-.9z"/>',
  alert: '<circle cx="12" cy="12" r="9"/><path d="M12 7.5v5M12 16h.01"/>',
  undo: '<path d="M4 9h10a5 5 0 0 1 0 10H8"/><path d="M8 5 4 9l4 4"/>',
  stop: '<rect x="6.5" y="6.5" width="11" height="11" rx="1.5"/>',
  up: '<path d="M6 15l6-6 6 6"/>',
  down: '<path d="M6 9l6 6 6-6"/>',
  history: '<path d="M3.5 12a8.5 8.5 0 1 0 2.6-6.1"/><path d="M3.5 4.5v4h4"/><path d="M12 7.5V12l3 2"/>',
};

function texIcon(name, size = 17) {
  return `<svg viewBox="0 0 24 24" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${TEX_ICONS[name] ?? ""}</svg>`;
}

function texNum(n) {
  return Number(n ?? 0).toLocaleString("en-US");
}

function texDate(sec) {
  if (!sec) return "";
  const d = new Date(sec * 1000);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleDateString(undefined, { day: "2-digit", month: "short", year: "numeric" });
}

// The running texture job. Kept across tab switches so a background read
// stays visible when the user comes back.
let texJob = { kind: "", state: "", message: "", count: null };
let texRenderToken = 0;

let trickyPoll = null;

function trickyFileName(path) {
  return String(path || "").split(/[\\/]/).pop() || "";
}

async function setTrickyIso(path) {
  try {
    await call("tricky_set_iso", { iso: path });
    toast("Tricky disc set");
    renderRigTricky();
    if (pluginView()) renderTricky(pluginHost());
  } catch (e) {
    /* call() already showed the message */
  }
}

/* The SSX Tricky disc box in Setup. */
async function renderRigTricky() {
  let t;
  try {
    t = (await call("tricky_state")).tricky;
  } catch (e) {
    return;
  }
  const pill = $("rig-tricky-pill");
  pill.textContent = t.iso_ok ? "ok" : "missing";
  pill.classList.toggle("bad", !t.iso_ok);
  $("rig-tricky-disc").textContent = t.iso_ok
    ? `${trickyFileName(t.iso)} · ${t.serial || "SLUS-20326"}`
    : t.iso_note || "SLUS-20326 (USA), .iso or .bin";
}

async function chooseTrickyIso() {
  try {
    await call("tricky_choose_iso");
    toast("Tricky disc set");
  } catch (e) {
    /* cancelled or already reported */
  }
  renderRigTricky();
}

/* A file dropped on the Tricky box in Setup is the Tricky disc; anywhere
   else it is the SSX 3 disc. */
function dropIsTricky(x, y) {
  if (activeMain !== "rig" || x == null) return false;
  return !!document.elementFromPoint(x, y)?.closest("#rig-tricky-box");
}

/* Running job: a filled bar while courses import or the front end compiles
   (the log counts both), a sweeping bar until a job reports its steps. */
function trickyProgress(p) {
  if (!p || !p.total) {
    return `<div class="tricky-progress">
      <p class="tricky-busy">Working — the last log line appears below.</p>
      <div class="build-progress"><span class="build-bar"></span></div>
    </div>`;
  }
  const current = Math.min(p.done + 1, p.total);
  const pct = Math.round((p.done / p.total) * 100);
  return `<div class="tricky-progress">
    <p class="tricky-busy"><span>${escapeHtml(p.label)}</span><b>${current} of ${p.total}</b></p>
    <div class="build-progress determinate" role="progressbar" aria-valuemin="0" aria-valuemax="${p.total}" aria-valuenow="${p.done}">
      <span class="build-bar" style="width: ${Math.max(pct, 3)}%"></span>
    </div>
  </div>`;
}

/* Where the music plugin plays Tricky's songs. Every mode's text is on the
   card all the time: the choice should be readable before it is made. */
// The launcher installs its plugins into the engine on start and after each
// engine build; a plugin folder it did not make is left alone.
const PLUGIN_MISSING =
  "The plugin is not in the engine's plugin folder. s2X3 puts it there on start and after every engine build. A folder of the same name that s2X3 did not make is left alone.";

const TRICKY_MUSIC_MODES = [
  ["courses", "Courses", "Tricky's songs on the Tricky courses. SSX 3 keeps its own music."],
  ["mix", "Mixed", "On every event, Tricky's songs take turns with SSX 3's playlist."],
  ["all", "Tricky", "Only Tricky's songs, on every event."],
];
let trickyRenderToken = 0;

/* The tab: the disc every Tricky plugin reads (top), one card per plugin,
   and the job both share (bottom). A render builds the pane off screen and
   swaps it in, so a refresh never blanks the tab. */
/* The SSX Tricky disc: one for every Tricky plugin, chosen in Setup. */
function trickyDiscBar(t, done) {
  const disc = document.createElement("section");
  disc.className = "tricky-disc";
  disc.innerHTML = `
    <div class="tricky-drop ${t.iso_ok ? "has-disc" : ""}" role="button" tabindex="0">
      <span class="tricky-badge">ISO</span>
      <div class="tricky-drop-text">
        <b>${t.iso_ok ? escapeHtml(trickyFileName(t.iso)) : "Drop your SSX Tricky disc image"}</b>
        <small>${
          t.iso_ok
            ? `${escapeHtml(t.serial || "SLUS-20326")} · click or drop to replace`
            : escapeHtml(t.iso_note || "SLUS-20326 (USA) · .iso or .bin · click to choose")
        }</small>
      </div>
      <span class="tricky-drop-state">${t.iso_ok ? "disc ok" : "no disc"}</span>
    </div>`;
  const drop = disc.querySelector(".tricky-drop");
  const pick = async () => {
    try {
      await call("tricky_choose_iso");
      toast("Tricky disc set");
    } catch (e) {
      /* cancelled or already reported */
    }
    done();
  };
  drop.addEventListener("click", pick);
  drop.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      pick();
    }
  });
  return disc;
}

async function renderTricky(el) {
  clearTimeout(trickyPoll);
  const token = ++trickyRenderToken;
  let data;
  try {
    data = await call("tricky_state");
  } catch (e) {
    if (token !== trickyRenderToken) return;
    el.innerHTML = `<div class="tex-pane tricky-pane"><p class="tex-empty">${escapeHtml(String(e))}</p></div>`;
    return;
  }
  if (token !== trickyRenderToken || !pluginView()) return;
  const t = data.tricky;
  const idle = !t.busy;
  // The menu tab shows the menu plugin alone: it changes SSX 3's own menus
  // and needs no Tricky disc.
  const menuView = pluginView() === "menu";
  const pane = document.createElement("div");
  pane.className = "tex-pane tricky-pane" + (menuView ? " menu-view" : " tricky-view");
  pane.dataset.view = pluginView();
  const refresh = () => renderTricky(el);
  const step = (ok, label, detail, action = "") => `
    <li class="${ok ? "ok" : "todo"}">
      <span class="tricky-dot"></span>
      <div><b>${escapeHtml(label)}</b><small>${escapeHtml(detail)}</small></div>
      ${action}
    </li>`;
  const act = (name, label) => `<button class="ghost small" data-act="${name}">${label}</button>`;

  // The disc lives in Setup; without it the plugins here can do nothing.
  if (!menuView && !t.iso_ok) {
    const need = document.createElement("section");
    need.className = "tricky-need";
    need.innerHTML = `<p>Needs the SSX Tricky disc. Choose it in Setup.</p><button class="ghost small">Open Setup</button>`;
    need.querySelector("button").addEventListener("click", () => selectMain("rig"));
    pane.append(need);
  }

  // ── courses ──
  const courses = document.createElement("section");
  courses.className = "tricky-card" + (t.enabled && t.installed ? " on" : "");
  courses.innerHTML = `
    <div class="tricky-head">
      <div class="tricky-title">
        <b>Courses</b>
        <small>${t.installed ? `${escapeHtml(t.peak || "Peak Tricky")} · ${t.events} events · SSX 3 physics` : "SSX Tricky's courses as a peak of their own"}</small>
      </div>
      <button class="pill-switch" role="switch" aria-checked="${t.enabled}" ${t.installed && idle ? "" : "disabled"} aria-label="Tricky courses"><span class="knob"></span></button>
    </div>
    <ul class="tricky-steps">
      ${step(t.installed, "Plugin", t.installed ? t.plugin_dir : "not installed · the download is code only, a few MB", t.installed ? "" : act("install", "Download"))}
      ${step(t.prepared, "Courses", t.prepared ? "made from your disc" : t.iso_ok ? "not made yet" : "needs the disc", t.installed && t.iso_ok && !t.prepared && idle ? act("prepare", "Prepare") : "")}
    </ul>`;
  if (!menuView) pane.append(courses);
  const toggle = courses.querySelector(".pill-switch");
  toggle.addEventListener("click", async () => {
    // In place: the rest of the tab does not depend on the switch.
    const on = toggle.getAttribute("aria-checked") !== "true";
    toggle.setAttribute("aria-checked", String(on));
    courses.classList.toggle("on", on);
    try {
      await call("tricky_set_enabled", { enabled: on });
    } catch (e) {
      refresh();
    }
  });

  // ── music: listed once its plugin is in the engine's plugin folder ──
  const music = document.createElement("section");
  music.className = "tricky-card";
  if (t.music_installed) {
    const ready = t.music_prepared && t.custom_built;
    let musicOn = t.music_on && ready;
    music.classList.toggle("on", musicOn);
    const current = TRICKY_MUSIC_MODES.some((m) => m[0] === t.music) ? t.music : "courses";
    music.innerHTML = `
      <div class="tricky-head">
        <div class="tricky-title">
          <b>Music</b>
          <small>SSX Tricky's soundtrack, 19 songs</small>
        </div>
        <button class="pill-switch" role="switch" aria-checked="${musicOn}" ${ready && idle ? "" : "disabled"} aria-label="Tricky music"><span class="knob"></span></button>
      </div>
      <div class="tricky-modes" data-advanced role="radiogroup" aria-label="Where SSX Tricky's songs play">
        ${TRICKY_MUSIC_MODES.map(
          ([id, label, text]) => `
          <button class="tricky-mode${id === current ? " active" : ""}" role="radio" aria-checked="${id === current}" data-music="${id}" ${musicOn && idle ? "" : "disabled"}>
            <span class="tricky-radio"></span>
            <span class="tricky-mode-text"><b>${label}</b><small>${escapeHtml(text)}</small></span>
          </button>`,
        ).join("")}
      </div>
      <ul class="tricky-steps">
        ${step(t.music_prepared, "Songs", t.music_prepared ? "made from your discs" : t.iso_ok ? "not made yet · about 0.9 GB" : "needs the disc", t.iso_ok && !t.music_prepared && idle ? act("music_prepare", "Prepare") : "")}
      </ul>`;
    const buttons = [...music.querySelectorAll("[data-music]")];
    const musicToggle = music.querySelector(".pill-switch");
    musicToggle.addEventListener("click", async () => {
      // In place: off keeps the chosen place, greyed out.
      musicOn = musicToggle.getAttribute("aria-checked") !== "true";
      musicToggle.setAttribute("aria-checked", String(musicOn));
      music.classList.toggle("on", musicOn);
      buttons.forEach((b) => (b.disabled = !musicOn));
      try {
        await call("tricky_set_music_on", { enabled: musicOn });
      } catch (e) {
        refresh();
      }
    });
    buttons.forEach((button) => {
      button.addEventListener("click", async () => {
        if (button.classList.contains("active")) return;
        const mark = (id) =>
          buttons.forEach((b) => {
            const on = b.dataset.music === id;
            b.classList.toggle("active", on);
            b.setAttribute("aria-checked", String(on));
          });
        const before = buttons.find((b) => b.classList.contains("active"))?.dataset.music;
        mark(button.dataset.music);
        try {
          await call("tricky_set_music", { mode: button.dataset.music });
        } catch (e) {
          mark(before);
        }
      });
    });
  } else {
    music.classList.add("soon");
    music.innerHTML = `
      <div class="tricky-head">
        <div class="tricky-title">
          <b>Music</b>
          <small>SSX Tricky's soundtrack</small>
        </div>
      </div>
      <p class="tricky-note">${t.music_note ? `Not installed: the plugin ${escapeHtml(t.music_note)}.` : PLUGIN_MISSING}</p>`;
  }
  if (!menuView) pane.append(music);

  // ── HUD: listed once its plugin is in the engine's plugin folder ──
  if (t.hud_installed && !menuView) {
    const hudReady = t.hud_prepared && t.custom_built;
    const hudParts = [
      ["meter", "Tricky meter", "Boost meter, TRICKY letters and the trick pill"],
      ["layout", "Layout", "Tricky's arrangement of speed, time and place"],
      ["font", "Font", "Tricky's font in the HUD and the menus"],
    ];
    const hud = document.createElement("section");
    hud.className = "tricky-card" + (t.hud && hudReady ? " on" : "");
    hud.innerHTML = `
      <div class="tricky-head">
        <div class="tricky-title">
          <b>HUD</b>
          <small>SSX Tricky's HUD in SSX 3. Choose what to take from it.</small>
        </div>
        <button class="pill-switch" role="switch" data-hud="enabled" aria-checked="${t.hud && hudReady}" ${hudReady && idle ? "" : "disabled"} aria-label="Tricky HUD"><span class="knob"></span></button>
      </div>
      <ul class="tricky-parts" data-advanced>
        ${hudParts
          .map(
            ([key, label, detail]) => `
        <li>
          <span class="tricky-mode-text"><b>${label}</b><small>${detail}</small></span>
          <button class="pill-switch small" role="switch" data-hud="${key}" aria-checked="${!!t.hud_parts[key]}" ${hudReady && idle && t.hud ? "" : "disabled"} aria-label="${label}"><span class="knob"></span></button>
        </li>`,
          )
          .join("")}
      </ul>
      <p class="tricky-note" data-advanced>Uber tricks light the TRICKY letters: yellow, orange, red. All red is SUPER UBER. Single player only.</p>
      <ul class="tricky-steps">
        ${step(t.hud_prepared, "Pictures", t.hud_prepared ? "made from your discs" : t.iso_ok ? "not made yet" : "needs the disc", t.iso_ok && !t.hud_prepared && idle ? act("hud_prepare", "Prepare") : "")}
      </ul>`;
    pane.append(hud);
    hud.querySelectorAll("[data-hud]").forEach((toggle) => {
      toggle.addEventListener("click", async () => {
        const part = toggle.dataset.hud;
        const on = toggle.getAttribute("aria-checked") !== "true";
        toggle.setAttribute("aria-checked", String(on));
        if (part === "enabled") {
          hud.classList.toggle("on", on);
          hud.querySelectorAll(".tricky-parts [data-hud]").forEach((b) => (b.disabled = !on));
        }
        try {
          await call("tricky_set_hud", { part, enabled: on });
        } catch (e) {
          refresh();
        }
      });
    });
  }

  // ── menu colours: listed once its plugin is in the engine's plugin folder ──
  if (menuView && !t.menu_installed) {
    const none = document.createElement("section");
    none.className = "tricky-card";
    none.innerHTML = `
      <div class="tricky-head">
        <div class="tricky-title"><b>Menu</b><small>SSX 3's menus in fresher colours</small></div>
      </div>
      <p class="tricky-note">${PLUGIN_MISSING}</p>`;
    pane.append(none);
  }
  if (t.menu_installed && menuView) {
    const menuReady = t.menu_prepared && t.custom_built;
    const parts = [
      ["colours", "Colours", "Every colour a little more saturated and brighter"],
      ["panels", "Panels", "The dark panels behind text in a lighter blue"],
      ["selection", "Selection", "The selected row in a clear orange instead of brown"],
      ["rows", "Menu text", "White text really white instead of light grey"],
      ["graphics", "Pictures", "The big 3, mountain, arrows and icons redrawn four times larger, a sharp logo in the corner"],
    ];
    const menu = document.createElement("section");
    menu.className = "tricky-card" + (t.menu.enabled && menuReady ? " on" : "");
    menu.innerHTML = `
      <div class="tricky-head">
        <div class="tricky-title">
          <b>Fresh menu</b>
          <small>SSX 3's menus in fresher colours, with sharper pictures. Needs only the SSX 3 disc.</small>
        </div>
        <button class="pill-switch" role="switch" data-menu="enabled" aria-checked="${t.menu.enabled && menuReady}" ${menuReady && idle ? "" : "disabled"} aria-label="Menu colours"><span class="knob"></span></button>
      </div>
      <ul class="tricky-parts" data-advanced>
        ${parts
          .map(
            ([key, label, detail]) => `
        <li>
          <span class="tricky-mode-text"><b>${label}</b><small>${detail}</small></span>
          <button class="pill-switch small" role="switch" data-menu="${key}" aria-checked="${!!t.menu[key]}" ${menuReady && idle && t.menu.enabled ? "" : "disabled"} aria-label="${label}"><span class="knob"></span></button>
        </li>`,
          )
          .join("")}
      </ul>
      <ul class="tricky-steps">
        ${step(t.menu_prepared, "Menu files", t.menu_prepared ? "made from your SSX 3 disc" : "not made yet", !t.menu_prepared && idle ? act("menu_prepare", "Prepare") : "")}
        ${step(t.menu_graphics_built, "Menu pictures", (t.menu_graphics_built ? "redrawn from your disc's textures" : "not redrawn yet") + (t.menu_logo ? ", with your own logo (menu-logo.png)" : ""), idle ? act("menu_graphics", "Redraw") : "")}
      </ul>`;
    pane.append(menu);
    menu.querySelectorAll("[data-menu]").forEach((toggle) => {
      toggle.addEventListener("click", async () => {
        const part = toggle.dataset.menu;
        const on = toggle.getAttribute("aria-checked") !== "true";
        toggle.setAttribute("aria-checked", String(on));
        if (part === "enabled") {
          menu.classList.toggle("on", on);
          menu.querySelectorAll(".tricky-parts [data-menu]").forEach((b) => (b.disabled = !on));
        }
        try {
          await call("tricky_set_menu", { part, enabled: on });
        } catch (e) {
          refresh();
        }
      });
    });
  }

  // ── the game build and the job: shared by the plugins ──
  const job = document.createElement("section");
  job.className = "tricky-job";
  job.innerHTML = `
    <ul class="tricky-steps">
      ${step(t.custom_built, "Game build", t.custom_built ? "ssx3-custom, with the plugins' code" : "the plugins' code is not built yet", t.installed && t.prepared && !t.custom_built && idle ? act("build", "Build") : "")}
    </ul>
    ${t.busy ? trickyProgress(t.progress) : ""}
    ${t.busy ? `<div class="job-actions"><button class="ghost small" data-cancel-job>Cancel</button></div>` : ""}
    <pre class="tricky-log" ${t.busy ? "" : "data-advanced"}>${escapeHtml(t.log || "no job yet")}</pre>`;
  pane.append(job);
  job.querySelector("[data-cancel-job]")?.addEventListener("click", async () => {
    await call("job_cancel", { kind: "tricky" }).catch(() => {});
    toast("Tricky job cancelled");
    refresh();
  });

  pane.querySelectorAll("[data-act]").forEach((button) => {
    button.addEventListener("click", async () => {
      const name = button.dataset.act;
      button.disabled = true;
      button.textContent = name === "install" ? "Downloading…" : "Working…";
      try {
        await call(`tricky_${name}`);
      } catch (e) {
        /* call() already showed the message */
      }
      refresh();
    });
  });

  // Keep the log's scroll position and the focused control across a swap.
  const focused = document.activeElement?.closest?.(".tricky-pane") ? document.activeElement : null;
  const focusKey = focused?.dataset.music || focused?.dataset.act || (focused?.classList.contains("pill-switch") ? "switch" : "");
  el.replaceChildren(pane);
  const log = pane.querySelector(".tricky-log");
  if (log) log.scrollTop = log.scrollHeight;
  if (focusKey) {
    (focusKey === "switch"
      ? pane.querySelector(".pill-switch")
      : pane.querySelector(`[data-music="${focusKey}"], [data-act="${focusKey}"]`)
    )?.focus();
  }
  if (t.busy) {
    trickyPoll = setTimeout(() => {
      if (pluginView()) refresh();
    }, 1500);
  }
}

async function renderTextures(el) {
  const token = ++texRenderToken;
  if (!el.querySelector(".tex-textures-pane")) {
    el.innerHTML =
      '<div class="tex-pane tex-textures-pane"><p class="muted">Loading textures…</p></div>';
  }
  const pane = el.querySelector(".tex-textures-pane");
  let status, packs;
  try {
    [status, packs] = await Promise.all([call("textures_status"), call("textures_list")]);
  } catch (e) {
    if (token === texRenderToken) {
      pane.innerHTML = `<p class="tex-error">${escapeHtml(String(e))}</p>`;
    }
    return;
  }
  if (token !== texRenderToken) return;
  pane.innerHTML = "";
  pane.append(texSource(status), texUpscale(status), texPacks(packs));
}

function refreshTextures() {
  if (activeTab !== "textures") return;
  const el = $("fields");
  if (!el) return;
  el.innerHTML = "";
  renderTextures(el);
}

function texSource(status) {
  const sec = document.createElement("section");
  sec.className = "tex-source";
  const busy = texJob.state === "running" || texJob.state === "progress";
  const reading = texJob.kind === "read" && busy;
  const failed = texJob.kind === "read" && texJob.state === "error";
  const ready = !status.needs_read && status.dump_count > 0;
  const pill = reading
    ? '<span class="tex-pill busy">Reading</span>'
    : ready
      ? '<span class="tex-pill ok">Up to date</span>'
      : `<span class="tex-pill warn">${status.iso_present ? "Re-read" : "No disc"}</span>`;
  const copy = reading
    ? texJob.count != null
      ? `${texNum(texJob.count)} textures read …`
      : texJob.message || "Reading textures from the disc …"
    : status.dump_count
      ? `${texNum(status.dump_count)} textures${status.read_at ? ` · read ${texDate(status.read_at)}` : ""}`
      : status.iso_present
        ? "Nothing read yet"
        : "Pick a disc image first";
  sec.innerHTML = `
    <span class="tex-disc">${texIcon("disc", 21)}</span>
    <div class="tex-copy">
      <div class="tex-title"><b>Disc textures</b>${pill}</div>
      <small data-dump-copy>${escapeHtml(copy)}</small>
      ${
        !reading && status.needs_read && status.dump_count > 0
          ? `<small class="tex-reason">${escapeHtml(status.reason)}</small>`
          : ""
      }
      ${failed ? `<small class="tex-error">${escapeHtml(texJob.message)}</small>` : ""}
    </div>
    <div class="tex-actions">
      ${
        reading
          ? `<button class="tex-btn" data-cancel-job="textures-read">${texIcon("stop")}<span>Cancel</span></button>`
          : `<button class="tex-btn primary" data-reread ${busy || !status.iso_present ? "disabled" : ""}>
        ${texIcon("refresh")}<span>Re-read disc</span>
      </button>`
      }
      <button class="tex-tool" data-open-dump title="Open texture folder" aria-label="Open texture folder">${texIcon("folder")}</button>
    </div>`;
  sec.querySelector("[data-reread]")?.addEventListener("click", startRead);
  bindJobCancel(sec);
  sec.querySelector("[data-open-dump]").addEventListener("click", () =>
    call("textures_open_folder", { id: "" }).catch(() => {}),
  );
  return sec;
}

function texUpscale(status) {
  const sec = document.createElement("section");
  sec.className = "tex-hd";
  const busy = texJob.state === "running" || texJob.state === "progress";
  const running = texJob.kind === "upscale" && busy;
  const failed = texJob.kind === "upscale" && texJob.state === "error";
  const has = status.hd_count > 0;
  const can = status.dump_count > 0;
  const m = /^\[(\d+)\s*\/\s*(\d+)\]/.exec(texJob.message || "");
  const pct = m ? Math.min(100, (Number(m[1]) / Math.max(1, Number(m[2]))) * 100) : 0;
  sec.innerHTML = `
    <span class="tex-spark">${texIcon("sparkles", 21)}</span>
    <div class="tex-copy">
      <div class="tex-title"><b>HD upscale</b>
        ${has ? `<span class="tex-pill ok">${texNum(status.hd_count)} textures</span>` : '<span class="tex-pill">Not created</span>'}
      </div>
      <small>4× AI upscale of ${status.dump_count ? `all ${texNum(status.dump_count)} disc textures` : "the disc textures"}. Runs locally; no files leave this PC.</small>
      ${
        running
          ? `<div class="tex-progress${m ? "" : " indeterminate"}"><span${m ? ` style="width:${pct}%"` : ""}></span></div>
             <small class="tex-live" data-job-line>${escapeHtml(texJob.message || "Starting…")}</small>`
          : ""
      }
      ${failed ? `<small class="tex-error">${escapeHtml(texJob.message)}</small>` : ""}
      ${!can && !running ? '<small class="tex-hint">Re-read the disc first — the upscaler needs the texture dump.</small>' : ""}
    </div>
    <div class="tex-actions">
      ${
        has
          ? `<span class="tex-toggle"><span>Active</span><button class="pill-switch" data-hd-switch role="switch" aria-checked="${status.hd_enabled}" ${busy ? "disabled" : ""} title="${status.hd_enabled ? "On" : "Off"}"><span class="knob"></span></button></span>`
          : ""
      }
      ${
        running
          ? `<button class="tex-btn" data-cancel-job="textures-upscale">${texIcon("stop")}<span>Cancel</span></button>`
          : `<button class="tex-btn" data-upscale ${can && !busy ? "" : "disabled"}>
        ${texIcon("sparkles")}<span>${busy ? "Wait…" : has ? "Rebuild" : "Create pack"}</span>
      </button>`
      }
    </div>`;
  sec.querySelector("[data-upscale]")?.addEventListener("click", startUpscale);
  bindJobCancel(sec);
  const sw = sec.querySelector("[data-hd-switch]");
  if (sw) {
    sw.addEventListener("click", async () => {
      await call("textures_toggle", { id: "hd-upscale", enabled: !status.hd_enabled }).catch(
        () => {},
      );
      refreshTextures();
    });
  }
  return sec;
}

/* Cancel buttons of a running job: `data-cancel-job="<kind>"`. */
function bindJobCancel(root) {
  root.querySelectorAll("[data-cancel-job]").forEach((b) =>
    b.addEventListener("click", async () => {
      b.disabled = true;
      await call("job_cancel", { kind: b.dataset.cancelJob }).catch(() => {});
    }),
  );
}

function texPacks(packs) {
  const sec = document.createElement("section");
  sec.className = "tex-packs";
  // The HD pack has its own card above; a pack a launcher feature makes
  // (Xbox prompts, menu pictures) shows at that feature, not here.
  const shown = packs.filter((p) => p.id !== "hd-upscale" && !p.managed);
  const on = shown.filter((p) => p.enabled).length;
  sec.innerHTML = `
    <div class="tex-packs-head">
      <div>
        <b>Texture packs</b>
        <small>${shown.length ? `${on} of ${shown.length} active` : "No packs installed"}</small>
      </div>
      <div class="menu-wrap tex-add">
        <button class="tex-btn small" data-add>${texIcon("plus")}<span>Add pack</span>${texIcon("chevron", 13)}</button>
        <div class="menu" data-add-menu hidden>
          <button data-import="zip">Import ZIP…</button>
          <button data-import="folder">Import folder…</button>
        </div>
      </div>
    </div>
    <div class="tex-pack-grid"></div>`;
  const menu = sec.querySelector("[data-add-menu]");
  sec.querySelector("[data-add]").addEventListener("click", () => (menu.hidden = !menu.hidden));
  sec.querySelectorAll("[data-import]").forEach((b) => {
    b.addEventListener("click", async () => {
      menu.hidden = true;
      const cmd = b.dataset.import === "zip" ? "textures_pick_import" : "textures_pick_import_folder";
      try {
        await call(cmd, {});
        refreshTextures();
      } catch {
        // `call` already reported anything that is not a cancel.
      }
    });
  });
  const grid = sec.querySelector(".tex-pack-grid");
  if (!shown.length) {
    grid.insertAdjacentHTML(
      "beforeend",
      '<p class="tex-empty">No packs yet. Import a ZIP, or create the HD pack above.</p>',
    );
    return sec;
  }
  shown.forEach((p) => grid.append(texPack(p)));
  return sec;
}

function texPack(pack) {
  const card = document.createElement("article");
  card.className = "tex-pack" + (pack.enabled ? " on" : "");
  const meta = [
    pack.author,
    pack.version,
    `${texNum(pack.texture_count)} ${pack.texture_count === 1 ? "texture" : "textures"}`,
  ]
    .filter(Boolean)
    .join(" · ");
  const tag =
    pack.id === "xbox-buttons" ? "button patch" : pack.kind === "own-art" ? "own art" : pack.kind;
  card.innerHTML = `
    <div class="tex-pack-head">
      <div class="tex-pack-title"><b>${escapeHtml(pack.name)}</b><span class="tex-tag">${escapeHtml(tag)}</span></div>
      <button class="pill-switch" role="switch" aria-checked="${pack.enabled}" title="${pack.enabled ? "On" : "Off"}"><span class="knob"></span></button>
    </div>
    <small class="tex-pack-meta" data-advanced>${escapeHtml(meta)}</small>
    ${pack.error ? `<small class="tex-error">${escapeHtml(pack.error)}</small>` : ""}
    ${
      pack.conflicts
        ? `<small class="tex-error" data-advanced>${texNum(pack.conflicts)} ${pack.conflicts === 1 ? "texture overlaps" : "textures overlap"} another active pack - the one higher in the order wins</small>`
        : ""
    }
    <div class="tex-pack-foot">
      <span class="tex-pack-state">${pack.enabled ? "Active" : "Off"}</span>
      <div class="tex-pack-tools" data-advanced>
        ${
          pack.conflicts
            ? `<button class="tex-tool" data-move="up" title="Win overlaps: move up" aria-label="Move up">${texIcon("up", 15)}</button>
               <button class="tex-tool" data-move="down" title="Yield overlaps: move down" aria-label="Move down">${texIcon("down", 15)}</button>`
            : ""
        }
        <button class="tex-tool" data-open title="Open folder" aria-label="Open folder">${texIcon("folder", 15)}</button>
        <button class="tex-tool danger" data-del title="Remove pack" aria-label="Remove pack">${texIcon("trash", 15)}</button>
      </div>
    </div>`;
  for (const img of pack.previews ?? []) {
    if (!hasTauri || !window.__TAURI__.core?.convertFileSrc) break;
    const prev = document.createElement("img");
    prev.className = "tex-pack-preview";
    prev.src = window.__TAURI__.core.convertFileSrc(img);
    prev.alt = `${pack.name} preview`;
    card.querySelector(".tex-pack-foot").before(prev);
  }
  card.querySelector(".pill-switch").addEventListener("click", async () => {
    await call("textures_toggle", { id: pack.id, enabled: !pack.enabled }).catch(() => {});
    refreshTextures();
  });
  card.querySelector("[data-open]").addEventListener("click", () =>
    call("textures_open_folder", { id: pack.id }).catch(() => {}),
  );
  card.querySelectorAll("[data-move]").forEach((b) =>
    b.addEventListener("click", async () => {
      await call("textures_move", { id: pack.id, up: b.dataset.move === "up" }).catch(() => {});
      refreshTextures();
    }),
  );
  const del = card.querySelector("[data-del]");
  let armed = false;
  let reset = null;
  const disarm = () => {
    armed = false;
    clearTimeout(reset);
    del.classList.remove("armed");
    del.innerHTML = texIcon("trash", 15);
    del.title = "Remove pack";
    del.setAttribute("aria-label", "Remove pack");
  };
  del.addEventListener("click", async () => {
    if (!armed) {
      armed = true;
      del.classList.add("armed");
      del.innerHTML = texIcon("alert", 15);
      del.title = "Click again to remove";
      del.setAttribute("aria-label", "Click again to remove");
      reset = setTimeout(disarm, 3500);
      return;
    }
    disarm();
    await call("textures_remove", { id: pack.id }).catch(() => {});
    refreshTextures();
  });
  return card;
}

async function startRead() {
  texJob = { kind: "read", state: "running", message: "Reading textures from the disc …", count: null };
  refreshTextures();
  try {
    await call("textures_extract", {});
  } catch (e) {
    texJob = { kind: "read", state: "error", message: String(e), count: null };
    refreshTextures();
  }
}

async function startUpscale() {
  texJob = { kind: "upscale", state: "running", message: "Starting the upscaler …", count: null };
  refreshTextures();
  try {
    await call("textures_upscale", {});
  } catch (e) {
    texJob = { kind: "upscale", state: "error", message: String(e), count: null };
    refreshTextures();
  }
}

function texJobEvent(kind, payload) {
  const state = payload?.state ?? "";
  const message = payload?.message ?? "";
  if (state === "done") {
    toast(kind === "read" ? `Disc textures: ${message}` : "HD pack ready");
    texJob = { kind, state: "", message: "", count: null };
  } else if (state === "cancelled") {
    toast(message || "Cancelled");
    texJob = { kind, state: "", message: "", count: null };
  } else if (state === "error") {
    toast(kind === "read" ? `Reading failed: ${message}` : `HD upscale failed: ${message}`, true);
    texJob = { kind, state: "error", message, count: null };
  } else {
    texJob = { kind, state, message, count: payload?.count ?? null };
  }
  if (activeTab !== "textures") return;
  const live =
    texJob.kind === "read" ||
    document.querySelector(".tex-textures-pane [data-job-line]");
  if (state === "progress" && live) {
    updateTexLive();
  } else {
    refreshTextures();
  }
}

function updateTexLive() {
  const pane = document.querySelector(".tex-textures-pane");
  if (!pane) return;
  pane.querySelectorAll("[data-job-line]").forEach((el) => (el.textContent = texJob.message));
  const copy = pane.querySelector("[data-dump-copy]");
  if (copy && texJob.kind === "read") {
    copy.textContent =
      texJob.count != null ? `${texNum(texJob.count)} textures read …` : texJob.message;
  }
  const bar = pane.querySelector(".tex-progress span");
  if (bar) {
    const m = /^\[(\d+)\s*\/\s*(\d+)\]/.exec(texJob.message);
    if (m) bar.style.width = `${Math.min(100, (Number(m[1]) / Math.max(1, Number(m[2]))) * 100)}%`;
  }
}
function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveSettings, 350);
}

/* A launcher-scope field saves through its own command (s2X3's config),
   not into the engine's settings file. */
async function saveLauncherField(el) {
  if (el.dataset.key !== "ui.buttons") return;
  try {
    const next = await call("set_buttons", { value: el.value });
    render(next, true);
    toast(`Button prompts: ${el.selectedOptions[0]?.textContent ?? el.value}`);
  } catch (e) {
    el.value = state.buttons;
  }
}

async function saveSettings() {
  // Only what the engine can use is sent; a half-typed value waits.
  // And only what changed: an untouched switch must not be written into
  // the engine's file as an explicit "off".
  const values = {};
  for (const [key, value] of Object.entries(collect())) {
    const f = state.schema.find((x) => x.key === key);
    if (!f || !inputValid(f, value)) continue;
    const saved = state.values[key] ?? "";
    const same = f.kind === "bool" ? (value !== "0") === (saved !== "" && saved !== "0") : value === saved;
    if (!same) values[key] = value;
  }
  if (!Object.keys(values).length) return;
  // The pane holds one tab: these keys change, every other setting stays.
  const next = await call("save_settings", { values });
  state = next;
  lastStateJson = JSON.stringify(next);
  markChanged();
  $("settings-state").textContent = "saved";
  setTimeout(() => ($("settings-state").textContent = "F10 opens them in the game too"), 1800);
}

/* A change still waiting for its save is written now, before the fields
   are rebuilt (tab, main tab or mode switch). */
function flushPendingSave() {
  if (!saveTimer) return;
  clearTimeout(saveTimer);
  saveTimer = null;
  saveSettings().catch(() => {});
}

function selectTab(id) {
  if (id === activeTab) return;
  flushPendingSave();
  activeTab = id;
  localStorage.setItem("settingsTab", id);
  render(state, true);
}

/* ---- Play session ---------------------------------------------------- */

function playTime(seconds) {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  return h ? `${h} h ${m} min` : `${m} min`;
}

function clock(seconds) {
  const h = Math.floor(seconds / 3600);
  const m = String(Math.floor((seconds % 3600) / 60)).padStart(h ? 2 : 1, "0");
  const sec = String(seconds % 60).padStart(2, "0");
  return h ? `${h}:${m}:${sec}` : `${m}:${sec}`;
}

let sessionTick = null;

/* The Play button is the session: PLAY while nothing runs, STOP with the
   running clock while the game is up. */
function renderSession() {
  if (!state) return;
  const running = !!state.game?.running;
  const preview = forcedSetup();
  const ready = !preview && state.binary.state === "ready" && state.disc.state === "ready";
  const btn = $("play");
  const sub = $("play-sub");
  btn.classList.toggle("running", running);
  document.body.classList.toggle("game-running", running);
  btn.querySelector(".play-label").textContent = running ? "STOP" : "PLAY";
  $("play-more").hidden = running || !ready || !state.variants?.length;
  clearInterval(sessionTick);
  sessionTick = null;
  if (running) {
    btn.disabled = false;
    const tick = () => {
      const secs = Math.max(0, Math.floor(Date.now() / 1000) - state.game.started_at);
      sub.textContent = `playing · ${clock(secs)}`;
    };
    tick();
    sessionTick = setInterval(tick, 1000);
    sub.hidden = false;
    btn.setAttribute("aria-label", "Stop the game");
    btn.setAttribute("title", "Stop the game");
  } else {
    const reason = state.binary.state !== "ready" ? "engine not built" : "choose a disc image";
    btn.disabled = !ready || buildBusy;
    sub.textContent = ready ? "" : reason;
    sub.hidden = ready;
    btn.setAttribute("aria-label", ready ? "Play" : `Play — ${reason}`);
    btn.setAttribute("title", ready ? "Play" : reason);
  }
  updateIdle();
}

let launching = false;

async function play(variant = null) {
  if (launching || !state || state.game?.running) return;
  const btn = $("play");
  launching = true;
  btn.disabled = true;
  try {
    await call("launch", { variant });
    await refreshState();
  } catch (e) {
    /* call() already showed the message */
  } finally {
    launching = false;
    renderSession();
  }
}

async function stopGame() {
  const ok = await askConfirm(
    "Stop the game?",
    "The game closes right away. Progress since the last save on the memory card is lost.",
    "Stop",
    true,
  );
  if (!ok) return;
  await call("game_stop").catch(() => {});
}

function playButton() {
  if (state?.game?.running) stopGame();
  else play();
}

async function copyDiagnostics() {
  try {
    const text = await call("diagnostics");
    await navigator.clipboard.writeText(text);
    toast("Diagnostics copied - paste them into the bug report");
  } catch (e) {
    toast(`Could not copy the diagnostics: ${e}`, true);
  }
}

/* The game ended: say how, and keep a crash on screen with what the
   engine logged last. */
function gameExited(exit) {
  refreshState().catch(() => {});
  refreshSaves().catch(() => {}); // new records and save data
  if (exit?.ok) {
    toast(`Session ended · ${playTime(exit.seconds)}`);
    return;
  }
  const how = exit?.code != null ? `exit code ${exit.code}` : "it was ended from outside";
  const last = (exit?.tail || "").trim().split("\n").pop() || "";
  toast(
    `The game ended unexpectedly (${how}).${last ? ` Last log line: ${last}` : ""}`,
    true,
    { label: "Copy diagnostics", run: copyDiagnostics },
  );
  if ($("logbox").open) loadLog();
}

/* Idle: with the game up or the window in the background, the launcher's
   animations stop so they cost the game nothing. */
function updateIdle() {
  const idle = !!state?.game?.running || document.hidden || !document.hasFocus();
  document.body.classList.toggle("idle", idle);
}

window.addEventListener("error", (e) => {
  const el = document.getElementById("toast");
  if (el) {
    el.textContent = `UI error: ${e.message}`;
    el.classList.add("show", "bad");
  }
});
window.addEventListener("unhandledrejection", (e) => {
  const el = document.getElementById("toast");
  if (el) {
    el.textContent = `UI error: ${e.reason?.message ?? e.reason}`;
    el.classList.add("show", "bad");
  }
});

async function refreshState() {
  render(await call("state"));
}

/* The background refresh: never while a field is being edited or a change
   is still on its way to the engine's file. */
function refreshIfIdle() {
  const tag = document.activeElement?.tagName;
  if (saveTimer || dialogOpen() || ["INPUT", "SELECT", "TEXTAREA"].includes(tag)) return;
  refreshState().catch(() => {});
}

function human(bytes) {
  const u = ["B", "KB", "MB", "GB"];
  let v = bytes, i = 0;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(i ? 1 : 0)} ${u[i]}`;
}

async function refreshSaves() {
  renderCards(await call("save_profiles"));
}

let cardSelection = null; // selected profile name
let lastProfiles = [];

/* Show a card's records and make it the target of Export (it does not
   activate it: the Activate button does). */
function selectCard(name) {
  cardSelection = name;
  recordsCard = name;
  recordsCourse = null;
  renderCards(lastProfiles);
}

function humanDate(unixSecs) {
  if (!unixSecs) return "never";
  const d = new Date(unixSecs * 1000);
  return d.toLocaleString([], {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/* The records of one card, below the cards: best times and high scores,
   who rode them and the medal. The `tricky-records` engine plugin writes
   them to a file beside the memory card (a line per event and rider), which
   follows the card through duplicate, backup, export and import. The card
   shown is the active one until another is picked.

   One row per event with its record; a row opens to every rider that
   finished it. Filtered by game and, once there are many, by a search. */
let recordsCard = null;
let recordsGame = "all";
let recordsCourse = new URLSearchParams(location.search).get("records");
let recordsFind = "";
const ordinal = (n) => n + (n % 100 >= 11 && n % 100 <= 13 ? "th" : ["th", "st", "nd", "rd"][n % 10] || "th");
const GAMES = { ssx3: "SSX 3", tricky: "Tricky" };
const MEDALS = { 1: "gold", 2: "silver", 3: "bronze" };
const medal = (place) =>
  MEDALS[place] ? `<i class="medal ${MEDALS[place]}" title="${MEDALS[place]} medal: best place ${ordinal(place)}"></i>` : "";

/* A card's lines by event: the record is the best of an event's riders. */
function recordEvents(records) {
  const events = new Map();
  for (const r of records) {
    const e = events.get(r.event) || {
      event: r.event,
      game: r.game || "tricky",
      kind: r.kind === "freestyle" ? "freestyle" : "race",
      name: r.name,
      discipline: r.discipline || (r.kind === "freestyle" ? "Freestyle" : "Race"),
      riders: [],
      runs: 0,
      last: 0,
      place: null,
    };
    e.riders.push(r);
    e.runs += r.runs || 0;
    e.last = Math.max(e.last, r.last || 0);
    if (r.place != null && (e.place == null || r.place < e.place)) e.place = r.place;
    events.set(r.event, e);
  }
  for (const e of events.values()) {
    const better = (a, b) =>
      e.kind === "race" ? (a.time_ms ?? Infinity) - (b.time_ms ?? Infinity) : (b.score ?? -1) - (a.score ?? -1);
    e.riders.sort(better);
    e.best = e.riders[0];
  }
  return [...events.values()];
}

const recordValue = (e, r) =>
  e.kind === "race" ? (r.time ? escapeHtml(r.time) : "–") : r.score != null ? r.score.toLocaleString("en-US") : "–";

function renderRecords(profiles) {
  const section = $("records");
  const withRecords = profiles.filter((p) => (p.records || []).length);
  const active = profiles.find((p) => p.active);
  const shown =
    profiles.find((p) => p.name === recordsCard) || (active?.records?.length ? active : withRecords[0]) || active;
  // Nothing to show and nothing to explain: no card at all.
  section.hidden = !shown;
  if (!shown) return;
  recordsCard = shown.name;
  const again = () => renderRecords(profiles);

  const picks = $("records-cards");
  picks.innerHTML =
    withRecords.length > 1 || (withRecords.length === 1 && withRecords[0].name !== shown.name)
      ? withRecords
          .concat(withRecords.includes(shown) ? [] : [shown])
          .map(
            (p) =>
              `<button class="records-card ${p.name === shown.name ? "on" : ""}" data-card="${escapeAttr(p.name)}">${escapeHtml(p.name)}</button>`,
          )
          .join("")
      : `<span class="records-of">${escapeHtml(shown.name)}</span>`;
  picks.querySelectorAll("[data-card]").forEach((b) =>
    b.addEventListener("click", () => {
      recordsCard = b.dataset.card;
      recordsCourse = null;
      again();
    }),
  );

  const body = $("records-body");
  const events = recordEvents(shown.records || []);
  if (!events.length) {
    body.innerHTML = `<p class="records-empty">No records on this card yet. Finish an event: its best time or high score, who rode it and the medal are kept here, beside the card.</p>`;
    return;
  }
  const games = [...new Set(events.map((e) => e.game))].sort((a, b) =>
    a === "ssx3" ? -1 : b === "ssx3" ? 1 : a.localeCompare(b),
  );
  if (recordsGame !== "all" && !games.includes(recordsGame)) recordsGame = "all";
  const inGame = events.filter((e) => recordsGame === "all" || e.game === recordsGame);
  // The list of courses is the picker: a row opens to its riders. A search
  // field narrows the list once there are many.
  const needle = recordsFind.trim().toLowerCase();
  const listed = inGame
    .filter((e) => !needle || `${e.name} ${e.discipline}`.toLowerCase().includes(needle))
    .sort((a, b) => b.last - a.last);
  const medals = [1, 2, 3].map((p) => inGame.filter((e) => e.place === p).length);

  const filter = `
    <div class="records-filter">
      ${
        games.length > 1
          ? `<div class="records-games">${["all", ...games]
              .map(
                (g) =>
                  `<button class="records-card ${g === recordsGame ? "on" : ""}" data-game="${escapeAttr(g)}">${g === "all" ? "All" : escapeHtml(GAMES[g] || g)}</button>`,
              )
              .join("")}</div>`
          : ""
      }
      ${inGame.length > 6 || needle ? `<input id="records-find" type="search" placeholder="Find a course" value="${escapeAttr(recordsFind)}" spellcheck="false" />` : `<span class="records-gap"></span>`}
      <span class="records-medals" title="Medals on the courses shown">
        ${medals.map((n, i) => `<i class="medal ${MEDALS[i + 1]}"></i>${n}`).join(" ")}
      </span>
    </div>`;

  // One row per event: medal, course, the best run's rider, the record.
  // Other riders who finished it are named under the rider.
  const row = (e) => {
    const others = e.riders.filter((r) => r.rider && r.rider !== e.best.rider);
    const also = others.length
      ? `<small title="${escapeAttr(others.map((r) => `${r.rider}: ${recordValue(e, r)}`).join("\n"))}">+ ${others
          .slice(0, 2)
          .map((r) => escapeHtml(r.rider))
          .join(", ")}${others.length > 2 ? ` +${others.length - 2}` : ""}</small>`
      : "";
    return `<tr class="records-row">
      <td class="records-medal">${medal(e.place) || `<i class="medal none" title="No medal"></i>`}</td>
      <td><b>${escapeHtml(e.name)}</b><small>${escapeHtml(e.discipline)}${recordsGame === "all" && games.length > 1 ? " · " + escapeHtml(GAMES[e.game] || e.game) : ""}</small></td>
      <td class="records-rider"><b>${e.best.rider ? escapeHtml(e.best.rider) : `<span class="none">rider not recorded</span>`}</b>${also}</td>
      <td><b>${recordValue(e, e.best)}</b><small>${e.runs} ${e.runs === 1 ? "run" : "runs"}</small></td>
    </tr>`;
  };

  body.innerHTML =
    filter +
    (listed.length
      ? `<table class="records-table">${listed.map(row).join("")}</table>`
      : `<p class="records-empty">No course matches “${escapeHtml(recordsFind)}”.</p>`) +
    `<p class="records-note">Runs since the records plugin is in the game. A medal is the best place: 1st, 2nd or 3rd.</p>`;
  body.querySelectorAll("[data-game]").forEach((b) =>
    b.addEventListener("click", () => {
      recordsGame = b.dataset.game;
      again();
    }),
  );
  body.querySelector("#records-find")?.addEventListener("input", (e) => {
    recordsFind = e.target.value;
    again();
    const field = $("records-find");
    field?.focus();
    field?.setSelectionRange(recordsFind.length, recordsFind.length);
  });
}

function renderCards(profiles) {
  lastProfiles = profiles || [];
  const list = $("card-list");
  const on = (profiles || []).find((p) => p.active);
  dockCard = on ? { name: on.name, records: new Set((on.records || []).map((r) => r.event)).size } : { name: "", records: 0 };
  renderDockCard();
  if (!profiles?.length) {
    list.innerHTML = `<p class="muted">no save profiles yet</p>`;
    return;
  }
  list.innerHTML = profiles
    .map((p) => {
      const saves = p.saves.length
        ? p.saves
            .map((s) => `<small>${escapeHtml(s.name)} · ${human(s.bytes)}</small>`)
            .join("")
        : `<small class="muted">${p.exists ? "empty card" : "blank — the game formats it on first play"}</small>`;
      // Best times and high scores of Tricky courses: the engine keeps them
      // off the card, a plugin writes them beside it.
      const records = (p.records || []).length
        ? (() => {
            const n = new Set(p.records.map((r) => r.event)).size;
            return `<button class="card-records-link" data-records title="Show this card's records">${n} ${n === 1 ? "record" : "records"}</button>`;
          })()
        : "";
      return `<div class="card-row ${p.active ? "active" : ""} ${cardSelection === p.name ? "selected" : ""}" data-name="${escapeAttr(p.name)}">
        <button class="card-activate" title="Play on this card">
          <b>${escapeHtml(p.name)}</b>
          <small>${p.active ? "▶ active" : "activate"}</small>
        </button>
        <div class="card-meta">
          <small>${p.exists ? human(p.size) : "not created"}</small>
          <small>${humanDate(p.modified)}</small>
          <small>${p.data_bytes ? human(p.data_bytes) + " save data" : ""}</small>
        </div>
        <div class="card-saves">${saves}</div>
        ${records}
        <div class="card-tools">
          <button class="card-tool" data-tool="duplicate" title="Duplicate">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 1h8a2 2 0 0 1 2 2v8h-2V3H5zM3 5h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z"/></svg>
          </button>
          <button class="card-tool" data-tool="backups" title="Backups">
            <svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${TEX_ICONS.history}</svg>
          </button>
          <button class="card-tool" data-tool="rename" title="Rename">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M11.5 1.5l3 3L6 13l-3.5.5L3 10zM10.5 2.5l3 3"/></svg>
          </button>
          <button class="card-tool card-tool-danger" data-tool="delete" title="Delete">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 2h4l.5 1H14v2H2V3h3.5zM3.5 6h9l-.7 8a1 1 0 0 1-1 .9H5.2a1 1 0 0 1-1-.9z"/></svg>
          </button>
        </div>
      </div>`;
    })
    .join("");
  renderRecords(profiles);
  list.querySelectorAll(".card-row").forEach((row) => {
    row.querySelector("[data-records]")?.addEventListener("click", (e) => {
      e.stopPropagation();
      recordsCard = row.dataset.name;
      renderRecords(profiles);
      $("records").scrollIntoView({ behavior: "smooth", block: "nearest" });
    });
    row.querySelector(".card-activate").addEventListener("click", async () => {
      try {
        renderCards(await call("card_activate", { name: row.dataset.name }));
        toast(`Active card: ${row.dataset.name}`);
      } catch (e) {
        toast(String(e), true);
      }
    });
    row.addEventListener("click", () => selectCard(row.dataset.name));
    row.querySelectorAll(".card-tool").forEach((btn) => {
      btn.addEventListener("click", async (e) => {
        e.stopPropagation();
        const name = row.dataset.name;
        if (btn.dataset.tool === "duplicate") {
          await cardAction("card_duplicate", { name }, "Card duplicated");
        } else if (btn.dataset.tool === "backups") {
          await showBackups(name);
        } else if (btn.dataset.tool === "rename") {
          const next = await askText("Rename card", name);
          if (next && next !== name) await cardAction("card_rename", { name, newName: next }, "Card renamed");
        } else if (btn.dataset.tool === "delete") {
          const ok = await askConfirm(
            `Delete "${name}"?`,
            "The card leaves the list. Its last state stays in the backups.",
            "Delete",
            true,
          );
          if (!ok) return;
          await cardAction("card_delete", { name }, "Card deleted");
          if (cardSelection === name) cardSelection = null;
        }
      });
    });
  });
}

/* The automatic backups of a card (one before every launch that changed
   it), with a way back. */
async function showBackups(name) {
  let list;
  try {
    list = await call("card_backups", { name });
  } catch (e) {
    return;
  }
  const box = document.createElement("div");
  box.className = "backup-list";
  if (!list.length) {
    box.innerHTML = `<p class="muted">No backups yet. One is made before each launch when the card has changed.</p>`;
  }
  list.forEach((b) => {
    const row = document.createElement("div");
    row.className = "backup-row";
    row.innerHTML = `
      <div>
        <b>${escapeHtml(humanDate(b.taken))}</b>
        <small>${b.saves.length ? `${b.saves.length} ${b.saves.length === 1 ? "save" : "saves"} · ${human(b.data_bytes)}` : "empty card"}</small>
      </div>
      <button class="ghost small">Restore</button>`;
    row.querySelector("button").addEventListener("click", async () => {
      $("dialog")._close?.();
      await cardAction("card_restore", { name, file: b.file }, `"${name}" restored from ${humanDate(b.taken)}`);
    });
    box.append(row);
  });
  await openDialog({
    title: `Backups of "${name}"`,
    body: list.length ? "Restoring keeps the card's current state as a new backup." : "",
    ok: "",
    content: box,
  });
}

function selectedProfile() {
  return cardSelection;
}

async function cardAction(cmd, args = {}, note = "") {
  try {
    renderCards(await call(cmd, args));
    if (note) toast(note);
  } catch (e) {
    toast(String(e), true);
  }
}

async function setIso(path) {
  try {
    const next = await call("set_iso", { iso: path });
    render(next);
    toast("Disc image set");
  } catch (e) {
    /* toast already shown */
  }
}

let buildBusy = false;

/* What the machine needs before the engine can be built: shown in the
   setup card so a missing tool is known before a build fails on it. */
async function checkPreflight(force = false) {
  if (checkPreflight.done && !force) return;
  checkPreflight.done = true;
  const box = $("preflight");
  try {
    const p = await call("preflight");
    box.innerHTML = p.checks
      .map(
        (c) => `<li class="${c.ok ? "ok" : c.required ? "bad" : "warn"}">
          <span class="pf-dot"></span>
          <b>${escapeHtml(c.label)}</b>
          <small>${escapeHtml(c.ok || !c.hint ? c.detail : `${c.detail} - ${c.hint}`)}</small>
        </li>`,
      )
      .join("");
    box.hidden = false;
    $("install-engine").disabled = !p.ok;
    $("preflight-retry").hidden = p.ok;
  } catch (e) {
    box.hidden = true;
  }
}

/* Follow the running install/build. `update` marks an engine update started
   from Setup: its outcome is reported there and by toast. */
async function pollBuild({ update = false } = {}) {
  buildBusy = true;
  $("setup-log").hidden = false;
  $("build-progress").hidden = false;
  $("build-cancel").hidden = false;
  $("rig-update-btn").disabled = true;
  $("rig-build-cancel").hidden = !update;
  renderSession();
  const bar = $("build-progress");
  let lastLine = "";
  const finish = () => {
    clearInterval(tick);
    buildBusy = false;
    bar.hidden = true;
    bar.classList.remove("determinate");
    $("build-cancel").hidden = true;
    $("rig-build-cancel").hidden = true;
    $("rig-update-btn").disabled = false;
  };
  const tick = setInterval(async () => {
    try {
      const b = await call("build_status");
      $("setup-log").textContent = b.log || "starting…";
      $("setup-log").scrollTop = $("setup-log").scrollHeight;
      lastLine = (b.log || "").trim().split("\n").pop().trim() || lastLine;
      const p = b.progress;
      bar.classList.toggle("determinate", !!p?.total);
      bar.firstElementChild.style.width = p?.total ? `${Math.max(3, Math.round((p.done / p.total) * 100))}%` : "";
      const now = p?.total ? `${p.label} · ${p.done} of ${p.total}` : lastLine || "working…";
      $("build-step").textContent = now;
      $("build-step").hidden = false;
      if (update) {
        $("rig-update-note").textContent = now;
        $("rig-update-note").title = lastLine;
      }
      if (b.running) return;
      finish();
      $("build-step").hidden = true;
      await refreshState();
      if (b.cancelled) {
        toast("Build cancelled");
      } else if (update) {
        if (b.ok) toast("Engine updated");
        else toast(`Engine update failed: ${lastLine || "see install.log in the saves folder"}`, true);
      } else if (b.ok) toast("Engine ready");
      else toast(`The build stopped: ${lastLine || "see install.log in the saves folder"}`, true);
      if (state.binary.state === "ready") {
        await checkEngineUpdate();
        if (update && !b.ok && !b.cancelled) {
          $("rig-update-note").textContent = `update failed: ${lastLine}`;
          $("rig-update-note").title = lastLine;
        }
      }
    } catch (e) {
      /* a failed poll: the next one tries again */
    }
  }, 1500);
}

/* Ask the engine repository whether the checkout is behind and show it in
   Setup (and in the setup card). Returns the answer, or null on failure. */
async function checkEngineUpdate() {
  if (!state || state.binary.state !== "ready" || forcedSetup()) {
    $("rig-update").hidden = true;
    return null;
  }
  try {
    const u = await call("check_engine_update");
    const btn = $("update-engine");
    btn.hidden = !u.available;
    $("update-note").hidden = !u.available;
    if (u.available) {
      $("update-note").textContent = `Engine ${u.local} → ${u.remote}: ${u.detail}`;
    }
    // What an update brings, before it is started.
    const log = $("rig-changelog");
    log.hidden = !(u.available && u.commits?.length);
    const count = u.behind || u.commits?.length || 0;
    const pill = $("rig-update-pill");
    pill.hidden = !u.available;
    pill.textContent = `${count} ${count === 1 ? "update" : "updates"}`;
    if (!log.hidden) {
      // the three newest; the rest as a count
      const rest = count - Math.min(3, u.commits.length);
      log.innerHTML =
        u.commits
          .slice(0, 3)
          .map((c) => `<li>${escapeHtml(c)}</li>`)
          .join("") + (rest > 0 ? `<li class="muted">… ${rest} more</li>` : "");
    }
    const back = $("rig-rollback");
    back.hidden = !u.rollback;
    back.title = u.rollback_commit
      ? `Swap in the build from before the last update (${u.rollback_commit})`
      : "Swap in the build from before the last update";
    $("rig-update").hidden = !u.checkout;
    const note = u.local ? `${u.local} · ${u.detail}` : u.detail;
    $("rig-update-note").textContent = note;
    $("rig-update-note").title = u.available ? `${u.local} → ${u.remote}` : note;
    $("rig-update-btn").classList.toggle("due", u.available);
    return u;
  } catch (e) {
    return null;
  }
}

/* Setup button: check again, then pull and rebuild when the engine moved. */
async function updateEngineFromRig() {
  if (buildBusy) return;
  const btn = $("rig-update-btn");
  btn.disabled = true;
  $("rig-update-note").textContent = "checking…";
  const u = await checkEngineUpdate();
  btn.disabled = false;
  if (!u) return toast("Could not check for an engine update", true);
  if (!u.available) return toast(u.remote ? "Engine is up to date" : `Engine update: ${u.detail}`, !u.remote);
  try {
    await call("update_engine");
  } catch (e) {
    return; /* toast already shown */
  }
  toast(`Updating the engine (${u.detail}); the build takes a few minutes`);
  pollBuild({ update: true });
}

/* The engine log: the current session, or the one before (kept across a
   restart so a crash log survives the next launch). */
let logPrevious = false;
async function loadLog() {
  const text = await call("log_tail", { lines: 200, previous: logPrevious });
  const el = $("log");
  const atEnd = el.scrollTop + el.clientHeight >= el.scrollHeight - 8;
  el.textContent = text || (logPrevious ? "no previous session" : "no log yet");
  if (atEnd) el.scrollTop = el.scrollHeight;
}

/* Is there a newer launcher release? One quiet check per start. */
async function checkLauncherUpdate() {
  try {
    const u = await call("check_launcher_update");
    const el = $("launcher-update");
    el.hidden = !u.available;
    if (u.available) {
      el.textContent = `s2X3 ${u.latest} is available`;
      el.title = `You have ${u.current}. Click to open the download page.`;
      el.onclick = () => call("open_url", { url: u.url }).catch(() => {});
    }
  } catch (e) {
    /* offline: no note */
  }
}

function bind() {
  hints();
  refreshSaves();
  setTimeout(checkEngineUpdate, 800);
  setTimeout(checkLauncherUpdate, 2500);

  const search = "https://duckduckgo.com/?q=SSX+3+USA+PS2+iso";
  ["iso-search", "iso-search-2"].forEach((id) => {
    const el = $(id);
    if (!el) return;
    el.addEventListener("click", async (e) => {
      e.preventDefault();
      try {
        await call("open_url", { url: search });
      } catch (err) {
        toast(String(err), true);
      }
    });
  });

  const chooseIsoFlow = async () => {
    try {
      render(await call("choose_iso"));
      toast("Disc image set");
    } catch (e) {
      if (!String(e).includes("cancelled")) toast(String(e), true);
    }
  };
  $("browse-iso").addEventListener("click", chooseIsoFlow);
  $("rig-change-disc").addEventListener("click", chooseIsoFlow);
  $("rig-tricky-change").addEventListener("click", chooseTrickyIso);
  $("drop").addEventListener("click", (e) => {
    // the DuckDuckGo link and the browse button handle themselves
    if (e.target.closest("a") || e.target.closest("#browse-iso")) return;
    chooseIsoFlow();
  });

  $("install-engine").addEventListener("click", async () => {
    await call("bootstrap_engine");
    toast("Engine download started - the first build takes a while");
    pollBuild();
  });
  $("preflight-retry").addEventListener("click", () => checkPreflight(true));

  $("update-engine").addEventListener("click", async () => {
    await call("update_engine");
    toast("Engine update started");
    pollBuild({ update: true });
  });
  $("rig-update-btn").addEventListener("click", updateEngineFromRig);
  ["build-cancel", "rig-build-cancel"].forEach((id) =>
    $(id).addEventListener("click", () => call("job_cancel", { kind: "engine-build" }).catch(() => {})),
  );
  $("rig-rollback").addEventListener("click", async () => {
    const ok = await askConfirm(
      "Use the previous engine build?",
      "The build from before the last update is swapped in. Doing it again swaps back; the next update builds the current engine again.",
      "Swap",
    );
    if (!ok) return;
    try {
      const commit = await call("rollback_engine");
      toast(commit ? `Previous build active (${commit})` : "Previous build active");
      await checkEngineUpdate();
    } catch (e) {
      /* call() already showed the message */
    }
  });

  const drop = $("drop");
  const over = (on) => {
    drop.classList.toggle("over", on);
    document.querySelector(".tricky-drop")?.classList.toggle("over", on);
  };
  ["dragenter", "dragover"].forEach((name) =>
    document.addEventListener(name, (e) => {
      e.preventDefault();
      over(true);
    }),
  );
  ["dragleave", "drop"].forEach((name) =>
    document.addEventListener(name, () => over(false)),
  );
  document.addEventListener("drop", (e) => {
    e.preventDefault();
    const file = e.dataTransfer?.files?.[0];
    if (file) {
      const path = file.path || file.name;
      if (path) {
        if (dropIsTricky(e.clientX, e.clientY)) setTrickyIso(path);
        else setIso(path);
      }
    }
  });

  if (hasTauri) {
    const ev = window.__TAURI__.event;
    ev.listen("tauri://drag-enter", () => over(true));
    ev.listen("tauri://drag-leave", () => over(false));
    ev.listen("tauri://drag-drop", (e) => {
      over(false);
      const path = e.payload?.paths?.[0];
      const at = e.payload?.position;
      const dpr = window.devicePixelRatio || 1;
      if (path) {
        if (at && dropIsTricky(at.x / dpr, at.y / dpr)) setTrickyIso(path);
        else setIso(path);
      }
    });
  }

  $("card-new").addEventListener("click", async () => {
    const name = await askText("New save profile", "", "A blank memory card the game formats on first play.");
    if (name) await cardAction("card_new", { name }, `Profile created: ${name}`);
  });
  // save card menus: Export… (File / Copy hash) and Import… (File / Paste hash)
  const closeMenus = () =>
    document.querySelectorAll(".menu").forEach((m) => (m.hidden = true));
  const toggleMenu = (menu) => {
    const open = menu.hidden;
    closeMenus();
    menu.hidden = !open;
  };
  document.addEventListener("click", closeMenus);
  $("card-export").addEventListener("click", (e) => {
    e.stopPropagation();
    toggleMenu($("menu-export"));
  });
  $("card-import").addEventListener("click", (e) => {
    e.stopPropagation();
    toggleMenu($("menu-import"));
  });
  $("menu-export")
    .querySelectorAll("button")
    .forEach((b) =>
      b.addEventListener("click", async (e) => {
        e.stopPropagation();
        closeMenus();
        if (!selectedProfile()) return toast("Select a card first", true);
        if (b.dataset.act === "hash") {
          try {
            const payload = await call("card_hash_copy", { name: selectedProfile() });
            await navigator.clipboard.writeText(payload).catch(() => {});
            toast(`Hash payload copied (${human(payload.length)} chars) — paste it into Import on another device`);
          } catch (err) {
            toast(String(err), true);
          }
          return;
        }
        try {
          const share = await call("card_export", { name: selectedProfile() });
          await navigator.clipboard.writeText(share.hash).catch(() => {});
          toast(`Exported: ${share.file} · hash ${share.hash} (copied)`);
        } catch (err) {
          toast(String(err), true);
        }
      })
    );
  $("menu-import")
    .querySelectorAll("button")
    .forEach((b) =>
      b.addEventListener("click", async (e) => {
        e.stopPropagation();
        closeMenus();
        if (b.dataset.act === "paste") {
          const payload = await askText(
            "Import a save",
            "",
            "Paste the hash payload (n=…&h=…&d=…), a save link, or a .ps2.gz file path.",
          );
          if (!payload) return;
          try {
            renderCards(await call("card_import", { payload: payload.trim(), name: "" }));
            toast("Save imported — the new profile is in the list");
          } catch (err) {
            toast(String(err), true);
          }
          return;
        }
        try {
          renderCards(await call("card_import_file", { src: null, name: "" }));
          toast("Save imported — the new profile is in the list");
        } catch (err) {
          if (!String(err).includes("cancelled")) toast(String(err), true);
        }
      })
    );
  $("play").addEventListener("click", playButton);
  // Play's menu: the adapter's other ways to start one session.
  $("play-more").addEventListener("click", (e) => {
    e.stopPropagation();
    const menu = $("play-menu");
    const open = menu.hidden;
    closeMenus();
    if (!open) return;
    menu.innerHTML = state.variants
      .map((v) => `<button data-variant="${escapeAttr(v.id)}" title="${escapeAttr(v.help)}">${escapeHtml(v.label)}</button>`)
      .join("");
    menu.querySelectorAll("[data-variant]").forEach((b) =>
      b.addEventListener("click", () => play(b.dataset.variant)),
    );
    menu.hidden = false;
  });
  $("toast").addEventListener("click", () => $("toast").classList.remove("show"));

  // Path fields: a picker next to each, so nobody has to type a path.
  document.querySelectorAll("[data-pick]").forEach((b) =>
    b.addEventListener("click", async () => {
      const input = $(b.dataset.pick);
      try {
        input.value =
          b.dataset.pick === "path-iso"
            ? await call("pick_iso_path")
            : await call("pick_folder", { start: input.value.trim() || null });
      } catch (e) {
        /* cancelled */
      }
    }),
  );
  $("open-saves").addEventListener("click", () => call("open_saves_folder").catch(() => {}));

  $("save-paths").addEventListener("click", async () => {
    const next = await call("set_paths", {
      engineRoot: $("path-engine").value.trim(),
      iso: $("path-iso").value.trim(),
      saves: $("path-saves").value.trim(),
    });
    render(next);
    toast("Paths saved");
  });

  $("refresh-log").addEventListener("click", loadLog);
  $("logbox").addEventListener("toggle", () => $("logbox").open && loadLog());
  $("log-previous").addEventListener("click", () => {
    logPrevious = !logPrevious;
    $("log-previous").textContent = logPrevious ? "Current session" : "Previous session";
    loadLog();
  });
  $("copy-diagnostics").addEventListener("click", copyDiagnostics);
  // While the game runs and the log is open, it follows the engine.
  setInterval(() => {
    if ($("logbox").open && state?.game?.running && !logPrevious && !document.hidden) loadLog();
  }, 2000);

  $("build-engine").addEventListener("click", async () => {
    await call("install");
    toast("Build started; this can take a while");
    pollBuild();
  });

  document.addEventListener("keydown", (e) => {
    if (e.ctrlKey && e.shiftKey && (e.key === "D" || e.key === "d")) {
      const on = localStorage.getItem("setupPreview") === "1";
      localStorage.setItem("setupPreview", on ? "0" : "1");
      call("state").then((next) => render(next, true));
      return;
    }
    // Ctrl+1…5: the main tabs
    if (e.ctrlKey && !e.shiftKey && !e.altKey && /^[1-5]$/.test(e.key) && !dialogOpen()) {
      e.preventDefault();
      selectMain(MAIN_TABS[Number(e.key) - 1]);
      return;
    }
    // Enter starts the game from anywhere that has no use for the key.
    const tag = document.activeElement?.tagName;
    if (e.key === "Enter" && !e.repeat && !dialogOpen() && !["INPUT", "TEXTAREA", "SELECT", "BUTTON", "SUMMARY", "A"].includes(tag)) {
      if (!$("play").disabled && !state?.game?.running) play();
    }
  });

  bindShell();
  bindGamepad();
}

/* One main tab along (LB/RB, Ctrl+1…5 picks one directly). */
function stepMain(by) {
  const i = MAIN_TABS.indexOf(activeMain);
  selectMain(MAIN_TABS[(i + by + MAIN_TABS.length) % MAIN_TABS.length]);
  document.querySelector(`.main-tab[data-main="${activeMain}"]`)?.focus();
}

/* LT/RT: the Settings sections, or the board's Top and Base. */
function stepSection(by) {
  if (activeMain === "settings" && shellReady()) {
    const tabs = visibleSubTabs(uiMode());
    const i = Math.max(0, tabs.indexOf(activeTab));
    selectTab(tabs[(i + by + tabs.length) % tabs.length]);
    document.querySelector(".tab.active")?.focus();
  } else if (activeMain === "boards") {
    document.querySelector(`.bd-editor [data-face="${by < 0 ? "top" : "base"}"]`)?.click();
  }
}

/* Y: the focused setting's explanation (again: closes it). */
function toggleFocusedInfo() {
  if (closePopover()) return;
  const btn = document.activeElement?.closest?.(".field")?.querySelector(".info-btn");
  if (btn) openPopoverFor(btn, false);
}

/* The pad drives the launcher like the footer says: d-pad or left stick
   moves the focus, A presses, B goes back, LB/RB change the main tab, LT/RT
   the section, Y explains the focused setting. Only while
   the launcher is the window in front and no game is running: the pad
   belongs to the game then. */
function bindGamepad() {
  const prev = {};
  let stickAt = 0;
  const focusables = () =>
    [...document.querySelectorAll(
      dialogOpen()
        ? "#dialog button, #dialog input"
        : "main button, main select, main input, main summary, main textarea, footer button, .menu:not([hidden]) button",
    )].filter((el) => !el.disabled && el.offsetParent !== null);
  const centre = (el) => {
    const r = el.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  };
  // The nearest control in the pressed direction, measured from the
  // focused one: straight ahead counts more than off to the side.
  const move = (dx, dy) => {
    const all = focusables();
    const cur = all.includes(document.activeElement) ? document.activeElement : null;
    if (!cur) return (all.find((el) => el.id === "play" && !el.disabled) ?? all[0])?.focus();
    const from = centre(cur);
    let best = null;
    let bestScore = Infinity;
    for (const el of all) {
      if (el === cur) continue;
      const to = centre(el);
      const ahead = (to.x - from.x) * dx + (to.y - from.y) * dy;
      if (ahead <= 4) continue;
      const aside = Math.abs((to.x - from.x) * dy) + Math.abs((to.y - from.y) * dx);
      const score = ahead + aside * 2.5;
      if (score < bestScore) {
        bestScore = score;
        best = el;
      }
    }
    if (best) {
      best.focus();
      best.scrollIntoView({ block: "nearest" });
    }
  };
  const actions = {
    0: () => {
      // A
      const el = document.activeElement;
      if (el && el !== document.body && focusables().includes(el)) {
        if (el.tagName === "SELECT") {
          el.selectedIndex = (el.selectedIndex + 1) % el.options.length;
          el.dispatchEvent(new Event("change", { bubbles: true }));
        } else if (el.tagName === "SUMMARY") el.parentElement.open = !el.parentElement.open;
        else el.click();
      } else if (!$("play").disabled) play();
    },
    1: () => {
      // B
      if (closePopover()) return;
      if (dialogOpen()) $("dialog")._close?.();
      else if (document.querySelector(".menu:not([hidden])"))
        document.querySelectorAll(".menu").forEach((m) => (m.hidden = true));
      else document.activeElement?.blur?.();
    },
    3: () => !dialogOpen() && toggleFocusedInfo(),
    4: () => !dialogOpen() && stepMain(-1),
    5: () => !dialogOpen() && stepMain(1),
    6: () => !dialogOpen() && stepSection(-1),
    7: () => !dialogOpen() && stepSection(1),
    12: () => move(0, -1),
    13: () => move(0, 1),
    14: () => move(-1, 0),
    15: () => move(1, 0),
  };
  const poll = () => {
    // Not in front, or the game is up: the pad is not ours. Remember the
    // buttons as held so a press made in the game does not fire here later.
    const ours = document.hasFocus() && !document.hidden && !state?.game?.running;
    const gp = [...(navigator.getGamepads?.() ?? [])].find(Boolean);
    if (gp) {
      for (const [index, run] of Object.entries(actions)) {
        const down = !!gp.buttons[index]?.pressed;
        if (ours && down && !prev[index]) run();
        prev[index] = down;
      }
      const [x, y] = [gp.axes[0] ?? 0, gp.axes[1] ?? 0];
      const pushed = Math.abs(x) > 0.6 || Math.abs(y) > 0.6;
      if (ours && pushed && performance.now() - stickAt > 220) {
        stickAt = performance.now();
        if (Math.abs(x) > Math.abs(y)) move(Math.sign(x), 0);
        else move(0, Math.sign(y));
      }
    }
    // rAF stops in a hidden window by itself; unfocused it idles at 4 Hz.
    if (document.hasFocus()) requestAnimationFrame(poll);
    else setTimeout(poll, 250);
  };
  requestAnimationFrame(poll);
}

bind();
history.scrollRestoration = "manual";
document.querySelector("main").scrollTop = 0;
refreshState();
function active() {
  return !document.hidden && document.hasFocus();
}

// A safety net only: everything the launcher does itself refreshes at once,
// and coming back to the window does too (the engine's own F10 menu writes
// the settings file while the game runs).
setInterval(() => {
  if (active()) refreshIfIdle();
}, 15000);

document.addEventListener("visibilitychange", () => {
  updateIdle();
  if (active()) refreshIfIdle();
});
window.addEventListener("focus", () => {
  updateIdle();
  refreshIfIdle();
});
window.addEventListener("blur", updateIdle);

if (hasTauri && window.__TAURI__.event) {
  window.__TAURI__.event.listen("textures-extract", (e) => texJobEvent("read", e.payload));
  window.__TAURI__.event.listen("textures-upscale", (e) => texJobEvent("upscale", e.payload));
  window.__TAURI__.event.listen("game-exit", (e) => gameExited(e.payload));
}

// Close the Add-pack menu when clicking anywhere else.
document.addEventListener("click", (e) => {
  document.querySelectorAll(".tex-add .menu").forEach((m) => {
    if (!m.hidden && !m.parentElement.contains(e.target)) m.hidden = true;
  });
});
