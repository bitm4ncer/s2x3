//! S2X3 core: models and the engine adapter contract.
//!
//! The launcher never links an engine. It writes settings, checks paths and
//! starts a child process. Everything engine specific lives behind
//! [`EngineAdapter`], so the Xbox recomp (or a web build) can be added later
//! without touching the UI.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Child;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub mod card;
pub mod proc;
pub mod records;
pub mod textures;

pub const CONFIG_ENV: &str = "S2X3_CONFIG";

/// What an engine can do. The UI shows fields and buttons from this, so a
/// new engine does not need UI code.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    pub platforms: Vec<String>,
    pub needs_disc: bool,
    pub plugins: bool,
    pub netplay: bool,
    pub splitscreen: bool,
    pub max_tick_hz: u32,
    pub notes: Vec<String>,
}

impl Default for Capabilities {
    fn default() -> Self {
        Self {
            platforms: vec![],
            needs_disc: true,
            plugins: false,
            netplay: false,
            splitscreen: false,
            max_tick_hz: 60,
            notes: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    Bool,
    Integer {
        min: i64,
        max: i64,
    },
    Choice(&'static [&'static str]),
    /// A decimal number in a range (`1.2`).
    Decimal {
        min: f64,
        max: f64,
    },
    /// A pixel size, `WIDTHxHEIGHT`.
    Size,
    Text,
}

#[derive(Debug, Clone)]
pub struct SettingsField {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: FieldKind,
    /// What the engine does when the key is unset (`""` for a choice whose
    /// default is the empty value).
    pub default: &'static str,
    /// Which settings group a front end files the field under
    /// (`display`, `graphics`, `controls`, `advanced`).
    pub group: &'static str,
    /// Display names for a `Choice`, parallel to its values. Empty: show
    /// the values themselves (`""` as "Auto").
    pub choice_labels: &'static [&'static str],
    /// A section within the group (`picture`, `light`, `effects`; `""`:
    /// none). Front ends list a group's fields under their sections.
    pub section: &'static str,
    /// The key of a `Bool` field this one only works with (`""`: none).
    /// Front ends show it as part of that field and grey it out while
    /// that field is off.
    pub requires: &'static str,
    /// The engine marks the feature experimental (or it needs an engine
    /// change that is not merged): front ends flag it.
    pub experimental: bool,
    /// Shown in the launcher's Minimal mode (the quick-start settings);
    /// the others only in Advanced.
    pub basic: bool,
}

impl SettingsField {
    /// Is `value` acceptable for this field? The empty value always is: it
    /// means "unset, use the engine's default".
    pub fn accepts(&self, value: &str) -> bool {
        if value.is_empty() {
            return true;
        }
        match self.kind {
            FieldKind::Bool => matches!(value, "0" | "1"),
            FieldKind::Integer { min, max } => value
                .parse::<i64>()
                .map(|v| v >= min && v <= max)
                .unwrap_or(false),
            FieldKind::Choice(choices) => choices.contains(&value),
            FieldKind::Decimal { min, max } => value
                .parse::<f64>()
                .map(|v| v.is_finite() && v >= min && v <= max)
                .unwrap_or(false),
            FieldKind::Size => value
                .split_once(['x', 'X'])
                .map(|(w, h)| {
                    let ok = |n: &str| n.parse::<u32>().is_ok_and(|v| (16..=16384).contains(&v));
                    ok(w) && ok(h)
                })
                .unwrap_or(false),
            FieldKind::Text => true,
        }
    }
}

/// A named set of values a front end can apply in one step.
#[derive(Debug, Clone)]
pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    /// `(key, value)`; `""` unsets the key (engine default).
    pub values: &'static [(&'static str, &'static str)],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Ready(String),
    Missing(String),
}

impl Status {
    pub fn is_ready(&self) -> bool {
        matches!(self, Status::Ready(_))
    }
}

#[derive(Debug, Clone)]
pub struct Detection {
    pub engine: Status,
    pub disc: Status,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LaunchConfig {
    /// Settings for this run only, on top of the saved file.
    pub overrides: BTreeMap<String, String>,
    /// Raw environment for this run (advanced/diagnostic keys that are not
    /// part of the launcher's schema). Not validated.
    pub extra_env: BTreeMap<String, String>,
    pub extra_args: Vec<String>,
    /// Capture the engine's stdout/stderr here instead of inheriting them.
    pub log: Option<std::path::PathBuf>,
    /// Programs to start the engine through, in order (`gamemoderun`,
    /// `mangohud`, ...). Empty: start the engine directly.
    pub wrapper: Vec<String>,
}

/// One installed engine. Engines are addressed by id (`ps2-rust`,
/// `xbox-recomp`, ...).
pub trait EngineAdapter {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> Capabilities;
    fn detect(&self) -> Detection;
    fn settings_schema(&self) -> &'static [SettingsField];

    /// Ready-made combinations of settings (optional).
    fn presets(&self) -> &'static [Preset] {
        &[]
    }

    /// Other ways to start one session (`windowed`, `safe mode`): values
    /// that apply to that run only, on top of the saved settings (optional).
    fn launch_variants(&self) -> &'static [Preset] {
        &[]
    }

    /// Settings as the engine sees them: file first, then the launcher's
    /// overrides.
    fn read_settings(&self) -> Result<BTreeMap<String, String>>;
    fn write_settings(&self, values: &BTreeMap<String, String>) -> Result<()>;

    /// Start the engine. The caller owns the child (stdio, wait, logs).
    fn launch(&self, config: &LaunchConfig) -> Result<Child>;

    /// Where the engine keeps its saves and whether they exist.
    fn saves_info(&self) -> Result<SavesInfo> {
        anyhow::bail!("this engine has no save file")
    }

    /// Copy the engine's save file to `dest` (a file or an existing folder).
    fn export_saves(&self, _dest: &Path) -> Result<PathBuf> {
        anyhow::bail!("this engine cannot export saves")
    }

    /// Replace the engine's save file with `src`, after backing up the old one.
    fn import_saves(&self, _src: &Path) -> Result<PathBuf> {
        anyhow::bail!("this engine cannot import saves")
    }

    /// Build/install the engine from its sources (optional). Returns a child
    /// whose output the caller may capture.
    fn install(&self) -> Result<Child> {
        anyhow::bail!("this engine has no installer")
    }
}

/// On-disk launcher config: where the engine, the disc and the saves are.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub engine: EngineRef,
    #[serde(default)]
    pub paths: Paths,
    /// Launcher-side defaults, written into the engine's settings file.
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    /// Launcher behaviour that is not an engine setting.
    #[serde(default)]
    pub ui: Ui,
    /// Texture pack state: which packs are on, their order, and whether the
    /// offline extraction has run for the current ISO.
    #[serde(default)]
    pub textures: TexturesSettings,
    /// The SSX Tricky plugin: its disc image and whether its courses are on.
    #[serde(default)]
    pub tricky: TrickySettings,
    /// How the engine process is started (wrapper programs, extra
    /// environment).
    #[serde(default)]
    pub launch: LaunchSettings,
    /// Play time, counted by the launcher.
    #[serde(default)]
    pub stats: Stats,
}

/// How the launcher starts the engine process.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LaunchSettings {
    /// Programs the engine is started through, separated by spaces
    /// (`gamemoderun mangohud`). Empty: start it directly.
    #[serde(default)]
    pub wrapper: String,
    /// Extra environment for every launch (keys outside the schema).
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

impl LaunchSettings {
    pub fn wrapper_argv(&self) -> Vec<String> {
        self.wrapper
            .split_whitespace()
            .map(str::to_string)
            .collect()
    }
}

/// What the launcher counts about play sessions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    #[serde(default)]
    pub play_seconds: u64,
    #[serde(default)]
    pub sessions: u64,
    /// Unix seconds of the last session's end; 0 = never.
    #[serde(default)]
    pub last_played: u64,
}

/// The Tricky plugin as the launcher keeps it (spec: Tricky tab).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrickySettings {
    /// Load the plugin's courses at launch. Absent = on: an installed plugin
    /// with a usable disc should just work.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// The user's SSX Tricky (USA) image, `SLUS-20326`. Empty = look for one
    /// next to the SSX 3 image.
    #[serde(default)]
    pub iso: PathBuf,
    /// Boot serial read when the image was picked (`SLUS_203.26`).
    #[serde(default)]
    pub serial: String,
    /// Where SSX Tricky's songs play (the `tricky-music` plugin).
    #[serde(default)]
    pub music: TrickyMusic,
    /// Play SSX Tricky's songs at all. Absent = on, as before the switch
    /// existed; off keeps the chosen place for when it is turned on again.
    #[serde(default = "default_true")]
    pub music_on: bool,
    /// Draw SSX Tricky's boost bar in place of the game's meter (the
    /// `tricky-hud` plugin). Off unless chosen: it is work in progress.
    #[serde(default)]
    pub hud: bool,
    /// Which parts of Tricky's HUD are taken when it is on.
    #[serde(default)]
    pub hud_parts: HudParts,
    /// SSX 3's menus in fresher colours (the `fresh-menu` plugin).
    #[serde(default)]
    pub menu: MenuSettings,
    /// The boards made in the board editor (the `custom-boards` plugin).
    /// Absent = on: boards the player applied should be in the game.
    #[serde(default = "default_true")]
    pub boards: bool,
}

/// The parts of the `tricky-hud` plugin, each on its own switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HudParts {
    /// Tricky's boost meter, TRICKY letters, ball and trick points pill.
    #[serde(default = "default_true")]
    pub meter: bool,
    /// The speed in one line with the time below it; with the font, the
    /// place in Tricky's yellow.
    #[serde(default = "default_true")]
    pub layout: bool,
    /// Tricky's font in the HUD and the menus.
    #[serde(default = "default_true")]
    pub font: bool,
}

impl Default for HudParts {
    fn default() -> Self {
        Self {
            meter: true,
            layout: true,
            font: true,
        }
    }
}

impl HudParts {
    /// The plugin's name for the chosen parts (a letter each: `mlf`),
    /// `None` when none is chosen.
    pub fn letters(&self) -> Option<String> {
        let name: String = [(self.meter, 'm'), (self.layout, 'l'), (self.font, 'f')]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, letter)| *letter)
            .collect();
        (!name.is_empty()).then_some(name)
    }
}

/// What the `fresh-menu` plugin changes, each part on its own switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuSettings {
    /// The plugin is used at all. Off unless chosen.
    #[serde(default)]
    pub enabled: bool,
    /// Colours more saturated and a little brighter.
    #[serde(default = "default_true")]
    pub colours: bool,
    /// The dark see-through panels behind text lighter.
    #[serde(default = "default_true")]
    pub panels: bool,
    /// The selected row a clear orange in place of its brown.
    #[serde(default = "default_true")]
    pub selection: bool,
    /// White menu text white on screen (the game draws it light grey).
    #[serde(default = "default_true")]
    pub rows: bool,
    /// The menus' pictures redrawn larger (a texture pack, see
    /// `textures::MENU_PACK`).
    #[serde(default = "default_true")]
    pub graphics: bool,
}

impl Default for MenuSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            colours: true,
            panels: true,
            selection: true,
            rows: true,
            graphics: true,
        }
    }
}

impl MenuSettings {
    /// The plugin's name of the layout files for the chosen parts (a
    /// letter each: `cpsr`), `None` when none is chosen.
    pub fn variant(&self) -> Option<String> {
        let name: String = [
            (self.colours, 'c'),
            (self.panels, 'p'),
            (self.selection, 's'),
            (self.rows, 'r'),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, letter)| *letter)
        .collect();
        (!name.is_empty()).then_some(name)
    }

    /// Something is switched on.
    pub fn any(&self) -> bool {
        self.enabled && self.variant().is_some()
    }
}

/// Where the `tricky-music` plugin plays SSX Tricky's songs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrickyMusic {
    /// On the Tricky courses only.
    #[default]
    Courses,
    /// On every event, sharing the turns with SSX 3's own songs.
    Mix,
    /// On every event, in place of SSX 3's songs.
    All,
}

impl TrickyMusic {
    pub const ALL: [TrickyMusic; 3] = [Self::Courses, Self::Mix, Self::All];

    /// The config's and the UI's word for it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Courses => "courses",
            Self::Mix => "mix",
            Self::All => "all",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// The plugin's `SSX3_TRICKY_MUSIC`; `None` leaves it to the courses.
    pub fn plugin_value(self) -> Option<&'static str> {
        (self != Self::Courses).then(|| self.id())
    }
}

fn default_true() -> bool {
    true
}

impl Default for TrickySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            iso: PathBuf::new(),
            serial: String::new(),
            music: TrickyMusic::Courses,
            music_on: true,
            hud: false,
            hud_parts: HudParts::default(),
            menu: MenuSettings::default(),
            boards: true,
        }
    }
}

/// Texture pack state kept in the config (spec: textures design).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TexturesSettings {
    /// Pack id → enabled. Absent = not installed.
    #[serde(default)]
    pub enabled: BTreeMap<String, bool>,
    /// Pack ids first-in-list wins a shared texture hash.
    #[serde(default)]
    pub priority: Vec<String>,
    /// Hash of the ISO the offline extraction ran against ("" = never).
    #[serde(default)]
    pub iso_marker: String,
    /// Cheap ISO fingerprint taken at extraction time: size and mtime. Lets
    /// the UI notice a swapped disc without hashing gigabytes on every render.
    #[serde(default)]
    pub iso_size: u64,
    #[serde(default)]
    pub iso_mtime: u64,
    /// Textures in the dump after the last complete read, and when it ran
    /// (Unix seconds). A different live count means an interrupted read.
    #[serde(default)]
    pub dump_count: usize,
    #[serde(default)]
    pub dump_read_at: u64,
    /// The legacy texreplace migration ran once; deletions of the imported
    /// pack stay deleted.
    #[serde(default)]
    pub legacy_migrated: bool,
    /// The xbox-buttons pack was generated once from the dump; deleting the
    /// pack is not undone by the next launch (re-enabled by re-picking Xbox
    /// prompts, which resets this).
    #[serde(default)]
    pub generated_xbox: bool,
    /// [`textures::retire_xbox_import`] ran: an old import of only the
    /// Xbox atlases was switched off once.
    #[serde(default)]
    pub xbox_import_retired: bool,
}

/// Launcher UI preferences.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ui {
    /// Which button prompts to show and inject: "xbox" or "ps2".
    #[serde(default = "default_buttons")]
    pub buttons: String,
    /// How much the launcher shows: "minimal" (the quick-start settings)
    /// or "advanced" (everything).
    #[serde(default = "default_mode")]
    pub mode: String,
}

fn default_buttons() -> String {
    "xbox".into()
}

fn default_mode() -> String {
    "minimal".into()
}

impl Ui {
    /// Switch between "minimal" and "advanced"; anything else is refused.
    pub fn set_mode(&mut self, mode: &str) -> Result<()> {
        if !["minimal", "advanced"].contains(&mode) {
            anyhow::bail!("unknown launcher mode \"{mode}\" (minimal or advanced)");
        }
        self.mode = mode.to_string();
        Ok(())
    }
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            buttons: default_buttons(),
            mode: default_mode(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineRef {
    pub id: String,
    pub root: PathBuf,
}

impl Default for EngineRef {
    fn default() -> Self {
        Self {
            id: "ps2-rust".into(),
            root: PathBuf::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Paths {
    pub iso: PathBuf,
    pub saves: PathBuf,
    /// Texture replacement folder for the Xbox button prompts.
    #[serde(default)]
    pub texreplace: PathBuf,
    /// The active memory card image (save profile). Empty means the classic
    /// `saves/ssx3-mc0.ps2`.
    #[serde(default)]
    pub memcard: PathBuf,
    /// Root of the launcher-managed texture pack store: `dump/` (extracted
    /// game textures), `packs/<id>/` (installed packs), `active/` (merge
    /// folder handed to the engine at launch).
    #[serde(default)]
    pub textures: PathBuf,
}

impl Paths {
    /// The memory card the game plays on; `memcard` when set, else the
    /// classic `ssx3-mc0.ps2` next to the saves.
    pub fn active_memcard(&self) -> PathBuf {
        if self.memcard.as_os_str().is_empty() {
            self.saves.join("ssx3-mc0.ps2")
        } else {
            self.memcard.clone()
        }
    }
}

/// `$S2X3_CONFIG`, else `%APPDATA%/s2x3/config.toml` on Windows, else
/// `$XDG_CONFIG_HOME/s2x3/config.toml`, else `~/.config/s2x3/config.toml`.
pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os(CONFIG_ENV) {
        return PathBuf::from(p);
    }
    #[cfg(target_os = "windows")]
    if let Some(dir) = std::env::var_os("APPDATA") {
        return PathBuf::from(dir).join("s2x3").join("config.toml");
    }
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(dir).join("s2x3").join("config.toml");
    }
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home)
        .join(".config")
        .join("s2x3")
        .join("config.toml")
}

/// Configuration path used before the project was renamed. Read once so an
/// existing installation keeps its engine, disc and save paths.
fn legacy_config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(dir) = std::env::var_os("APPDATA") {
        return PathBuf::from(dir).join("slope3").join("config.toml");
    }
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(dir).join("slope3").join("config.toml");
    }
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home)
        .join(".config")
        .join("slope3")
        .join("config.toml")
}

impl Config {
    pub fn load() -> Result<Self> {
        let path = config_path();
        if !path.exists() && std::env::var_os(CONFIG_ENV).is_none() {
            let old = legacy_config_path();
            if old.exists() {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::copy(&old, &path);
            }
        }
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text =
            std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("parse {}", path.display()))
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        let text = toml::to_string_pretty(self)?;
        // Write next to the target and rename: a crash or a full disk in the
        // middle of the write must not leave half a config behind.
        let tmp = path.with_extension(format!("toml.tmp-{}", std::process::id()));
        std::fs::write(&tmp, text).with_context(|| format!("write {}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            anyhow::Error::new(e).context(format!("replace {}", path.display()))
        })
    }

    /// Change the stored config: load the current file, apply `change`,
    /// save. Serialised within the process, so a long job that finishes
    /// late (an upscale, a game session) never writes back the config it
    /// read when it started. Nothing is saved when `change` fails.
    pub fn update<T>(change: impl FnOnce(&mut Config) -> Result<T>) -> Result<T> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut config = Self::load()?.resolved();
        let out = change(&mut config)?;
        config.save()?;
        Ok(out)
    }

    /// Fill in what the user did not set: saves next to the config, engine
    /// root from the repository location.
    pub fn resolved(&self) -> Self {
        let mut c = self.clone();
        if c.paths.saves.as_os_str().is_empty() {
            let base = config_path()
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            c.paths.saves = base.join("saves");
        }
        if c.paths.texreplace.as_os_str().is_empty() {
            let base = c
                .paths
                .saves
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            c.paths.texreplace = base.join("texreplace");
        }
        if c.paths.textures.as_os_str().is_empty() {
            let base = c
                .paths
                .saves
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            c.paths.textures = base.join("textures");
        }
        if c.tricky.iso.as_os_str().is_empty() {
            if let Some(dir) = c.paths.iso.parent() {
                c.tricky.iso = find_tricky_iso(dir).unwrap_or_default();
            }
        }
        c
    }
}

/// A Tricky image next to the SSX 3 one: the plugin needs the USA disc, and
/// the name is the only cheap hint before the boot serial is read.
fn find_tricky_iso(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("iso") || x.eq_ignore_ascii_case("bin"))
                && p.file_name()
                    .map(|n| n.to_string_lossy().to_lowercase().contains("tricky"))
                    .unwrap_or(false)
        })
        .collect();
    candidates.sort();
    candidates.into_iter().next()
}

impl Paths {
    /// Extracted game textures (offline dump or `SSX3_TEX_DUMP` output).
    pub fn textures_dump(&self) -> PathBuf {
        self.textures.join("dump")
    }
    /// Installed texture packs, one folder per pack.
    pub fn textures_packs(&self) -> PathBuf {
        self.textures.join("packs")
    }
    /// Merge folder of the enabled packs; handed to the engine as
    /// `SSX3_TEX_REPLACE`.
    pub fn textures_active(&self) -> PathBuf {
        self.textures.join("active")
    }
}

/// A save file the launcher can back up or restore.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavesInfo {
    pub path: PathBuf,
    pub exists: bool,
    pub size: u64,
}

/// The last `lines` lines of a text file, reading only its end: logs grow
/// for as long as a session runs, and a status poll must stay cheap.
/// A missing file is an empty tail.
pub fn tail(path: &Path, lines: usize) -> Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    const WINDOW: u64 = 256 * 1024;
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(e) => anyhow::bail!("read {}: {e}", path.display()),
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(WINDOW);
    f.seek(SeekFrom::Start(start))
        .with_context(|| format!("read {}", path.display()))?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)
        .with_context(|| format!("read {}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let mut all: Vec<&str> = text.lines().collect();
    if start > 0 && !all.is_empty() {
        all.remove(0); // the window starts mid-line
    }
    let from = all.len().saturating_sub(lines);
    Ok(all[from..].join("\n"))
}

/// Human readable "1.4 GB" for the UI/log.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_mode_defaults_to_minimal() {
        let ui: Ui = toml::from_str("buttons = \"xbox\"").unwrap();
        assert_eq!(ui.mode, "minimal");
        assert_eq!(Ui::default().mode, "minimal");
    }

    #[test]
    fn ui_mode_rejects_unknown() {
        let mut ui = Ui::default();
        assert!(ui.set_mode("expert").is_err());
        assert_eq!(ui.mode, "minimal");
        ui.set_mode("advanced").unwrap();
        assert_eq!(ui.mode, "advanced");
    }

    #[test]
    fn resolved_fills_texture_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg_path = tmp.path().join("config.toml");
        std::env::set_var(CONFIG_ENV, &cfg_path);
        let base = tmp.path();

        let c = Config::default().resolved();

        assert_eq!(c.paths.textures, base.join("textures"));
        assert_eq!(c.paths.textures_dump(), base.join("textures").join("dump"));
        assert_eq!(
            c.paths.textures_packs(),
            base.join("textures").join("packs")
        );
        assert_eq!(
            c.paths.textures_active(),
            base.join("textures").join("active")
        );
    }

    #[test]
    fn save_replaces_the_file_and_leaves_no_temp_behind() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.toml");
        let mut c = Config::default();
        c.launch.wrapper = "gamemoderun mangohud".into();
        c.save_to(&path).unwrap();
        c.stats.sessions = 3;
        c.save_to(&path).unwrap();

        let back = Config::load_from(&path).unwrap();
        assert_eq!(back.stats.sessions, 3);
        assert_eq!(back.launch.wrapper_argv(), ["gamemoderun", "mangohud"]);
        let names: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    #[test]
    fn tail_reads_the_end_of_a_long_log() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.log");
        let body: String = (0..40_000).map(|i| format!("line {i}\n")).collect();
        std::fs::write(&path, body).unwrap();
        assert_eq!(tail(&path, 2).unwrap(), "line 39998\nline 39999");
        assert_eq!(tail(&tmp.path().join("none.log"), 5).unwrap(), "");
    }

    #[test]
    fn fields_validate_their_values() {
        let f = |kind| SettingsField {
            key: "K",
            label: "",
            help: "",
            kind,
            default: "",
            group: "",
            choice_labels: &[],
            section: "",
            requires: "",
            experimental: false,
            basic: false,
        };
        assert!(f(FieldKind::Decimal { min: 0.5, max: 2.0 }).accepts("1.2"));
        assert!(!f(FieldKind::Decimal { min: 0.5, max: 2.0 }).accepts("wide"));
        assert!(!f(FieldKind::Decimal { min: 0.5, max: 2.0 }).accepts("9"));
        assert!(f(FieldKind::Size).accepts("2560x1080"));
        assert!(!f(FieldKind::Size).accepts("2560"));
        assert!(f(FieldKind::Size).accepts(""), "empty = engine default");
        assert!(!f(FieldKind::Choice(&["", "fxaa"])).accepts("1"));
    }
}
