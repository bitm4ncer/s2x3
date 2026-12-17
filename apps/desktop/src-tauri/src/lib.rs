use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use s2x3_core::{Capabilities, Config, EngineAdapter, FieldKind, Status};
use s2x3_engines::by_id;
use serde::Serialize;
use tauri::Manager;

mod boards;
mod cards;
mod game;
mod joblog;
mod plugins;
mod setup;
mod texreplace;
mod textures;
mod tricky;

/// An error as the UI shows it: the whole context chain in one line.
pub(crate) fn err(e: impl std::fmt::Display) -> String {
    format!("{e:#}")
}

#[derive(Serialize)]
struct FieldDto {
    key: String,
    label: String,
    help: String,
    kind: String,
    group: String,
    choices: Vec<String>,
    choice_labels: Vec<String>,
    min: Option<f64>,
    max: Option<f64>,
    default: String,
    section: String,
    requires: String,
    experimental: bool,
    /// Shown in Minimal mode.
    basic: bool,
    /// "engine" (the engine's settings file) or "launcher" (s2X3's config).
    scope: String,
}

#[derive(Serialize)]
struct PresetDto {
    id: String,
    label: String,
    help: String,
    /// What the preset sets (`""` = engine default), so the UI can mark the
    /// preset the current settings match.
    values: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct StatusDto {
    state: String,
    detail: String,
}

#[derive(Serialize)]
struct CapsDto {
    platforms: Vec<String>,
    needs_disc: bool,
    plugins: bool,
    netplay: bool,
    splitscreen: bool,
    max_tick_hz: u32,
    notes: Vec<String>,
}

#[derive(Serialize)]
struct LaunchDto {
    wrapper: String,
    /// `KEY=VALUE` lines.
    env: String,
}

#[derive(Serialize)]
struct StateDto {
    version: String,
    platform: String,
    config_path: String,
    engine_id: String,
    engine_name: String,
    engine_root: String,
    iso: String,
    saves: String,
    binary: StatusDto,
    disc: StatusDto,
    notes: Vec<String>,
    capabilities: CapsDto,
    schema: Vec<FieldDto>,
    presets: Vec<PresetDto>,
    /// Other ways to start one session (the Play button's menu).
    variants: Vec<PresetDto>,
    values: BTreeMap<String, String>,
    buttons: String,
    /// "minimal" or "advanced".
    ui_mode: String,
    texreplace: String,
    texreplace_present: bool,
    log_path: String,
    launch: LaunchDto,
    game: game::GameDto,
}

pub(crate) fn load() -> anyhow::Result<(Config, Box<dyn EngineAdapter>)> {
    let mut config = Config::load()?.resolved();
    // One-time migration from the pre-pack texreplace mechanism: tried once
    // per run until it has happened.
    static TRIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !config.textures.legacy_migrated && !TRIED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        config = Config::update(|c| {
            let _ = s2x3_core::textures::migrate_legacy(c);
            Ok(c.clone())
        })?;
    }
    // An old import of only the Xbox atlases covered the launcher's own
    // Xbox pack (and kept Xbox buttons with PlayStation prompts): off, once.
    if !config.textures.xbox_import_retired {
        let mut probe = config.clone();
        if s2x3_core::textures::retire_xbox_import(&mut probe) {
            config = Config::update(|c| {
                s2x3_core::textures::retire_xbox_import(c);
                let _ = s2x3_core::textures::merge(
                    &c.paths.textures_packs(),
                    &c.paths.textures_active(),
                    &c.textures.enabled,
                    &c.textures.priority,
                );
                Ok(c.clone())
            })?;
        }
    }
    let engine = by_id(&config)?;
    Ok((config, engine))
}

fn status(s: &Status) -> StatusDto {
    match s {
        Status::Ready(detail) => StatusDto {
            state: "ready".into(),
            detail: detail.clone(),
        },
        Status::Missing(detail) => StatusDto {
            state: "missing".into(),
            detail: detail.clone(),
        },
    }
}

fn caps(c: &Capabilities) -> CapsDto {
    CapsDto {
        platforms: c.platforms.clone(),
        needs_disc: c.needs_disc,
        plugins: c.plugins,
        netplay: c.netplay,
        splitscreen: c.splitscreen,
        max_tick_hz: c.max_tick_hz,
        notes: c.notes.clone(),
    }
}

fn fields(engine: &dyn EngineAdapter) -> Vec<FieldDto> {
    engine
        .settings_schema()
        .iter()
        .map(|f| {
            let (kind, choices, min, max) = match f.kind {
                FieldKind::Bool => ("bool", vec![], None, None),
                FieldKind::Integer { min, max } => {
                    ("int", vec![], Some(min as f64), Some(max as f64))
                }
                FieldKind::Choice(c) => (
                    "choice",
                    c.iter().map(|s| s.to_string()).collect(),
                    None,
                    None,
                ),
                FieldKind::Decimal { min, max } => ("decimal", vec![], Some(min), Some(max)),
                FieldKind::Size => ("size", vec![], None, None),
                FieldKind::Text => ("text", vec![], None, None),
            };
            let choice_labels = if f.choice_labels.len() == choices.len() {
                f.choice_labels.iter().map(|s| s.to_string()).collect()
            } else {
                choices
                    .iter()
                    .map(|c| {
                        if c.is_empty() {
                            "Auto".to_string()
                        } else {
                            c.clone()
                        }
                    })
                    .collect()
            };
            FieldDto {
                key: f.key.to_string(),
                label: f.label.to_string(),
                help: f.help.to_string(),
                kind: kind.to_string(),
                group: f.group.to_string(),
                choices,
                choice_labels,
                min,
                max,
                default: f.default.to_string(),
                section: f.section.to_string(),
                requires: f.requires.to_string(),
                experimental: f.experimental,
                basic: f.basic,
                scope: "engine".into(),
            }
        })
        .collect()
}

fn preset_dtos(presets: &[s2x3_core::Preset]) -> Vec<PresetDto> {
    presets
        .iter()
        .map(|p| PresetDto {
            id: p.id.into(),
            label: p.label.into(),
            help: p.help.into(),
            values: p
                .values
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        })
        .collect()
}

fn state_dto(config: &Config, engine: &dyn EngineAdapter) -> StateDto {
    let d = engine.detect();
    let log_path = config.paths.saves.join("launcher.log");
    StateDto {
        version: env!("CARGO_PKG_VERSION").into(),
        platform: std::env::consts::OS.into(),
        config_path: s2x3_core::config_path().display().to_string(),
        engine_id: engine.id().into(),
        engine_name: engine.name().into(),
        engine_root: config.engine.root.display().to_string(),
        iso: config.paths.iso.display().to_string(),
        saves: config.paths.saves.display().to_string(),
        binary: status(&d.engine),
        disc: status(&d.disc),
        notes: d.notes,
        capabilities: caps(&engine.capabilities()),
        schema: fields(engine)
            .into_iter()
            .chain(launcher_fields(config))
            .collect(),
        presets: preset_dtos(engine.presets()),
        variants: preset_dtos(engine.launch_variants()),
        values: engine.read_settings().unwrap_or_default(),
        buttons: config.ui.buttons.clone(),
        ui_mode: config.ui.mode.clone(),
        texreplace: config.paths.texreplace.display().to_string(),
        texreplace_present: config.paths.texreplace.is_dir(),
        log_path: log_path.display().to_string(),
        launch: LaunchDto {
            wrapper: config.launch.wrapper.clone(),
            env: config
                .launch
                .env
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("\n"),
        },
        game: game::status(config),
    }
}

/// The state as it is now, after a change went through.
fn fresh_state() -> Result<StateDto, String> {
    let (config, engine) = load().map_err(err)?;
    Ok(state_dto(&config, engine.as_ref()))
}

#[tauri::command(async)]
fn state() -> Result<StateDto, String> {
    fresh_state()
}

fn validate(engine: &dyn EngineAdapter, values: &BTreeMap<String, String>) -> anyhow::Result<()> {
    for (key, value) in values {
        let Some(field) = engine.settings_schema().iter().find(|f| f.key == key) else {
            anyhow::bail!("unknown setting `{key}`");
        };
        if !field.accepts(value) {
            anyhow::bail!("invalid value `{value}` for {}", field.label);
        }
    }
    Ok(())
}

/// Store `values` on top of what is saved: the keys given change, every
/// other setting stays (the UI sends one tab at a time). An empty value
/// unsets the key.
fn apply_settings(values: &BTreeMap<String, String>) -> Result<StateDto, String> {
    let (_, engine) = load().map_err(err)?;
    validate(engine.as_ref(), values).map_err(err)?;
    engine.write_settings(values).map_err(err)?;
    Config::update(|config| {
        for (key, value) in values {
            if value.is_empty() {
                config.settings.remove(key);
            } else {
                config.settings.insert(key.clone(), value.clone());
            }
        }
        Ok(())
    })
    .map_err(err)?;
    fresh_state()
}

#[tauri::command(async)]
fn save_settings(values: BTreeMap<String, String>) -> Result<StateDto, String> {
    apply_settings(&values)
}

#[tauri::command(async)]
fn apply_preset(id: String) -> Result<StateDto, String> {
    let (_, engine) = load().map_err(err)?;
    let preset = engine
        .presets()
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("unknown preset `{id}`"))?;
    let values = preset
        .values
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    apply_settings(&values)
}

#[tauri::command(async)]
fn set_paths(engine_root: String, iso: String, saves: String) -> Result<StateDto, String> {
    let root = PathBuf::from(&engine_root);
    if !root.is_dir() {
        return Err(format!("engine folder not found: {}", root.display()));
    }
    let iso_path = PathBuf::from(&iso);
    if !iso_path.is_file() {
        return Err(format!("disc image not found: {}", iso_path.display()));
    }
    let saves_path = PathBuf::from(&saves);
    std::fs::create_dir_all(&saves_path)
        .map_err(|e| format!("cannot create {}: {e}", saves_path.display()))?;
    Config::update(|config| {
        config.engine.root = root;
        config.paths.iso = iso_path;
        config.paths.saves = saves_path;
        Ok(())
    })
    .map_err(err)?;
    fresh_state()
}

#[tauri::command(async)]
fn set_buttons(value: String) -> Result<StateDto, String> {
    if !matches!(value.as_str(), "ps2" | "xbox") {
        return Err("button set must be ps2 or xbox".into());
    }
    Config::update(|config| {
        // Re-picking Xbox prompts allows the xbox-buttons pack to be
        // generated again (the latch exists so a deliberate removal is not
        // undone).
        if value == "xbox" {
            config.textures.generated_xbox = false;
        }
        config.ui.buttons = value;
        Ok(())
    })
    .map_err(err)?;
    fresh_state()
}

/// The launcher's own settings, in the same shape as the engine's so the UI
/// renders them alike (saved through their own commands, not the engine's
/// settings file).
fn launcher_fields(_config: &Config) -> Vec<FieldDto> {
    vec![FieldDto {
        key: "ui.buttons".into(),
        label: "Button prompts".into(),
        help: "Which buttons the game and launcher show; Xbox ones come from the texture dump."
            .into(),
        kind: "choice".into(),
        group: "controls".into(),
        choices: vec!["xbox".into(), "ps2".into()],
        choice_labels: vec!["Xbox".into(), "PlayStation".into()],
        min: None,
        max: None,
        default: "xbox".into(),
        section: String::new(),
        requires: String::new(),
        experimental: false,
        basic: true,
        scope: "launcher".into(),
    }]
}

fn apply_ui_mode(config: &mut Config, mode: &str) -> anyhow::Result<()> {
    config.ui.set_mode(mode)
}

/// Minimal or Advanced: how much the launcher shows.
#[tauri::command(async)]
fn set_ui_mode(mode: String) -> Result<StateDto, String> {
    Config::update(|config| apply_ui_mode(config, &mode)).map_err(err)?;
    fresh_state()
}

#[tauri::command(async)]
fn set_iso(iso: String) -> Result<StateDto, String> {
    let path = PathBuf::from(&iso);
    if !path.is_file() {
        return Err(format!("disc image not found: {}", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "iso" | "bin" | "img") {
        return Err("pick an .iso, .bin or .img disc image".into());
    }
    Config::update(|config| {
        config.paths.iso = path;
        Ok(())
    })
    .map_err(err)?;
    fresh_state()
}

#[tauri::command]
async fn choose_iso() -> Result<StateDto, String> {
    // Async dialog: a blocking rfd dialog in a sync command runs on the main
    // thread and the picker window does not close after picking a file.
    let picked = rfd::AsyncFileDialog::new()
        .add_filter("Disc image", &["iso", "bin", "img"])
        .pick_file()
        .await
        .ok_or_else(|| "cancelled".to_string())?;
    set_iso(picked.path().display().to_string())
}

/// Pick a folder (engine, saves) and hand its path back; the UI puts it in
/// the field and "Apply paths" stores it.
#[tauri::command]
async fn pick_folder(start: Option<String>) -> Result<String, String> {
    let mut dialog = rfd::AsyncFileDialog::new();
    if let Some(dir) = start.map(PathBuf::from).filter(|p| p.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    let picked = dialog
        .pick_folder()
        .await
        .ok_or_else(|| "cancelled".to_string())?;
    Ok(picked.path().display().to_string())
}

/// Like [`pick_folder`], for the disc image field.
#[tauri::command]
async fn pick_iso_path() -> Result<String, String> {
    let picked = rfd::AsyncFileDialog::new()
        .add_filter("Disc image", &["iso", "bin", "img"])
        .pick_file()
        .await
        .ok_or_else(|| "cancelled".to_string())?;
    Ok(picked.path().display().to_string())
}

/// Is `program` something a launch can start: a path to a file, or a name
/// found on the PATH?
fn program_exists(program: &str) -> bool {
    let path = Path::new(program);
    if path.components().count() > 1 {
        return path.is_file();
    }
    let Some(dirs) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&dirs).any(|dir| {
        dir.join(program).is_file()
            || (cfg!(windows) && dir.join(format!("{program}.exe")).is_file())
    })
}

/// `KEY=VALUE` lines → map. Blank lines and `#` comments are skipped.
fn parse_env(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("`{line}` is not KEY=VALUE"));
        };
        let key = key.trim();
        let valid = !key.is_empty()
            && !key.starts_with(|c: char| c.is_ascii_digit())
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(format!("`{key}` is not a variable name"));
        }
        out.insert(key.to_string(), value.trim().to_string());
    }
    Ok(out)
}

/// How the engine process is started: programs to run it through and extra
/// environment (keys outside the settings schema).
#[tauri::command(async)]
fn set_launch_options(wrapper: String, env: String) -> Result<StateDto, String> {
    let wrapper = wrapper.split_whitespace().collect::<Vec<_>>().join(" ");
    // Every word that is not an option should be a program: catch the typo
    // here instead of at the next launch.
    if let Some(program) = wrapper.split_whitespace().next() {
        if !program_exists(program) {
            return Err(format!("`{program}` was not found on this PC"));
        }
    }
    let env = parse_env(&env)?;
    Config::update(|config| {
        config.launch.wrapper = wrapper;
        config.launch.env = env;
        Ok(())
    })
    .map_err(err)?;
    fresh_state()
}

#[tauri::command(async)]
fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only http and https links".into());
    }
    #[cfg(target_os = "linux")]
    let mut cmd = std::process::Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        c
    };
    cmd.arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("open browser: {e}"))
}

pub(crate) fn open_in_file_manager(dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("open {}: {e}", dir.display()))
}

/// Open the folder with the logs, the settings file and the memory cards.
#[tauri::command(async)]
fn open_saves_folder() -> Result<(), String> {
    let (config, _) = load().map_err(err)?;
    std::fs::create_dir_all(&config.paths.saves)
        .map_err(|e| format!("create {}: {e}", config.paths.saves.display()))?;
    open_in_file_manager(&config.paths.saves)
}

#[tauri::command(async)]
fn saves_info() -> Result<s2x3_core::SavesInfo, String> {
    let (_config, engine) = load().map_err(err)?;
    engine.saves_info().map_err(err)
}

#[tauri::command]
async fn export_saves(dest: Option<String>) -> Result<String, String> {
    let path = match dest {
        Some(p) => PathBuf::from(p),
        None => rfd::AsyncFileDialog::new()
            .set_file_name("ssx3-mc0.ps2")
            .save_file()
            .await
            .ok_or_else(|| "cancelled".to_string())?
            .path()
            .to_path_buf(),
    };
    let (_config, engine) = load().map_err(err)?;
    let out = engine.export_saves(&path).map_err(err)?;
    Ok(out.display().to_string())
}

#[tauri::command]
async fn import_saves(src: Option<String>) -> Result<String, String> {
    let path = match src {
        Some(p) => PathBuf::from(p),
        None => rfd::AsyncFileDialog::new()
            .add_filter("PS2 memory card", &["ps2", "bin", "img"])
            .pick_file()
            .await
            .ok_or_else(|| "cancelled".to_string())?
            .path()
            .to_path_buf(),
    };
    let (_config, engine) = load().map_err(err)?;
    let dst = engine.import_saves(&path).map_err(err)?;
    Ok(dst.display().to_string())
}

/// The end of the engine log; `previous` reads the session before.
#[tauri::command(async)]
fn log_tail(lines: usize, previous: Option<bool>) -> Result<String, String> {
    let (config, _) = load().map_err(err)?;
    let name = if previous.unwrap_or(false) {
        "launcher.prev.log"
    } else {
        "launcher.log"
    };
    s2x3_core::tail(&config.paths.saves.join(name), lines.clamp(1, 2000)).map_err(err)
}

/// Everything a bug report needs, as text for the clipboard: versions,
/// paths, settings, how the last session ended and the end of its log.
#[tauri::command(async)]
fn diagnostics() -> Result<String, String> {
    use std::fmt::Write;
    let (config, engine) = load().map_err(err)?;
    let d = engine.detect();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "s2X3 {} ({} {})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(out, "engine: {} ({})", engine.name(), engine.id());
    let commit = std::process::Command::new("git")
        .arg("-C")
        .arg(&config.engine.root)
        .args(["log", "-1", "--format=%h %s"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "engine commit: {}",
        if commit.is_empty() {
            "unknown"
        } else {
            &commit
        }
    );
    let line = |s: &Status| match s {
        Status::Ready(detail) => format!("ready - {detail}"),
        Status::Missing(detail) => format!("MISSING - {detail}"),
    };
    let _ = writeln!(out, "engine binary: {}", line(&d.engine));
    let _ = writeln!(out, "disc: {}", line(&d.disc));
    let _ = writeln!(out, "config: {}", s2x3_core::config_path().display());
    let _ = writeln!(out, "saves: {}", config.paths.saves.display());
    let _ = writeln!(
        out,
        "memory card: {}",
        config.paths.active_memcard().display()
    );
    let _ = writeln!(out, "button prompts: {}", config.ui.buttons);
    let packs: Vec<&str> = config
        .textures
        .enabled
        .iter()
        .filter(|(_, on)| **on)
        .map(|(id, _)| id.as_str())
        .collect();
    let _ = writeln!(
        out,
        "texture packs on: {}",
        if packs.is_empty() {
            "none".into()
        } else {
            packs.join(", ")
        }
    );
    let _ = writeln!(
        out,
        "tricky courses: {}",
        if config.tricky.enabled { "on" } else { "off" }
    );
    if !config.launch.wrapper.is_empty() {
        let _ = writeln!(out, "started through: {}", config.launch.wrapper);
    }
    for key in config.launch.env.keys() {
        // Names only: a value can be a path with the user's name in it.
        let _ = writeln!(out, "extra env: {key}");
    }
    let _ = writeln!(out, "\nsettings:");
    let values = engine.read_settings().unwrap_or_default();
    if values.is_empty() {
        let _ = writeln!(out, "  (engine defaults)");
    }
    for (k, v) in &values {
        let _ = writeln!(out, "  {k}={v}");
    }
    let game = game::status(&config);
    if let Some(exit) = &game.last_exit {
        let _ = writeln!(
            out,
            "\nlast session: {} after {} s{}",
            match exit.code {
                Some(c) => format!("exit code {c}"),
                None => "ended by a signal".into(),
            },
            exit.seconds,
            if exit.stopped {
                " (stopped from the launcher)"
            } else {
                ""
            }
        );
    }
    let log = s2x3_core::tail(&config.paths.saves.join("launcher.log"), 60).unwrap_or_default();
    let _ = writeln!(
        out,
        "\nengine log (last lines):\n{}",
        if log.is_empty() { "(empty)" } else { &log }
    );
    Ok(out)
}

/// End a background job and everything it started.
#[tauri::command(async)]
fn job_cancel(kind: String) -> Result<bool, String> {
    let known = [
        setup::JOB,
        tricky::JOB,
        s2x3_core::textures::JOB_EXTRACT,
        s2x3_core::textures::JOB_UPSCALE,
    ];
    if !known.contains(&kind.as_str()) {
        return Err(format!("unknown job `{kind}`"));
    }
    Ok(s2x3_core::proc::cancel(&kind))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // `--play`: straight into the game, no window (shortcuts, game
    // libraries, Steam). The launcher's bookkeeping still happens.
    if std::env::args().skip(1).any(|a| a == "--play") {
        std::process::exit(game::play_and_wait());
    }
    tauri::Builder::default()
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_icon(tauri::include_image!("icons/icon.png"));
            }
            // The plugins this launcher was built with, into the engine.
            if let Ok((config, _)) = load() {
                plugins::ensure_in_background(config.engine.root);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            state,
            save_settings,
            apply_preset,
            set_paths,
            set_iso,
            choose_iso,
            pick_folder,
            pick_iso_path,
            set_buttons,
            set_ui_mode,
            set_launch_options,
            open_url,
            open_saves_folder,
            saves_info,
            export_saves,
            import_saves,
            log_tail,
            diagnostics,
            job_cancel,
            game::launch,
            game::game_status,
            game::game_stop,
            setup::preflight,
            setup::bootstrap_engine,
            setup::install,
            setup::update_engine,
            setup::rollback_engine,
            setup::check_engine_update,
            setup::check_launcher_update,
            setup::build_status,
            plugins::plugins_install,
            cards::save_profiles,
            cards::card_new,
            cards::card_duplicate,
            cards::card_rename,
            cards::card_delete,
            cards::card_activate,
            cards::card_activate_default,
            cards::card_export,
            cards::card_import_file,
            cards::card_hash,
            cards::card_hash_copy,
            cards::card_import,
            cards::card_backups,
            cards::card_restore,
            textures::textures_list,
            textures::textures_status,
            textures::textures_dump_stale,
            textures::textures_import,
            textures::textures_pick_import,
            textures::textures_pick_import_folder,
            textures::textures_remove,
            textures::textures_toggle,
            textures::textures_move,
            textures::textures_extract,
            textures::textures_upscale,
            textures::textures_open_folder,
            boards::boards_state,
            boards::boards_create,
            boards::boards_save,
            boards::boards_load,
            boards::boards_put_asset,
            boards::boards_asset,
            boards::boards_delete,
            boards::boards_restore,
            boards::boards_duplicate,
            boards::boards_apply,
            boards::boards_build,
            boards::boards_set_enabled,
            boards::boards_stock,
            boards::boards_stock_list,
            boards::boards_models,
            boards::boards_preview,
            tricky::tricky_state,
            tricky::tricky_install,
            tricky::tricky_prepare,
            tricky::tricky_music_prepare,
            tricky::tricky_build,
            tricky::tricky_set_enabled,
            tricky::tricky_set_music,
            tricky::tricky_set_music_on,
            tricky::tricky_set_hud,
            tricky::tricky_hud_prepare,
            tricky::tricky_set_menu,
            tricky::tricky_menu_prepare,
            tricky::tricky_menu_graphics,
            tricky::tricky_set_iso,
            tricky::tricky_choose_iso
        ])
        .build(tauri::generate_context!())
        .expect("error while running S2X3")
        .run(|_app, event| {
            // Jobs are the launcher's children: none may outlive it as an
            // orphan (an upscale nobody collects, a build nobody watches).
            // The game is not a job and keeps running.
            if let tauri::RunEvent::Exit = event {
                s2x3_core::proc::kill_all();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_carry_their_values() {
        let presets = [s2x3_core::Preset {
            id: "fast",
            label: "Fast",
            help: "Quick.",
            values: &[("SSX3_AA", "off"), ("SSX3_AO", "off")],
        }];
        let dto = preset_dtos(&presets);
        assert_eq!(
            dto[0].values.get("SSX3_AA").map(String::as_str),
            Some("off")
        );
        assert_eq!(dto[0].values.len(), 2);
    }

    #[test]
    fn launcher_fields_hold_button_prompts() {
        let f = launcher_fields(&Config::default());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].key, "ui.buttons");
        assert_eq!(f[0].scope, "launcher");
        assert_eq!(f[0].group, "controls");
        assert_eq!(f[0].choices, ["xbox", "ps2"]);
        assert!(f[0].basic);
    }

    #[test]
    fn set_ui_mode_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.toml");
        let mut c = Config::default();
        apply_ui_mode(&mut c, "advanced").unwrap();
        c.save_to(&path).unwrap();
        assert_eq!(Config::load_from(&path).unwrap().ui.mode, "advanced");
        assert!(apply_ui_mode(&mut c, "x").is_err());
        assert_eq!(c.ui.mode, "advanced");
    }

    #[test]
    fn env_lines_parse_and_reject_typos() {
        let env = parse_env("MANGOHUD=1\n# comment\n\n WINEDEBUG = -all \n").unwrap();
        assert_eq!(env.get("MANGOHUD").map(String::as_str), Some("1"));
        assert_eq!(env.get("WINEDEBUG").map(String::as_str), Some("-all"));
        assert!(parse_env("JUSTAWORD").is_err());
        assert!(parse_env("1X=2").is_err());
        assert!(parse_env("A B=2").is_err());
        assert!(parse_env("").unwrap().is_empty());
    }

    #[test]
    fn programs_are_found_by_name_or_path() {
        #[cfg(unix)]
        {
            assert!(program_exists("sh"));
            assert!(program_exists("/bin/sh"));
        }
        assert!(!program_exists("s2x3-no-such-program"));
        assert!(!program_exists("/no/such/dir/program"));
    }
}
