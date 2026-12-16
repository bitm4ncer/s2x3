//! The PlayStation 2 / Rust engine (`ssx3-decomp`).
//!
//! It is a normal desktop program: settings live in
//! `saves/ssx3-settings.cfg`, the disc image is passed as `SSX3_ISO`, the
//! memory card as `SSX3_MEMCARD`. The launcher writes those and starts the
//! binary; nothing is linked.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use anyhow::{Context, Result};
use s2x3_core::{
    human_size, Capabilities, Detection, EngineAdapter, FieldKind, LaunchConfig, Preset, SavesInfo,
    SettingsField, Status,
};

/// A PS2 memory card image is exactly 8 MiB of card data plus its header.
const CARD_BYTES: u64 = 8_650_752;

pub const ID: &str = "ps2-rust";

// Mirrors the engine's own settings table (`ssx3-engine/src/settings_menu.rs`
// and `docs/options.md`): same keys, same values, `""` = unset = the engine's
// default. A value the engine does not know is silently the default there,
// so this table must follow the engine when a setting changes.
static SCHEMA: &[SettingsField] = &[
    SettingsField {
        key: "SSX3_TICK_HZ",
        label: "Game rate",
        help: "Game updates per second; 60 is the original, higher is smoother but experimental.",
        kind: FieldKind::Choice(&["", "120", "144", "240"]),
        default: "",
        group: "display",
        choice_labels: &["60 Hz", "120 Hz (exp.)", "144 Hz (exp.)", "240 Hz (exp.)"],
        section: "",
        requires: "",
        experimental: false,
        basic: true,
    },
    SettingsField {
        key: "SSX3_MENU_ASPECT",
        label: "Menu aspect",
        help: "How menus use a wide window; Dynamic also fills the pause screens.",
        kind: FieldKind::Choice(&["", "4:3", "dynamic"]),
        default: "",
        group: "display",
        choice_labels: &["Fill (16:9)", "Stock (4:3)", "Dynamic"],
        section: "",
        requires: "",
        experimental: false,
        basic: true,
    },
    SettingsField {
        key: "SSX3_HUD_EDGE",
        label: "Race HUD",
        help: "Where the race HUD sits: window edges, a centred 16:9 area, or 4:3.",
        kind: FieldKind::Choice(&["", "16:9", "0"]),
        default: "",
        group: "display",
        choice_labels: &["Fill", "16:9", "Stock (4:3)"],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_FULLSCREEN",
        label: "Fullscreen",
        help: "Start borderless fullscreen; F11 toggles while playing.",
        kind: FieldKind::Bool,
        default: "0",
        group: "display",
        choice_labels: &[],
        section: "",
        requires: "",
        experimental: false,
        basic: true,
    },
    SettingsField {
        key: "SSX3_SKIP_MOVIES",
        label: "Skip intro movies",
        help: "Skip the EA, THX and intro movies at start.",
        kind: FieldKind::Bool,
        default: "0",
        group: "display",
        choice_labels: &[],
        section: "",
        requires: "",
        experimental: false,
        basic: true,
    },
    SettingsField {
        key: "SSX3_REAL_CLOCK",
        label: "Use the host clock",
        help: "Use the real time of day and save dates instead of a fixed clock.",
        kind: FieldKind::Bool,
        default: "0",
        group: "display",
        choice_labels: &[],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_RENDER_SCALE",
        label: "Internal resolution",
        help: "Renders at N times the game's resolution, independent of the window.",
        kind: FieldKind::Integer { min: 1, max: 8 },
        default: "1",
        group: "graphics",
        choice_labels: &[],
        section: "picture",
        requires: "",
        experimental: false,
        basic: true,
    },
    SettingsField {
        key: "SSX3_RENDER_SIZE",
        label: "Render size",
        help: "A fixed output size such as 2560x1080; empty follows the window.",
        kind: FieldKind::Size,
        default: "",
        group: "graphics",
        choice_labels: &[],
        section: "picture",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_RESOLUTION",
        label: "Render resolution",
        help: "Renders at a fraction of the window and scales up; lower is faster.",
        kind: FieldKind::Choice(&["", "75", "50"]),
        default: "",
        group: "graphics",
        choice_labels: &["100%", "75%", "50%"],
        section: "picture",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_FOV",
        label: "Field of view",
        help: "Relative to the original view; 1.2 is 20% wider, empty is original.",
        kind: FieldKind::Decimal { min: 0.5, max: 2.0 },
        default: "",
        group: "graphics",
        choice_labels: &[],
        section: "picture",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_ANISO",
        label: "Anisotropic filtering",
        help: "Keeps textures sharp when seen at a shallow angle.",
        kind: FieldKind::Choice(&["1", "2", "4", "8", ""]),
        default: "",
        group: "graphics",
        choice_labels: &["Off", "2x", "4x", "8x", "16x"],
        section: "picture",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_LOD_BIAS",
        label: "Texture sharpness",
        help: "How sharp distant textures look, from soft to sharper.",
        kind: FieldKind::Choice(&["0.5", "", "-0.5", "-1"]),
        default: "",
        group: "graphics",
        choice_labels: &["Soft", "Standard", "Sharp", "Sharper"],
        section: "picture",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_AA",
        label: "Anti-aliasing",
        help: "Smooths jagged edges; off is the original look.",
        kind: FieldKind::Choice(&["", "fxaa"]),
        default: "",
        group: "graphics",
        choice_labels: &["Off", "FXAA"],
        section: "picture",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_AO",
        label: "Ambient occlusion",
        help: "Soft contact shadows; off is the original look.",
        kind: FieldKind::Choice(&["", "fast", "1"]),
        default: "",
        group: "graphics",
        choice_labels: &["Off", "Fast", "Full"],
        section: "light",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_BLOOM",
        label: "Bloom",
        help: "The game's own glow, a modern one, or none.",
        kind: FieldKind::Choice(&["", "modern", "off"]),
        default: "",
        group: "graphics",
        choice_labels: &["Original", "Modern", "Off"],
        section: "light",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_SNOW",
        label: "Snow sparkle",
        help: "The glitter on the snow.",
        kind: FieldKind::Bool,
        default: "0",
        group: "graphics",
        choice_labels: &[],
        section: "effects",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_STICK_TRICKS",
        label: "Trick spin controls",
        help: "Spin tricks on a stick as well as on the cross pad.",
        kind: FieldKind::Choice(&["", "left", "right"]),
        default: "",
        group: "controls",
        choice_labels: &["Cross Pad (default)", "Left Stick", "Right Stick"],
        section: "",
        requires: "",
        experimental: false,
        basic: true,
    },
    SettingsField {
        key: "SSX3_PAD2",
        label: "Second controller",
        help: "Use a second controller for Multi Play.",
        kind: FieldKind::Bool,
        default: "0",
        group: "controls",
        choice_labels: &[],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_CATCHUP",
        label: "Keep speed when slow",
        help: "After a slow frame the game catches up instead of slowing down.",
        kind: FieldKind::Choice(&["", "0"]),
        default: "",
        group: "advanced",
        choice_labels: &["On", "Off"],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_FAST_MATH",
        label: "Fast math",
        help: "Cheaper floating point in the game code; slightly faster.",
        kind: FieldKind::Bool,
        default: "0",
        group: "advanced",
        choice_labels: &[],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_RENDER",
        label: "Renderer",
        help: "The native renderer or the emulated PS2 graphics chip.",
        kind: FieldKind::Choice(&["", "emu"]),
        default: "",
        group: "advanced",
        choice_labels: &["Native (wgpu)", "Emulated GS"],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_SND",
        label: "Sound",
        help: "The native sound mixer or the emulated sound chip.",
        kind: FieldKind::Choice(&["", "iop"]),
        default: "",
        group: "advanced",
        choice_labels: &["Native mixer", "Emulated IOP"],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_IOP_SIO2",
        label: "Pads and memory card",
        help: "Native pads and memory card, or the emulated modules.",
        kind: FieldKind::Choice(&["", "1"]),
        default: "",
        group: "advanced",
        choice_labels: &["Native", "Emulated IOP"],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
    SettingsField {
        key: "SSX3_NATIVE_FILES",
        label: "Game files",
        help: "Read the disc directly or through the emulated drive.",
        kind: FieldKind::Choice(&["", "0"]),
        default: "",
        group: "advanced",
        choice_labels: &["Native", "Emulated CD"],
        section: "",
        requires: "",
        experimental: false,
        basic: false,
    },
];

/// Settings the launcher no longer offers and takes out of the settings file,
/// so a value set earlier does not stay on unseen: the engine's real-time
/// lighting (experimental, it made the courses look worse rather than
/// better). The engine keeps it in its own F10 overlay.
const RETIRED_KEYS: &[&str] = &[
    "SSX3_SHADOWS",
    "SSX3_SHADOW_STRENGTH",
    "SSX3_SHADOW_SOFT",
    "SSX3_TERRAIN_FLAT",
];

/// The settings file after `values`: keys the launcher does not know stay
/// (the engine's own file can hold more than this schema), an empty value
/// removes its key, and the [`RETIRED_KEYS`] go.
fn merge_settings(old: &str, values: &BTreeMap<String, String>) -> String {
    let mut all: BTreeMap<String, String> = BTreeMap::new();
    for line in old.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            all.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    for (k, v) in values {
        if v.is_empty() {
            all.remove(k);
        } else {
            all.insert(k.clone(), v.clone());
        }
    }
    for k in RETIRED_KEYS {
        all.remove(*k);
    }
    let mut text =
        String::from("# Written by S2X3. Lines are KEY=VALUE; environment variables win.\n");
    for (k, v) in &all {
        text.push_str(&format!("{k}={v}\n"));
    }
    text
}

static PRESETS: &[Preset] = &[
    Preset {
        id: "original",
        label: "Original",
        help: "The game as it was: 60 Hz, native resolution, no modern effects.",
        values: &[
            ("SSX3_TICK_HZ", ""),
            ("SSX3_RENDER_SCALE", "1"),
            ("SSX3_RESOLUTION", ""),
            ("SSX3_ANISO", ""),
            ("SSX3_LOD_BIAS", ""),
            ("SSX3_AA", ""),
            ("SSX3_AO", ""),
            ("SSX3_BLOOM", ""),
            ("SSX3_SNOW", "0"),
        ],
    },
    Preset {
        id: "enhanced",
        label: "Enhanced",
        help: "Sharper and smoother on a current GPU: 2x resolution, FXAA, ambient occlusion, snow sparkle.",
        values: &[
            ("SSX3_RENDER_SCALE", "2"),
            ("SSX3_RESOLUTION", ""),
            ("SSX3_ANISO", ""),
            ("SSX3_AA", "fxaa"),
            ("SSX3_AO", "fast"),
            ("SSX3_BLOOM", ""),
            ("SSX3_SNOW", "1"),
        ],
    },
    Preset {
        id: "performance",
        label: "Performance",
        help: "For weak GPUs: 75% render resolution, no extra effects.",
        values: &[
            ("SSX3_RENDER_SCALE", "1"),
            ("SSX3_RESOLUTION", "75"),
            ("SSX3_ANISO", "4"),
            ("SSX3_AA", ""),
            ("SSX3_AO", ""),
            ("SSX3_SNOW", "0"),
        ],
    },
];

static VARIANTS: &[Preset] = &[
    Preset {
        id: "windowed",
        label: "Play windowed",
        help: "This session in a window, whatever the fullscreen setting says.",
        values: &[("SSX3_FULLSCREEN", "0")],
    },
    Preset {
        id: "fullscreen",
        label: "Play fullscreen",
        help: "This session borderless fullscreen.",
        values: &[("SSX3_FULLSCREEN", "1")],
    },
    Preset {
        id: "safe",
        label: "Safe mode",
        help: "Emulated renderer and sound, no modern effects: for when the native ones misbehave.",
        values: &[
            ("SSX3_RENDER", "emu"),
            ("SSX3_SND", "iop"),
            ("SSX3_FAST_MATH", "0"),
        ],
    },
];

fn known(key: &str) -> bool {
    SCHEMA.iter().any(|f| f.key == key)
}

pub struct Ps2Rust {
    config: s2x3_core::Config,
}

/// The engine's id of the SSX Tricky music plugin.
pub const MUSIC_PLUGIN: &str = "tricky-music";

/// The engine's id of the SSX Tricky courses plugin.
pub const COURSES_PLUGIN: &str = "tricky";

/// The engine plugin with SSX Tricky's boost bar.
pub const HUD_PLUGIN: &str = "tricky-hud";

/// The engine plugin that keeps best times and high scores of plugin
/// courses beside the memory card.
pub const RECORDS_PLUGIN: &str = "tricky-records";

/// The engine plugin with fresher menu colours.
pub const MENU_PLUGIN: &str = "fresh-menu";

/// The engine plugin that puts the board editor's boards into the game.
pub const BOARDS_PLUGIN: &str = "custom-boards";

/// The engine's per-user cache folder (`%LOCALAPPDATA%\SSX3` and friends),
/// where plugins keep what their importers make.
pub fn engine_cache_root() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("SSX3"));
    #[cfg(target_os = "macos")]
    return std::env::var_os("HOME").map(|d| PathBuf::from(d).join("Library/Caches/SSX3"));
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    return std::env::var_os("XDG_CACHE_HOME")
        .map(|d| PathBuf::from(d).join("ssx3"))
        .or_else(|| std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".cache/ssx3")));
}

/// Where the menu plugin's importer writes its layout files, one folder
/// per choice of colour parts.
pub fn menu_variants_dir() -> Option<PathBuf> {
    engine_cache_root().map(|c| c.join("plugins").join(MENU_PLUGIN).join("variants"))
}

/// Where the engine looks for one of the Tricky plugins.
pub fn tricky_plugin_dir(engine_root: &Path, id: &str) -> PathBuf {
    engine_root.join("plugins").join(id)
}

/// Which of the optional Tricky plugins are in the engine's plugin folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrickyPlugins {
    pub music: bool,
    pub hud: bool,
    pub records: bool,
    pub menu: bool,
    pub boards: bool,
}

/// What a launch tells the engine about plugins.
///
/// The Tricky disc is wherever the player keeps it; the engine looks for
/// plugin discs there. Courses off turns every plugin off, except the ones
/// that are wanted on SSX 3's own events: Tricky's music everywhere and
/// Tricky's HUD. Courses on loads every plugin and tells music that is
/// switched off to stay out. The HUD plugin is left out by name when it is
/// there and switched off (or none of its parts is chosen); switched on it
/// is told which parts to take (`SSX3_TRICKY_HUD_PARTS`). The records plugin
/// is wanted whenever it is there: it keeps the game's own events as well
/// as the plugin courses'. The menu plugin is wanted on its own as well; it is
/// left out by name when it is there and switched off. Its layout files are
/// in `menu_variants`, one folder per choice of colour parts: the chosen
/// one is served before the disc's files. The boards plugin is wanted when
/// it is there and switched on, and left out by name otherwise.
pub fn plugin_env(
    tricky: &s2x3_core::TrickySettings,
    installed: TrickyPlugins,
    menu_variants: Option<&Path>,
) -> Vec<(&'static str, String)> {
    let menu = installed.menu && tricky.menu.any();
    let music_on = tricky.music_on && installed.music;
    let music = tricky.music.plugin_value().filter(|_| music_on);
    let hud_parts = tricky
        .hud_parts
        .letters()
        .filter(|_| tricky.hud && installed.hud);
    let hud = hud_parts.is_some();
    let mut env = Vec::new();
    let records = installed.records;
    let boards = installed.boards && tricky.boards;
    if !tricky.enabled && music.is_none() && !hud && !menu && !records && !boards {
        env.push(("SSX3_PLUGINS", "0".to_string()));
        return env;
    }
    if let Some(dir) = tricky.iso.parent() {
        if !dir.as_os_str().is_empty() {
            env.push(("SSX3_DISC_DIR", dir.display().to_string()));
        }
    }
    if !tricky.enabled
        || (installed.hud && !hud)
        || (installed.menu && !menu)
        || (installed.boards && !boards)
    {
        let mut only = Vec::new();
        if tricky.enabled {
            only.push(COURSES_PLUGIN);
        }
        if music.is_some() || (tricky.enabled && music_on) {
            only.push(MUSIC_PLUGIN);
        }
        if hud {
            only.push(HUD_PLUGIN);
        }
        if records {
            only.push(RECORDS_PLUGIN);
        }
        if menu {
            only.push(MENU_PLUGIN);
        }
        if boards {
            only.push(BOARDS_PLUGIN);
        }
        env.push(("SSX3_PLUGINS", only.join(",")));
    }
    if menu {
        // The rows of the in-game menus keep the game's colours (black,
        // the selected one white): the plugin's orange selection did not
        // reach every list. Its text part is the white text alone.
        env.push(("SSX3_FRESH_MENU_ROWS", "0".to_string()));
        if let (Some(dir), Some(variant)) = (menu_variants, tricky.menu.variant()) {
            env.push((
                "SSX3_DATA_OVERLAY_DIR",
                dir.join(variant).display().to_string(),
            ));
        }
    }
    if let Some(parts) = hud_parts {
        env.push(("SSX3_TRICKY_HUD_PARTS", parts));
    }
    if let Some(mode) = music {
        env.push(("SSX3_TRICKY_MUSIC", mode.to_string()));
    }
    if installed.music && !music_on {
        env.push(("SSX3_TRICKY_MUSIC", "off".to_string()));
    }
    env
}

impl Ps2Rust {
    pub fn new(config: s2x3_core::Config) -> Self {
        Self { config }
    }

    pub fn binary(&self) -> PathBuf {
        s2x3_core::textures::engine_binary(&self.config)
    }

    /// The binary a launch uses: the plugin front end when a plugin is
    /// wanted (the records plugin always is) and its build exists, else the
    /// stock engine.
    pub fn launch_binary(&self) -> PathBuf {
        if self.config.tricky.enabled
            || self.music_everywhere()
            || self.hud_wanted()
            || self.menu_wanted()
            || self.tricky_plugins().records
            || (self.config.tricky.boards && self.tricky_plugins().boards)
        {
            let exe = format!("ssx3-custom{}", std::env::consts::EXE_SUFFIX);
            let custom = self.config.engine.root.join("target/game").join(&exe);
            if custom.exists() {
                return custom;
            }
        }
        self.binary()
    }

    /// Which optional Tricky plugins are in the engine's plugin folder.
    pub fn tricky_plugins(&self) -> TrickyPlugins {
        let has = |id| {
            tricky_plugin_dir(&self.config.engine.root, id)
                .join("plugin.toml")
                .is_file()
        };
        TrickyPlugins {
            music: has(MUSIC_PLUGIN),
            hud: has(HUD_PLUGIN),
            records: has(RECORDS_PLUGIN),
            menu: has(MENU_PLUGIN),
            boards: has(BOARDS_PLUGIN),
        }
    }

    /// The fresher menu colours are chosen and the plugin is there.
    fn menu_wanted(&self) -> bool {
        self.config.tricky.menu.any() && self.tricky_plugins().menu
    }

    /// Tricky's HUD is chosen and the plugin is there.
    fn hud_wanted(&self) -> bool {
        self.config.tricky.hud
            && self.config.tricky.hud_parts.letters().is_some()
            && self.tricky_plugins().hud
    }

    /// Tricky's songs are wanted on every event and the plugin is there.
    fn music_everywhere(&self) -> bool {
        self.config.tricky.music_on
            && self.config.tricky.music.plugin_value().is_some()
            && self.tricky_plugins().music
    }

    /// `plugins/<id>/plugin.toml` under the engine checkout.
    pub fn plugins_installed(&self) -> bool {
        let dir = self.config.engine.root.join("plugins");
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        entries
            .flatten()
            .any(|e| e.path().join("plugin.toml").is_file())
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config.paths.saves.join("ssx3-settings.cfg")
    }

    pub fn memcard_path(&self) -> PathBuf {
        self.config.paths.active_memcard()
    }
}

/// Shell script (PowerShell on Windows, bash elsewhere) that prepares and
/// builds the engine in its checkout. Engines before upstream PR #150 ship
/// `tools/setup.py`; newer ones use the `cargo setup` alias instead.
#[cfg(target_os = "windows")]
pub const SETUP_AND_BUILD: &str = "if (Test-Path 'tools/setup.py') { python tools/setup.py } else { cargo setup }\nif ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }\ncargo build --profile game -p ssx3";
#[cfg(not(target_os = "windows"))]
pub const SETUP_AND_BUILD: &str = "if [ -f tools/setup.py ]; then python3 tools/setup.py; else cargo setup; fi && cargo build --profile game -p ssx3";

impl EngineAdapter for Ps2Rust {
    fn id(&self) -> &'static str {
        ID
    }

    fn name(&self) -> &'static str {
        "SSX 3 (PlayStation 2, Rust port)"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            platforms: vec!["linux".into(), "windows".into(), "macos".into()],
            needs_disc: true,
            plugins: self.plugins_installed(),
            netplay: false,
            splitscreen: false,
            max_tick_hz: 240,
            notes: vec![
                "PS2 USA disc (SLUS_207.72)".into(),
                "Plugins can add courses from Tricky and On Tour".into(),
            ],
        }
    }

    fn detect(&self) -> Detection {
        let mut notes = Vec::new();

        let binary = self.binary();
        let engine = if binary.exists() {
            Status::Ready(format!("{}", binary.display()))
        } else {
            Status::Missing(format!(
                "{} (build it with `cargo build --profile game -p ssx3`)",
                binary.display()
            ))
        };

        let iso = &self.config.paths.iso;
        let disc = match std::fs::metadata(iso) {
            Ok(m) if m.len() > 1_000_000_000 => {
                let serial = iso_serial_cached(iso).unwrap_or_else(|| "unknown serial".into());
                Status::Ready(format!("{serial}, {}", human_size(m.len())))
            }
            Ok(m) => Status::Missing(format!(
                "{} is only {} - not a disc image",
                iso.display(),
                human_size(m.len())
            )),
            Err(_) => Status::Missing(format!("{} not found", iso.display())),
        };
        if let Ok(m) = std::fs::metadata(iso) {
            if m.len() < 4_500_000_000 {
                notes.push("Looks like a PS2 single-layer disc (good).".into());
            }
        }
        notes.push(format!("Settings: {}", self.settings_path().display()));
        notes.push(format!("Memory card: {}", self.memcard_path().display()));

        Detection {
            engine,
            disc,
            notes,
        }
    }

    fn settings_schema(&self) -> &'static [SettingsField] {
        SCHEMA
    }

    fn presets(&self) -> &'static [Preset] {
        PRESETS
    }

    fn launch_variants(&self) -> &'static [Preset] {
        VARIANTS
    }

    fn read_settings(&self) -> Result<BTreeMap<String, String>> {
        let mut out = BTreeMap::new();
        let path = self.settings_path();
        if !path.exists() {
            return Ok(out);
        }
        let text =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                if known(k) {
                    out.insert(k.to_string(), v.trim().to_string());
                }
            }
        }
        Ok(out)
    }

    fn write_settings(&self, values: &BTreeMap<String, String>) -> Result<()> {
        let path = self.settings_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        std::fs::write(&path, merge_settings(&old, values))
            .with_context(|| format!("write {}", path.display()))
    }

    fn saves_info(&self) -> Result<SavesInfo> {
        let path = self.memcard_path();
        let meta = std::fs::metadata(&path).ok();
        Ok(SavesInfo {
            path,
            exists: meta.is_some(),
            size: meta.map(|m| m.len()).unwrap_or(0),
        })
    }

    fn export_saves(&self, dest: &Path) -> Result<PathBuf> {
        let src = self.memcard_path();
        if !src.is_file() {
            anyhow::bail!("no memory card yet: {}", src.display());
        }
        let target = if dest.is_dir() {
            dest.join(src.file_name().context("memory card has no file name")?)
        } else {
            dest.to_path_buf()
        };
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        std::fs::copy(&src, &target)
            .with_context(|| format!("copy {} to {}", src.display(), target.display()))?;
        Ok(target)
    }

    fn import_saves(&self, src: &Path) -> Result<PathBuf> {
        let meta = std::fs::metadata(src).with_context(|| format!("read {}", src.display()))?;
        if meta.len() != CARD_BYTES {
            anyhow::bail!(
                "{} is not a PS2 memory card: expected {} bytes, got {}",
                src.display(),
                CARD_BYTES,
                meta.len()
            );
        }
        let dst = self.memcard_path();
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        if dst.exists() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let backup = dst.with_extension(format!("ps2.bak-{stamp}"));
            std::fs::copy(&dst, &backup)
                .with_context(|| format!("back up {} to {}", dst.display(), backup.display()))?;
        }
        std::fs::copy(src, &dst)
            .with_context(|| format!("copy {} to {}", src.display(), dst.display()))?;
        Ok(dst)
    }

    fn install(&self) -> Result<Child> {
        let root = &self.config.engine.root;
        if !root.join("crates/ssx3").is_dir() {
            anyhow::bail!(
                "{} is not an ssx3-decomp checkout (crates/ssx3 missing)",
                root.display()
            );
        }
        std::fs::create_dir_all(&self.config.paths.saves)
            .with_context(|| format!("create {}", self.config.paths.saves.display()))?;
        let log_path = self.config.paths.saves.join("install.log");
        let out = std::fs::File::create(&log_path)
            .with_context(|| format!("create {}", log_path.display()))?;
        let err = out.try_clone().context("clone install log")?;
        let mut cmd = shell_command(SETUP_AND_BUILD);
        cmd.current_dir(root)
            .env("SSX3_ISO", &self.config.paths.iso)
            .stdout(out)
            .stderr(err);
        cmd.spawn()
            .with_context(|| format!("start the engine build in {}", root.display()))
    }

    fn launch(&self, config: &LaunchConfig) -> Result<Child> {
        let binary = self.launch_binary();
        if !binary.exists() {
            anyhow::bail!(
                "engine binary missing: {} (build it first)",
                binary.display()
            );
        }
        std::fs::create_dir_all(&self.config.paths.saves)
            .with_context(|| format!("create {}", self.config.paths.saves.display()))?;
        // Merge, never overwrite: the engine's own overlay (F10) writes this
        // file too, and a launch must not wipe what the player changed.
        let mut values = self.read_settings().unwrap_or_default();
        for (k, v) in &self.config.settings {
            values.insert(k.clone(), v.clone());
        }
        self.write_settings(&values)?;

        // A copy of the card before the game can write to it: cheap (8 MB)
        // insurance against a crash mid-save or a bad experiment.
        if let Err(e) = backup_memcard(&self.config.paths.saves, &self.memcard_path()) {
            eprintln!("memory card backup skipped: {e:#}");
        }

        let mut cmd = match config.wrapper.split_first() {
            Some((program, rest)) => {
                let mut c = Command::new(program);
                c.args(rest).arg(&binary);
                c
            }
            None => Command::new(&binary),
        };
        // The engine binary is a console program: hide the console window
        // that Windows would otherwise attach for a GUI parent.
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        cmd.current_dir(&self.config.engine.root)
            .env("SSX3_ISO", &self.config.paths.iso)
            .env("SSX3_MEMCARD", self.memcard_path())
            .env("SSX3_SETTINGS", self.settings_path());
        let variants = menu_variants_dir();
        for (key, value) in plugin_env(
            &self.config.tricky,
            self.tricky_plugins(),
            variants.as_deref(),
        ) {
            cmd.env(key, value);
        }
        // Always explicit: the engine's default `textures/replace` folder
        // must never apply behind the launcher's back (toggle off = original
        // look).
        cmd.env(
            "SSX3_TEX_REPLACE",
            s2x3_core::textures::launch_replace_env(&self.config),
        );
        // The dump is cumulative: every session adds the textures it uploads
        // (the engine writes each name once), so packs grow to cover
        // everything the player has seen without extra work.
        cmd.env("SSX3_TEX_DUMP", self.config.paths.textures_dump());

        for (k, v) in &self.config.settings {
            cmd.env(k, v);
        }
        for (k, v) in &self.config.launch.env {
            cmd.env(k, v);
        }
        for (k, v) in &config.overrides {
            cmd.env(k, v);
        }
        for (k, v) in &config.extra_env {
            cmd.env(k, v);
        }
        cmd.args(&config.extra_args);

        if let Some(path) = &config.log {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).ok();
            }
            // Keep the previous session's log: after a crash the player
            // starts the game again before anyone asks for the log.
            if path.is_file() {
                let _ = std::fs::rename(path, path.with_extension("prev.log"));
            }
            let out = std::fs::File::create(path)
                .with_context(|| format!("create log {}", path.display()))?;
            let err = out.try_clone().context("clone log handle")?;
            cmd.stdout(out).stderr(err);
        }

        cmd.spawn().with_context(|| match config.wrapper.first() {
            Some(program) => format!("start {} through `{program}`", binary.display()),
            None => format!("start {}", binary.display()),
        })
    }
}

/// The platform's shell running `script` (PowerShell on Windows, a login
/// bash elsewhere, so the user's `cargo` and `python` are on the PATH).
pub fn shell_command(script: &str) -> Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ]);
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut cmd = Command::new("bash");
        cmd.args(["-lc", script]);
        cmd
    }
}

/// How many automatic memory card backups are kept per card.
pub const CARD_BACKUPS: usize = 10;

/// `<saves>/backups`: the automatic copies of the memory cards.
pub fn backups_dir(saves: &Path) -> PathBuf {
    saves.join("backups")
}

/// Copy `card` to `<saves>/backups/<name>-<unix seconds>.ps2` unless the
/// newest backup of that card already has the same content, then drop the
/// oldest beyond [`CARD_BACKUPS`]. Returns the new backup, `None` when there
/// was nothing to back up.
///
/// The card's course records (`s2x3_core::records`) go along as a file
/// beside the backup. A run on a plugin course changes them and not the
/// card: then the newest backup's copy is brought up to date.
pub fn backup_memcard(saves: &Path, card: &Path) -> Result<Option<PathBuf>> {
    if !card.is_file() {
        return Ok(None);
    }
    let name = card
        .file_stem()
        .and_then(|s| s.to_str())
        .context("memory card has no file name")?;
    let dir = backups_dir(saves);
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let mut existing = card_backups(&dir, name);
    let data = std::fs::read(card).with_context(|| format!("read {}", card.display()))?;
    if let Some((_, newest)) = existing.last() {
        if std::fs::read(newest).is_ok_and(|old| old == data) {
            backup_records(card, newest);
            return Ok(None);
        }
    }
    let mut stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Some((last, _)) = existing.last() {
        stamp = stamp.max(last + 1); // two backups within one second
    }
    let target = dir.join(format!("{name}-{stamp}.ps2"));
    std::fs::write(&target, data).with_context(|| format!("write {}", target.display()))?;
    backup_records(card, &target);
    existing.push((stamp, target.clone()));
    while existing.len() > CARD_BACKUPS {
        let (_, old) = existing.remove(0);
        let _ = std::fs::remove_file(s2x3_core::records::records_path(&old));
        let _ = std::fs::remove_file(old);
    }
    Ok(Some(target))
}

/// The card's course records beside its backup; a card without records
/// leaves the backup without them.
fn backup_records(card: &Path, backup: &Path) {
    let from = s2x3_core::records::records_path(card);
    let to = s2x3_core::records::records_path(backup);
    match std::fs::read(&from) {
        Ok(now) => {
            if !std::fs::read(&to).is_ok_and(|old| old == now) {
                let _ = std::fs::write(&to, now);
            }
        }
        Err(_) => {
            let _ = std::fs::remove_file(&to);
        }
    }
}

/// The backups of the card `name` in `dir`, oldest first, with their time.
pub fn card_backups(dir: &Path, name: &str) -> Vec<(u64, PathBuf)> {
    let prefix = format!("{name}-");
    let mut out: Vec<(u64, PathBuf)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let path = e.path();
                    let stem = path
                        .file_stem()?
                        .to_str()?
                        .strip_prefix(&prefix)?
                        .to_string();
                    let stamp = stem.parse::<u64>().ok()?;
                    (path.extension()?.to_str()? == "ps2").then_some((stamp, path))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// [`iso_serial`], remembered per file (path, size, modification time): the
/// status the UI asks for every few seconds must not read megabytes of the
/// disc image each time.
pub fn iso_serial_cached(path: &Path) -> Option<String> {
    type Key = (PathBuf, u64, Option<std::time::SystemTime>);
    static CACHE: std::sync::Mutex<Option<(Key, Option<String>)>> = std::sync::Mutex::new(None);
    let meta = std::fs::metadata(path).ok()?;
    let key: Key = (path.to_path_buf(), meta.len(), meta.modified().ok());
    let mut cache = CACHE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((cached, serial)) = cache.as_ref() {
        if *cached == key {
            return serial.clone();
        }
    }
    let serial = iso_serial(path);
    *cache = Some((key, serial.clone()));
    serial
}

/// How many bytes an ISO9660 image is short of the volume size its own
/// header declares: `Some(n)` for a file that is still being copied or was
/// cut off, `None` when it is complete or is not a readable ISO.
pub fn iso_missing_bytes(path: &Path) -> Option<u64> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut pvd = [0u8; 2048];
    f.seek(SeekFrom::Start(16 * 2048)).ok()?;
    f.read_exact(&mut pvd).ok()?;
    if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
        return None;
    }
    let blocks = u32::from_le_bytes(pvd[80..84].try_into().ok()?) as u64;
    let block_size = u16::from_le_bytes(pvd[128..130].try_into().ok()?) as u64;
    let missing = (blocks * block_size).saturating_sub(len);
    (missing > 0).then_some(missing)
}

/// Read the boot serial from the ISO's first sectors: `SYSTEM.CNF` is one of
/// the first files, so a small scan finds `BOOT2=cdrom0:\\SLUS_207.72;1`.
pub fn iso_serial(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 8 * 1024 * 1024];
    f.seek(SeekFrom::Start(0)).ok()?;
    let mut filled = 0usize;
    while filled < buf.len() {
        match f.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&buf[..filled]);
    let idx = text.find("BOOT2=cdrom0:")?;
    let rest = &text[idx + "BOOT2=cdrom0:".len()..];
    let rest = rest.trim_start_matches(['\\', '/']);
    let serial: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.' || *c == '-')
        .collect();
    let serial = serial.trim_end_matches(";1").to_string();
    (!serial.is_empty()).then_some(serial)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_fields_are_the_quick_start_set() {
        let basic: Vec<&str> = SCHEMA.iter().filter(|f| f.basic).map(|f| f.key).collect();
        assert_eq!(
            basic,
            [
                "SSX3_TICK_HZ",
                "SSX3_MENU_ASPECT",
                "SSX3_FULLSCREEN",
                "SSX3_SKIP_MOVIES",
                "SSX3_RENDER_SCALE",
                "SSX3_STICK_TRICKS",
            ]
        );
    }

    #[test]
    fn help_texts_are_one_short_sentence() {
        for f in SCHEMA {
            assert!(f.help.chars().count() <= 90, "{}: help too long", f.key);
            assert!(!f.help.contains(". "), "{}: more than one sentence", f.key);
        }
    }

    #[test]
    fn schema_is_consistent() {
        for f in SCHEMA {
            assert!(
                ["display", "graphics", "controls", "advanced"].contains(&f.group),
                "{}: group `{}`",
                f.key,
                f.group
            );
            assert!(f.accepts(f.default), "{}: default `{}`", f.key, f.default);
            if let FieldKind::Choice(choices) = f.kind {
                assert_eq!(choices.len(), f.choice_labels.len(), "{}", f.key);
                assert!(choices.contains(&""), "{}: no unset choice", f.key);
            }
        }
        let mut keys: Vec<_> = SCHEMA.iter().map(|f| f.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), SCHEMA.len(), "duplicate keys");
    }

    #[test]
    fn plugin_env_follows_the_tricky_switches() {
        let mut t = s2x3_core::TrickySettings {
            iso: PathBuf::from("/discs/SSX Tricky (USA).iso"),
            ..Default::default()
        };
        let both = TrickyPlugins {
            music: true,
            hud: true,
            records: false,
            menu: false,
            boards: false,
        };
        let music_only = TrickyPlugins {
            music: true,
            hud: false,
            records: false,
            menu: false,
            boards: false,
        };
        let all = TrickyPlugins {
            records: true,
            ..both
        };
        let none = TrickyPlugins::default();
        let get = |t: &s2x3_core::TrickySettings, installed: TrickyPlugins, key: &str| {
            plugin_env(t, installed, Some(Path::new("/cache/variants")))
                .into_iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v)
        };
        let off = vec![("SSX3_PLUGINS", "0".to_string())];
        // courses on: every plugin, the disc folder, the game's own music
        // elsewhere; a HUD plugin that was not chosen is left out by name
        assert_eq!(get(&t, music_only, "SSX3_PLUGINS"), None);
        assert_eq!(get(&t, both, "SSX3_DISC_DIR").as_deref(), Some("/discs"));
        assert_eq!(get(&t, both, "SSX3_TRICKY_MUSIC"), None);
        assert_eq!(
            get(&t, both, "SSX3_PLUGINS").as_deref(),
            Some("tricky,tricky-music")
        );
        // the records plugin is named with the courses
        assert_eq!(
            get(&t, all, "SSX3_PLUGINS").as_deref(),
            Some("tricky,tricky-music,tricky-records")
        );
        // music on every event needs the plugin
        t.music = s2x3_core::TrickyMusic::Mix;
        assert_eq!(get(&t, both, "SSX3_TRICKY_MUSIC").as_deref(), Some("mix"));
        t.music = s2x3_core::TrickyMusic::All;
        assert_eq!(get(&t, both, "SSX3_TRICKY_MUSIC").as_deref(), Some("all"));
        assert_eq!(get(&t, none, "SSX3_TRICKY_MUSIC"), None);
        // the HUD chosen: every plugin again, all its parts
        assert_eq!(get(&t, both, "SSX3_TRICKY_HUD_PARTS"), None);
        t.hud = true;
        assert_eq!(get(&t, both, "SSX3_PLUGINS"), None);
        assert_eq!(
            get(&t, both, "SSX3_TRICKY_HUD_PARTS").as_deref(),
            Some("mlf")
        );
        // only the parts that are chosen; none of them is the HUD off
        t.hud_parts.meter = false;
        assert_eq!(
            get(&t, both, "SSX3_TRICKY_HUD_PARTS").as_deref(),
            Some("lf")
        );
        t.hud_parts.layout = false;
        t.hud_parts.font = false;
        assert_eq!(get(&t, both, "SSX3_TRICKY_HUD_PARTS"), None);
        assert_eq!(
            get(&t, both, "SSX3_PLUGINS").as_deref(),
            Some("tricky,tricky-music")
        );
        t.hud_parts = s2x3_core::HudParts::default();
        // courses off: only the plugins that are wanted, or nothing
        t.enabled = false;
        assert_eq!(
            get(&t, both, "SSX3_PLUGINS").as_deref(),
            Some("tricky-music,tricky-hud")
        );
        // the records plugin stays: it keeps the game's own events too
        assert_eq!(
            get(&t, all, "SSX3_PLUGINS").as_deref(),
            Some("tricky-music,tricky-hud,tricky-records")
        );
        assert_eq!(get(&t, both, "SSX3_TRICKY_MUSIC").as_deref(), Some("all"));
        assert_eq!(
            get(&t, music_only, "SSX3_PLUGINS").as_deref(),
            Some("tricky-music")
        );
        assert_eq!(plugin_env(&t, none, None), off);
        t.music = s2x3_core::TrickyMusic::Courses;
        assert_eq!(get(&t, both, "SSX3_PLUGINS").as_deref(), Some("tricky-hud"));
        assert_eq!(plugin_env(&t, music_only, None), off);
        t.hud = false;
        assert_eq!(plugin_env(&t, both, None), off);
        // music switched off: told to stay out on the courses, and no
        // reason to load it without them
        t.enabled = true;
        t.music = s2x3_core::TrickyMusic::All;
        t.music_on = false;
        assert_eq!(get(&t, both, "SSX3_TRICKY_MUSIC").as_deref(), Some("off"));
        assert_eq!(get(&t, both, "SSX3_PLUGINS").as_deref(), Some("tricky"));
        assert_eq!(get(&t, none, "SSX3_TRICKY_MUSIC"), None);
        t.enabled = false;
        assert_eq!(plugin_env(&t, both, None), off);
        // nothing of Tricky chosen: the records plugin alone
        assert_eq!(
            get(&t, all, "SSX3_PLUGINS").as_deref(),
            Some("tricky-records")
        );
    }

    #[test]
    fn the_boards_plugin_follows_its_switch() {
        let mut t = s2x3_core::TrickySettings {
            enabled: false,
            ..Default::default()
        };
        let with_boards = TrickyPlugins {
            boards: true,
            ..Default::default()
        };
        let get = |t: &s2x3_core::TrickySettings, installed: TrickyPlugins| {
            plugin_env(t, installed, None)
                .into_iter()
                .find(|(k, _)| *k == "SSX3_PLUGINS")
                .map(|(_, v)| v)
        };
        // on by default: loaded on its own
        assert_eq!(get(&t, with_boards).as_deref(), Some("custom-boards"));
        // off: nothing else wanted, so no plugins at all
        t.boards = false;
        assert_eq!(get(&t, with_boards).as_deref(), Some("0"));
        // off with the courses on: left out by name
        t.enabled = true;
        assert_eq!(get(&t, with_boards).as_deref(), Some("tricky"));
        // not there: nothing changes for the others
        t.boards = true;
        assert_eq!(get(&t, TrickyPlugins::default()), None);
    }

    #[test]
    fn the_menu_plugin_is_loaded_when_chosen_and_gets_its_variant() {
        let mut t = s2x3_core::TrickySettings::default();
        let with_menu = TrickyPlugins {
            menu: true,
            ..Default::default()
        };
        let variants = Path::new("/cache/variants");
        let get = |t: &s2x3_core::TrickySettings, installed: TrickyPlugins, key: &str| {
            plugin_env(t, installed, Some(variants))
                .into_iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v)
        };
        // there and not chosen: left out by name, nothing served
        assert_eq!(
            get(&t, with_menu, "SSX3_PLUGINS").as_deref(),
            Some("tricky")
        );
        assert_eq!(get(&t, with_menu, "SSX3_DATA_OVERLAY_DIR"), None);
        // chosen: every plugin, all three colour parts; the plugin's row
        // colours are always off
        t.menu.enabled = true;
        assert_eq!(get(&t, with_menu, "SSX3_PLUGINS"), None);
        assert_eq!(
            get(&t, with_menu, "SSX3_DATA_OVERLAY_DIR").as_deref(),
            Some("/cache/variants/cpsr")
        );
        assert_eq!(
            get(&t, with_menu, "SSX3_FRESH_MENU_ROWS").as_deref(),
            Some("0")
        );
        // parts switched off one by one
        t.menu.panels = false;
        t.menu.rows = false;
        assert_eq!(
            get(&t, with_menu, "SSX3_DATA_OVERLAY_DIR").as_deref(),
            Some("/cache/variants/cs")
        );
        assert_eq!(
            get(&t, with_menu, "SSX3_FRESH_MENU_ROWS").as_deref(),
            Some("0")
        );
        // without the courses it is the only plugin
        t.enabled = false;
        t.music_on = false;
        assert_eq!(
            get(&t, with_menu, "SSX3_PLUGINS").as_deref(),
            Some("fresh-menu")
        );
        // the text part alone is a variant of its own
        t.menu.rows = true;
        t.menu.colours = false;
        t.menu.selection = false;
        assert_eq!(
            get(&t, with_menu, "SSX3_DATA_OVERLAY_DIR").as_deref(),
            Some("/cache/variants/r")
        );
        assert_eq!(
            get(&t, with_menu, "SSX3_FRESH_MENU_ROWS").as_deref(),
            Some("0")
        );
        // every part off is the plugin off
        t.menu.rows = false;
        t.menu.colours = false;
        t.menu.selection = false;
        assert_eq!(
            plugin_env(&t, with_menu, Some(variants)),
            vec![("SSX3_PLUGINS", "0".to_string())]
        );
        // chosen but not installed changes nothing
        t.menu = s2x3_core::MenuSettings {
            enabled: true,
            ..Default::default()
        };
        assert_eq!(
            plugin_env(&t, TrickyPlugins::default(), Some(variants)),
            vec![("SSX3_PLUGINS", "0".to_string())]
        );
    }

    #[test]
    fn presets_only_use_valid_values() {
        for p in PRESETS.iter().chain(VARIANTS) {
            for (key, value) in p.values {
                let field = SCHEMA
                    .iter()
                    .find(|f| f.key == *key)
                    .unwrap_or_else(|| panic!("{}: unknown key {key}", p.id));
                assert!(field.accepts(value), "{}: {key}={value}", p.id);
            }
        }
    }

    #[test]
    fn settings_file_drops_the_retired_lighting_keys() {
        let old = "SSX3_AA=fxaa\nSSX3_SHADOWS=1\nSSX3_SHADOW_SOFT=8\nSSX3_SHADOW_STRENGTH=0.5\nSSX3_TERRAIN_FLAT=0.5\nSSX3_OWN=keep\n";
        let mut values = BTreeMap::new();
        values.insert("SSX3_AA".to_string(), "".to_string());
        values.insert("SSX3_SHADOWS".to_string(), "1".to_string());
        let text = merge_settings(old, &values);
        assert!(!text.contains("SSX3_SHADOW"), "{text}");
        assert!(!text.contains("SSX3_TERRAIN_FLAT"), "{text}");
        assert!(
            !text.contains("SSX3_AA"),
            "an emptied value is removed: {text}"
        );
        assert!(
            text.contains("SSX3_OWN=keep\n"),
            "unknown keys stay: {text}"
        );
    }

    #[test]
    fn card_backups_skip_unchanged_cards_and_rotate() {
        let tmp = tempfile::tempdir().unwrap();
        let saves = tmp.path();
        let card = saves.join("career.ps2");
        assert_eq!(backup_memcard(saves, &card).unwrap(), None, "no card yet");

        std::fs::write(&card, b"one").unwrap();
        let first = backup_memcard(saves, &card).unwrap().expect("first backup");
        assert_eq!(std::fs::read(&first).unwrap(), b"one");
        assert_eq!(backup_memcard(saves, &card).unwrap(), None, "unchanged");

        for i in 0..CARD_BACKUPS + 3 {
            std::fs::write(&card, format!("save {i}")).unwrap();
            assert!(backup_memcard(saves, &card).unwrap().is_some());
        }
        let kept = card_backups(&backups_dir(saves), "career");
        assert_eq!(kept.len(), CARD_BACKUPS);
        assert!(!first.exists(), "the oldest backup is dropped");
        let newest = &kept.last().unwrap().1;
        assert_eq!(
            std::fs::read(newest).unwrap(),
            format!("save {}", CARD_BACKUPS + 2).as_bytes()
        );
        // another card's backups are not counted or touched
        assert!(card_backups(&backups_dir(saves), "party").is_empty());
    }

    #[test]
    fn card_backups_take_the_course_records_along() {
        let tmp = tempfile::tempdir().unwrap();
        let saves = tmp.path();
        let card = saves.join("career.ps2");
        let records = s2x3_core::records::records_path(&card);
        std::fs::write(&card, b"one").unwrap();
        let first = backup_memcard(saves, &card).unwrap().expect("first backup");
        let kept = s2x3_core::records::records_path(&first);
        assert!(!kept.exists(), "no records, none kept");

        // a run on a plugin course changes the records and not the card
        std::fs::write(&records, b"run 1").unwrap();
        assert_eq!(backup_memcard(saves, &card).unwrap(), None);
        assert_eq!(std::fs::read(&kept).unwrap(), b"run 1");

        // a new backup has its own copy; the records file is no backup
        std::fs::write(&card, b"two").unwrap();
        std::fs::write(&records, b"run 2").unwrap();
        let second = backup_memcard(saves, &card).unwrap().expect("second");
        assert_eq!(
            std::fs::read(s2x3_core::records::records_path(&second)).unwrap(),
            b"run 2"
        );
        assert_eq!(std::fs::read(&kept).unwrap(), b"run 1");
        assert_eq!(card_backups(&backups_dir(saves), "career").len(), 2);

        // dropped backups take their records with them
        for i in 0..CARD_BACKUPS {
            std::fs::write(&card, format!("save {i}")).unwrap();
            backup_memcard(saves, &card).unwrap();
        }
        assert!(!first.exists() && !kept.exists());
    }

    #[test]
    fn serial_cache_follows_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let iso = tmp.path().join("a.iso");
        std::fs::write(&iso, b"....BOOT2=cdrom0:\\SLUS_207.72;1....").unwrap();
        assert_eq!(iso_serial_cached(&iso).as_deref(), Some("SLUS_207.72"));
        std::fs::write(&iso, b"........BOOT2=cdrom0:\\SLUS_203.26;1........").unwrap();
        assert_eq!(iso_serial_cached(&iso).as_deref(), Some("SLUS_203.26"));
    }
}
