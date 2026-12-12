use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

/// `CREATE_NO_WINDOW`: keeps helper processes (powershell, git, cmd) from
/// flashing a console window when the launcher runs as a GUI app.
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

use s2x3_core::{Capabilities, Config, EngineAdapter, FieldKind, LaunchConfig, Status};
use s2x3_engines::{by_id, SETUP_AND_BUILD};
use serde::Serialize;
use tauri::Manager;

#[derive(Serialize)]
struct FieldDto {
    key: String,
    label: String,
    help: String,
    kind: String,
    choices: Vec<String>,
    choice_labels: Vec<String>,
    min: Option<i64>,
    max: Option<i64>,
    default: String,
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
struct StateDto {
    version: String,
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
    values: BTreeMap<String, String>,
    buttons: String,
    texreplace: String,
    texreplace_present: bool,
    log_path: String,
}

pub(crate) fn load() -> anyhow::Result<(Config, Box<dyn EngineAdapter>)> {
    let mut config = Config::load()?.resolved();
    // One-time migration from the pre-pack texreplace mechanism; saves when
    // it changed something.
    if s2x3_core::textures::migrate_legacy(&mut config).unwrap_or(false) {
        let _ = config.save();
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
                FieldKind::Bool => ("bool".to_string(), vec![], None, None),
                FieldKind::Integer { min, max } => {
                    ("int".to_string(), vec![], Some(min), Some(max))
                }
                FieldKind::Choice(c) => (
                    "choice".to_string(),
                    c.iter().map(|s| s.to_string()).collect(),
                    None,
                    None,
                ),
                FieldKind::Text => ("text".to_string(), vec![], None, None),
            };
            let labels: Option<&[&str]> = match f.key {
                "SSX3_STICK_TRICKS" => Some(&["Cross Pad (default)", "Left Stick", "Right Stick"]),
                "SSX3_RESOLUTION" => Some(&["100%", "75%", "50%"]),
                "SSX3_LOD_BIAS" => Some(&["Soft", "Standard", "Sharp", "Sharper"]),
                "SSX3_CATCHUP" => Some(&["On", "Off"]),
                "SSX3_RENDER" => Some(&["Native (wgpu)", "Emulated GS"]),
                "SSX3_SND" => Some(&["Native mixer", "Emulated IOP"]),
                "SSX3_IOP_SIO2" => Some(&["Native", "Emulated IOP"]),
                "SSX3_NATIVE_FILES" => Some(&["Native", "Emulated CD"]),
                _ => None,
            };
            let choice_labels = labels
                .map(|l| l.iter().map(|s| s.to_string()).collect())
                .unwrap_or_else(|| {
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
                });
            FieldDto {
                key: f.key.to_string(),
                label: f.label.to_string(),
                help: f.help.to_string(),
                kind,
                choices,
                choice_labels,
                min,
                max,
                default: f.default.to_string(),
            }
        })
        .collect()
}

fn state_dto(config: &Config, engine: &dyn EngineAdapter) -> StateDto {
    let d = engine.detect();
    let log_path = config.paths.saves.join("launcher.log");
    StateDto {
        version: env!("CARGO_PKG_VERSION").into(),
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
        schema: fields(engine),
        values: engine.read_settings().unwrap_or_default(),
        buttons: config.ui.buttons.clone(),
        texreplace: config.paths.texreplace.display().to_string(),
        texreplace_present: config.paths.texreplace.is_dir(),
        log_path: log_path.display().to_string(),
    }
}

#[tauri::command]
fn state() -> Result<StateDto, String> {
    let (config, engine) = load().map_err(|e| format!("{e:#}"))?;
    Ok(state_dto(&config, engine.as_ref()))
}

fn validate(engine: &dyn EngineAdapter, values: &BTreeMap<String, String>) -> anyhow::Result<()> {
    for (key, value) in values {
        let Some(field) = engine.settings_schema().iter().find(|f| f.key == key) else {
            anyhow::bail!("unknown setting `{key}`");
        };
        let ok = match field.kind {
            FieldKind::Bool => matches!(value.as_str(), "0" | "1" | ""),
            FieldKind::Integer { min, max } => value
                .parse::<i64>()
                .map(|v| v >= min && v <= max)
                .unwrap_or(false),
            FieldKind::Choice(choices) => choices.contains(&value.as_str()),
            FieldKind::Text => true,
        };
        if !ok {
            anyhow::bail!("invalid value `{value}` for {key}");
        }
    }
    Ok(())
}

#[tauri::command]
fn save_settings(values: BTreeMap<String, String>) -> Result<StateDto, String> {
    let (mut config, engine) = load().map_err(|e| format!("{e:#}"))?;
    validate(engine.as_ref(), &values).map_err(|e| format!("{e:#}"))?;
    engine
        .write_settings(&values)
        .map_err(|e| format!("{e:#}"))?;
    config.settings = values;
    config.save().map_err(|e| format!("{e:#}"))?;
    Ok(state_dto(&config, engine.as_ref()))
}

#[tauri::command]
fn set_paths(engine_root: String, iso: String, saves: String) -> Result<StateDto, String> {
    let (mut config, _) = load().map_err(|e| format!("{e:#}"))?;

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

    config.engine.root = root;
    config.paths.iso = iso_path;
    config.paths.saves = saves_path;
    config.save().map_err(|e| format!("{e:#}"))?;
    let (config, engine) = load().map_err(|e| format!("{e:#}"))?;
    Ok(state_dto(&config, engine.as_ref()))
}

const ENGINE_URL: &str = "https://github.com/andersfischernielsen/ssx3-decomp.git";

/// The default config leaves `engine.root` empty, and `Command::current_dir("")`
/// fails on Windows with os error 123 ("volume label syntax is incorrect").
/// Resolve an empty root to a real folder next to the config and persist it.
fn ensure_engine_root(config: &mut Config) -> Result<PathBuf, String> {
    if !config.engine.root.as_os_str().is_empty() {
        return Ok(config.engine.root.clone());
    }
    let root = s2x3_core::config_path()
        .parent()
        .map(|p| p.join("engine"))
        .unwrap_or_else(|| PathBuf::from("engine"));
    std::fs::create_dir_all(&root).map_err(|e| format!("create {}: {e}", root.display()))?;
    config.engine.root = root.clone();
    config.save().map_err(|e| format!("{e:#}"))?;
    Ok(root)
}

#[tauri::command]
fn set_buttons(value: String) -> Result<StateDto, String> {
    if !matches!(value.as_str(), "ps2" | "xbox") {
        return Err("button set must be ps2 or xbox".into());
    }
    let (mut config, _) = load().map_err(|e| format!("{e:#}"))?;
    config.ui.buttons = value;
    // Re-picking Xbox prompts allows the xbox-buttons pack to be generated
    // again (the latch exists so a deliberate removal is not undone).
    if config.ui.buttons == "xbox" {
        config.textures.generated_xbox = false;
    }
    config.save().map_err(|e| format!("{e:#}"))?;
    let (config, engine) = load().map_err(|e| format!("{e:#}"))?;
    Ok(state_dto(&config, engine.as_ref()))
}

#[tauri::command]
fn set_iso(iso: String) -> Result<StateDto, String> {
    let (mut config, _engine) = load().map_err(|e| format!("{e:#}"))?;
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
    config.paths.iso = path;
    config.save().map_err(|e| format!("{e:#}"))?;
    let (config, engine) = load().map_err(|e| format!("{e:#}"))?;
    Ok(state_dto(&config, engine.as_ref()))
}

#[tauri::command]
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
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c.creation_flags(CREATE_NO_WINDOW);
        c
    };
    cmd.arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("open browser: {e}"))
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

#[tauri::command]
fn set_engine_root(root: String) -> Result<StateDto, String> {
    let (mut config, _engine) = load().map_err(|e| format!("{e:#}"))?;
    let path = PathBuf::from(&root);
    if !path.is_dir() {
        return Err(format!("folder not found: {}", path.display()));
    }
    config.engine.root = path;
    config.save().map_err(|e| format!("{e:#}"))?;
    let (config, engine) = load().map_err(|e| format!("{e:#}"))?;
    Ok(state_dto(&config, engine.as_ref()))
}

fn shell_command(command: &str) -> std::process::Command {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            command,
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut cmd = std::process::Command::new("bash");
        cmd.args(["-lc", command]);
        cmd
    }
}

fn spawn_build(root: &Path, iso: &Path, command: &str) -> Result<u32, String> {
    std::fs::create_dir_all(root).map_err(|e| format!("create {}: {e}", root.display()))?;
    let log = s2x3_core::Config::load()
        .map_err(|e| format!("{e:#}"))?
        .resolved()
        .paths
        .saves
        .join("install.log");
    if let Some(dir) = log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let out = std::fs::File::create(&log).map_err(|e| format!("create {}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| format!("{e}"))?;
    let mut child = shell_command(command)
        .current_dir(root)
        .env("SSX3_ISO", iso)
        .stdout(out)
        .stderr(err)
        .spawn()
        .map_err(|e| format!("start build: {e}"))?;
    let pid = child.id();
    // Track the child so the UI can poll whether the install is still running.
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ok = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (flag, success) = (done.clone(), ok.clone());
    std::thread::spawn(move || {
        let good = child.wait().map(|s| s.success()).unwrap_or(false);
        success.store(good, std::sync::atomic::Ordering::SeqCst);
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    *BUILD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((pid, done, ok));
    Ok(pid)
}

type Flag = std::sync::Arc<std::sync::atomic::AtomicBool>;

/// Latest spawned install/build: (pid, done flag, exit-ok flag). One build
/// at a time.
static BUILD: std::sync::Mutex<Option<(u32, Flag, Flag)>> = std::sync::Mutex::new(None);

/// Did the latest finished install/build exit cleanly? False while it runs
/// and when none was started.
#[tauri::command]
fn build_ok() -> Result<bool, String> {
    let guard = BUILD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Ok(match guard.as_ref() {
        Some((_, done, ok)) => {
            done.load(std::sync::atomic::Ordering::SeqCst)
                && ok.load(std::sync::atomic::Ordering::SeqCst)
        }
        None => false,
    })
}

#[tauri::command]
fn build_running() -> Result<bool, String> {
    let guard = BUILD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Ok(match guard.as_ref() {
        Some((_, done, _)) => !done.load(std::sync::atomic::Ordering::SeqCst),
        None => false,
    })
}

#[tauri::command]
fn bootstrap_engine() -> Result<u32, String> {
    let (mut config, _) = load().map_err(|e| format!("{e:#}"))?;
    let root = ensure_engine_root(&mut config)?;
    let iso = config.paths.iso.clone();
    // An empty folder gets the clone; an existing checkout is only rebuilt.
    #[cfg(target_os = "windows")]
    let cmd = format!(
        "if (-not (Test-Path 'Cargo.toml')) {{ git clone --depth 1 {ENGINE_URL} . }}\nif ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}\n{SETUP_AND_BUILD}"
    );
    #[cfg(not(target_os = "windows"))]
    let cmd = format!(
        "set -e; if [ ! -f Cargo.toml ]; then git clone --depth 1 {ENGINE_URL} .; fi; {SETUP_AND_BUILD}"
    );
    spawn_build(&root, &iso, &cmd)
}

#[tauri::command]
fn update_engine() -> Result<u32, String> {
    let (mut config, _) = load().map_err(|e| format!("{e:#}"))?;
    let root = ensure_engine_root(&mut config)?;
    let iso = config.paths.iso.clone();
    // Fast-forward only: a checkout with local commits or edits that do not
    // sit on top of upstream stops here with git's message in the log.
    #[cfg(target_os = "windows")]
    let command = format!(
        "git pull --ff-only origin HEAD\nif ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}\n{SETUP_AND_BUILD}"
    );
    #[cfg(not(target_os = "windows"))]
    let command = format!("set -e; git pull --ff-only origin HEAD; {SETUP_AND_BUILD}");
    spawn_build(&root, &iso, &command)
}

#[derive(Serialize)]
struct UpdateDto {
    /// The folder is a git checkout (otherwise there is nothing to update).
    checkout: bool,
    available: bool,
    local: String,
    remote: String,
    /// Upstream commits the checkout lacks; 0 when unknown or up to date.
    behind: u32,
    detail: String,
}

/// `git -C <root> <args>`, without a console window on Windows.
fn git(root: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut c = std::process::Command::new("git");
    #[cfg(target_os = "windows")]
    c.creation_flags(CREATE_NO_WINDOW);
    c.arg("-C").arg(root).args(args).output()
}

fn git_text(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = git(root, args).map_err(|e| format!("git: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Compare the checkout with the engine repository's default branch. A
/// checkout that already contains the remote head (a local branch on top of
/// upstream) counts as up to date.
#[tauri::command(async)]
fn check_engine_update() -> Result<UpdateDto, String> {
    let (config, _) = load().map_err(|e| format!("{e:#}"))?;
    let root = config.engine.root;
    let mut dto = UpdateDto {
        checkout: root.join(".git").exists(),
        available: false,
        local: String::new(),
        remote: String::new(),
        behind: 0,
        detail: "not a git checkout".into(),
    };
    if !dto.checkout {
        return Ok(dto);
    }
    let local = git_text(&root, &["rev-parse", "HEAD"])?;
    dto.local = local.chars().take(8).collect();
    let remote = git_text(&root, &["ls-remote", "origin", "HEAD"])?
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    if remote.is_empty() {
        dto.detail = "cannot reach the repository".into();
        return Ok(dto);
    }
    dto.remote = remote.chars().take(8).collect();
    if remote != local {
        // Bring the remote head in so the two can be compared locally.
        let _ = git(&root, &["fetch", "--quiet", "origin", "HEAD"]);
        let contained = git(&root, &["merge-base", "--is-ancestor", &remote, "HEAD"])
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !contained {
            dto.available = true;
            dto.behind = git_text(&root, &["rev-list", "--count", &format!("HEAD..{remote}")])
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
        }
    }
    dto.detail = match (dto.available, dto.behind) {
        (false, _) => "up to date".into(),
        (true, 0) => "a newer engine commit is available".into(),
        (true, 1) => "1 commit behind".into(),
        (true, n) => format!("{n} commits behind"),
    };
    Ok(dto)
}

#[tauri::command]
fn install_log_tail(lines: usize) -> Result<String, String> {
    let (config, _) = load().map_err(|e| format!("{e:#}"))?;
    let path = config.paths.saves.join("install.log");
    read_tail(&path, lines.clamp(1, 2000)).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn saves_info() -> Result<s2x3_core::SavesInfo, String> {
    let (_config, engine) = load().map_err(|e| format!("{e:#}"))?;
    engine.saves_info().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn export_saves(dest: Option<String>) -> Result<String, String> {
    let path = match dest {
        Some(p) => std::path::PathBuf::from(p),
        None => rfd::AsyncFileDialog::new()
            .set_file_name("ssx3-mc0.ps2")
            .save_file()
            .await
            .ok_or_else(|| "cancelled".to_string())?
            .path()
            .to_path_buf(),
    };
    let (_config, engine) = load().map_err(|e| format!("{e:#}"))?;
    let out = engine.export_saves(&path).map_err(|e| format!("{e:#}"))?;
    Ok(out.display().to_string())
}

#[tauri::command]
async fn import_saves(src: Option<String>) -> Result<String, String> {
    let path = match src {
        Some(p) => std::path::PathBuf::from(p),
        None => rfd::AsyncFileDialog::new()
            .add_filter("PS2 memory card", &["ps2", "bin", "img"])
            .pick_file()
            .await
            .ok_or_else(|| "cancelled".to_string())?
            .path()
            .to_path_buf(),
    };
    let dst = engine_import(&path).map_err(|e| format!("{e:#}"))?;
    Ok(dst.display().to_string())
}

fn engine_import(path: &Path) -> anyhow::Result<PathBuf> {
    let (_config, engine) = load()?;
    engine.import_saves(path)
}

#[tauri::command]
fn launch(overrides: Option<BTreeMap<String, String>>) -> Result<u32, String> {
    let (mut config, engine) = load().map_err(|e| format!("{e:#}"))?;
    let log = config.paths.saves.join("launcher.log");

    // Xbox prompts: everything happens in the background. If the prompt
    // atlases are not patched yet, this run doubles as the texture dump and
    // the pack is generated when the game quits. If the dump already has the
    // atlases, the pack is generated right now. The dump lives under
    // paths.textures (launcher data — never inside the engine checkout).
    let mut extra_env = BTreeMap::new();
    let dump_dir = config.paths.textures_dump();
    let out_dir = config
        .paths
        .textures_packs()
        .join("xbox-buttons")
        .join("textures");
    let needs_patch = config.ui.buttons == "xbox" && !texreplace::complete(&dump_dir, &out_dir);
    let dumped = needs_patch && texreplace::dumped(&dump_dir);
    let run_dump = needs_patch && !texreplace::dumped(&dump_dir);
    if dumped {
        if let Err(e) = textures::generate_xbox_pack(&mut config) {
            eprintln!("texreplace patch failed: {e:#}");
        }
    } else if run_dump {
        extra_env.insert("SSX3_TEX_DUMP".into(), dump_dir.display().to_string());
    }

    let mut child = engine
        .launch(&LaunchConfig {
            overrides: overrides.unwrap_or_default(),
            extra_env,
            extra_args: vec![],
            log: Some(log),
        })
        .map_err(|e| format!("{e:#}"))?;
    let pid = child.id();
    std::thread::spawn(move || {
        let _ = child.wait();
        // After the game quits: if this run wrote the dump, generate the
        // pack automatically so the next start shows Xbox glyphs.
        if run_dump {
            if let Err(e) = textures::generate_xbox_pack(&mut config) {
                eprintln!("texreplace patch failed: {e:#}");
            }
        }
    });
    Ok(pid)
}

#[tauri::command]
fn install() -> Result<u32, String> {
    let (_config, engine) = load().map_err(|e| format!("{e:#}"))?;
    let mut child = engine.install().map_err(|e| format!("{e:#}"))?;
    let pid = child.id();
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(pid)
}

#[tauri::command]
fn log_tail(lines: usize) -> Result<String, String> {
    let (config, _) = load().map_err(|e| format!("{e:#}"))?;
    let path = config.paths.saves.join("launcher.log");
    read_tail(&path, lines.clamp(1, 2000)).map_err(|e| format!("{e:#}"))
}

fn read_tail(path: &Path, lines: usize) -> anyhow::Result<String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(e) => anyhow::bail!("read {}: {e}", path.display()),
    };
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    Ok(all[start..].join("\n"))
}

mod cards;
mod texreplace;
mod textures;
mod tricky;
pub use cards::{
    card_activate, card_activate_default, card_delete, card_duplicate, card_export, card_hash,
    card_hash_copy, card_import, card_import_file, card_new, card_rename, save_profiles,
};
pub use textures::{
    textures_dump_stale, textures_extract, textures_import, textures_list, textures_open_folder,
    textures_pick_import, textures_pick_import_folder, textures_remove, textures_status,
    textures_toggle, textures_upscale,
};
pub use tricky::{
    tricky_build, tricky_choose_iso, tricky_install, tricky_prepare, tricky_set_enabled,
    tricky_set_iso, tricky_state,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_icon(tauri::include_image!("icons/icon.png"));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            state,
            save_settings,
            set_paths,
            set_iso,
            choose_iso,
            set_buttons,
            open_url,
            set_engine_root,
            bootstrap_engine,
            update_engine,
            check_engine_update,
            build_running,
            build_ok,
            install_log_tail,
            saves_info,
            export_saves,
            import_saves,
            install,
            launch,
            log_tail,
            save_profiles,
            card_new,
            card_duplicate,
            card_rename,
            card_delete,
            card_activate,
            card_activate_default,
            card_export,
            card_import_file,
            card_hash,
            card_hash_copy,
            card_import,
            textures_list,
            textures_status,
            textures_dump_stale,
            textures_import,
            textures_pick_import,
            textures_pick_import_folder,
            textures_remove,
            textures_toggle,
            textures_extract,
            textures_upscale,
            textures_open_folder,
            tricky_state,
            tricky_install,
            tricky_prepare,
            tricky_build,
            tricky_set_enabled,
            tricky_set_iso,
            tricky_choose_iso
        ])
        .run(tauri::generate_context!())
        .expect("error while running S2X3");
}
