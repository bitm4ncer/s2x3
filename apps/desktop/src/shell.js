/* The launcher's shell: the five main tabs (Setup, Settings, Tricky, Saves,
   Boards), the Minimal/Advanced switch and the status in the header.
   Uses main.js's globals at call time: $, call, state, render, toast,
   forcedSetup, flushSave, escapeHtml. */

// ?main=<id> opens a main tab directly (browser previews against the mock)
let activeMain = new URLSearchParams(location.search).get("main") || null;
// The Saves pill in the dock: filled by renderCards.
let dockCard = { name: "", records: 0 };
const mainScroll = {};

/* Engine and disc are both there (the forced setup preview pretends not). */
function shellReady() {
  return !!state && !forcedSetup() && state.binary.state === "ready" && state.disc.state === "ready";
}

function uiMode() {
  return state?.ui_mode === "advanced" ? "advanced" : "minimal";
}

async function setUiMode(mode) {
  if (mode === uiMode()) return;
  flushPendingSave();
  try {
    const next = await call("set_ui_mode", { mode });
    document.body.dataset.mode = mode;
    render(next, true);
  } catch (e) {
    // call() has shown the error
  }
}

function selectMain(id) {
  if (!MAIN_TABS.includes(id)) return;
  const main = document.querySelector("main");
  if (activeMain) mainScroll[activeMain] = main.scrollTop;
  if (id === activeMain) return;
  flushPendingSave();
  if (activeMain === "boards") flushSave();
  if (id === "saves") refreshSaves();
  activeMain = id;
  localStorage.setItem("mainTab", id);
  render(state, true);
  main.scrollTo({ top: mainScroll[id] || 0, behavior: "instant" });
}

/* Header status, main tabs, views, the setup notice and the dock pill. */
function renderShell(s) {
  if (!activeMain) activeMain = startTab(forcedSetup() ? {} : s, localStorage.getItem("mainTab"));
  document.body.dataset.mode = uiMode();
  const ready = shellReady();
  const engineReady = !forcedSetup() && s.binary.state === "ready";
  const discReady = !forcedSetup() && s.disc.state === "ready";
  const stat = (id, ok, text) => {
    const el = $(id);
    el.classList.toggle("ok", ok);
    el.classList.toggle("bad", !ok);
    el.querySelector(".v").textContent = text;
  };
  stat("chip-engine", engineReady, engineReady ? "Engine ready" : "Engine missing");
  stat("chip-disc", discReady, discReady ? "Disc ok" : "Disc missing");

  document.querySelectorAll(".main-tab").forEach((b) => {
    const on = b.dataset.main === activeMain;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on ? "true" : "false");
  });
  document.querySelectorAll(".mode-switch button").forEach((b) => {
    b.classList.toggle("on", b.dataset.mode === uiMode());
    b.setAttribute("aria-pressed", b.dataset.mode === uiMode() ? "true" : "false");
  });
  document.querySelectorAll("main > .view").forEach((v) => {
    v.hidden = v.dataset.view !== activeMain;
    const notice = v.querySelector(":scope > .needs-setup");
    if (!notice) return;
    notice.hidden = ready;
    v.querySelectorAll(":scope > :not(.needs-setup)").forEach((el) => el.classList.toggle("setup-hidden", !ready));
  });
  renderDockCard();
}

function renderDockCard() {
  const pill = $("dock-card");
  if (!pill) return;
  pill.hidden = !dockCard.name;
  pill.querySelector(".v").textContent = dockCard.records
    ? `${dockCard.name} · ${dockCard.records} ${dockCard.records === 1 ? "record" : "records"}`
    : dockCard.name;
}

function bindShell() {
  document.querySelectorAll(".main-tab").forEach((b) => b.addEventListener("click", () => selectMain(b.dataset.main)));
  document.querySelectorAll(".mode-switch button").forEach((b) => b.addEventListener("click", () => setUiMode(b.dataset.mode)));
  document.querySelectorAll("[data-goto]").forEach((b) => b.addEventListener("click", () => selectMain(b.dataset.goto)));
  $("dock-card").addEventListener("click", () => selectMain("saves"));
}
