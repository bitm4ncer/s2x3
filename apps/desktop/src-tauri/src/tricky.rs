//! The Tricky tab: install the plugin, pick its disc, prepare its courses,
//! build the front end with its code, and switch the courses on or off.
//!
//! Code plugins must live in the engine checkout (`plugins/<id>`): their
//! `Cargo.toml` reaches the engine's crates with `../../crates/...`. The
//! launcher therefore installs into `<engine>/plugins/tricky` and never sets
//! `SSX3_PLUGIN_DIR` (the engine already searches that folder).

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

use s2x3_core::Config;

use crate::err;
use crate::joblog::{build_progress, log_tail, ProgressDto};

/// The Tricky job in the process registry.
pub const JOB: &str = "tricky";

/// The upstream plugin repository and the commit the launcher pins. Code
/// only: the courses themselves are made from the player's disc.
pub const TRICKY_REPO: &str = "https://github.com/npiriou/ssx3-decomp-more";
pub const TRICKY_PIN: &str = "dd61933e414d5ff22b6f1e6f8926a08dd1c272f1";

#[derive(Debug, Clone, Serialize)]
pub struct TrickyDto {
    pub installed: bool,
    pub plugin_dir: String,
    pub engine_root: String,
    pub iso: String,
    pub serial: String,
    pub iso_ok: bool,
    /// Why the chosen image cannot be used yet; empty when it is fine.
    pub iso_note: String,
    pub enabled: bool,
    pub prepared: bool,
    pub custom_built: bool,
    pub peak: String,
    pub events: usize,
    pub busy: bool,
    /// How far a running course import or front end build is; `None` while
    /// a job has not reported countable steps.
    pub progress: Option<ProgressDto>,
    pub log: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrickyState {
    pub tricky: TrickyDto,
    /// True when the engine binary itself exists.
    pub engine_ready: bool,
}

fn plugin_dir(config: &Config) -> PathBuf {
    config.engine.root.join("plugins/tricky")
}

/// The engine's per-user cache folder (`%LOCALAPPDATA%\SSX3` and friends).
fn cache_root() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("SSX3"));
    #[cfg(target_os = "macos")]
    return std::env::var_os("HOME").map(|d| PathBuf::from(d).join("Library/Caches/SSX3"));
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    return std::env::var_os("XDG_CACHE_HOME")
        .map(|d| PathBuf::from(d).join("ssx3"))
        .or_else(|| std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".cache/ssx3")));
}

fn engine_binary(config: &Config) -> PathBuf {
    s2x3_core::textures::engine_binary(config)
}

fn custom_binary(config: &Config) -> PathBuf {
    config
        .engine
        .root
        .join("target/game")
        .join(format!("ssx3-custom{}", std::env::consts::EXE_SUFFIX))
}

/// Read the peak name and the event count from `plugin.toml` without pulling
/// a TOML parser into this crate: the manifest's shape is fixed and known.
fn manifest_summary(text: &str) -> (String, usize) {
    let mut peak = String::new();
    let mut in_peak = false;
    let mut events = 0;
    for line in text.lines() {
        let line = line.trim();
        if line == "[[peak]]" {
            in_peak = true;
        } else if line.starts_with("[[") {
            in_peak = false;
        }
        if line.starts_with("[[event]]") {
            events += 1;
        }
        if in_peak {
            if let Some(v) = line.strip_prefix("name = ") {
                peak = v.trim().trim_matches('"').to_string();
            }
        }
    }
    (peak, events)
}

/// Read a course import's progress from its log. The importer prints one
/// `Importing <course> / <mode>` line as it starts each of the manifest's
/// events and `Prepared N course/mode archives` after the last one. Returns
/// `None` when the log belongs to another job (install, build).
fn prepare_progress(log: &str, events: usize) -> Option<ProgressDto> {
    if !log
        .lines()
        .any(|l| l.starts_with("plugin tricky: preparing"))
    {
        return None;
    }
    let started: Vec<&str> = log
        .lines()
        .filter_map(|l| l.strip_prefix("Importing "))
        .collect();
    let total = events.max(started.len());
    let finished = log
        .lines()
        .any(|l| l.starts_with("Prepared ") && l.contains("course/mode archives"));
    Some(if finished {
        ProgressDto {
            done: total,
            total,
            label: "Finishing the import".into(),
        }
    } else {
        ProgressDto {
            done: started.len().saturating_sub(1),
            total,
            label: started
                .last()
                .map(|s| format!("Importing {}", s.trim()))
                .unwrap_or_else(|| "Reading the disc".into()),
        }
    })
}

/// A readable reason when the image is shorter than its own volume size:
/// preparing from a disc that is still being copied fails deep in the
/// importer with "truncated ISO file".
fn incomplete_note(iso: &Path) -> Option<String> {
    let missing = s2x3_engines::iso_missing_bytes(iso)?;
    let have = std::fs::metadata(iso).map(|m| m.len()).unwrap_or(0);
    const MB: u64 = 1024 * 1024;
    Some(format!(
        "disc image is incomplete: {} of {} MB (still copying or cut off)",
        have / MB,
        (have + missing) / MB
    ))
}

pub fn state(config: &Config) -> TrickyState {
    let dir = plugin_dir(config);
    let manifest = std::fs::read_to_string(dir.join("plugin.toml")).ok();
    let (peak, events) = manifest
        .as_deref()
        .map(manifest_summary)
        .unwrap_or_default();
    let prepared = cache_root()
        .map(|c| c.join("plugins/tricky/ready").is_file())
        .unwrap_or(false);
    let log = config.paths.saves.join("tricky.log");
    let iso = config.tricky.iso.clone();
    let iso_note = incomplete_note(&iso).unwrap_or_default();
    let busy = job_running();
    let progress = busy
        .then(|| crate::joblog::read_end(&log))
        .and_then(|text| prepare_progress(&text, events).or_else(|| build_progress(&text)));
    TrickyState {
        engine_ready: engine_binary(config).exists(),
        tricky: TrickyDto {
            installed: manifest.is_some(),
            plugin_dir: dir.display().to_string(),
            engine_root: config.engine.root.display().to_string(),
            iso: iso.display().to_string(),
            serial: config.tricky.serial.clone(),
            iso_ok: iso.is_file() && iso_note.is_empty(),
            iso_note,
            enabled: config.tricky.enabled,
            prepared,
            custom_built: custom_binary(config).exists(),
            peak,
            events,
            busy,
            progress,
            log: log_tail(&log, 4),
        },
    }
}

// ------------------------------------------------------------------- jobs

fn job_running() -> bool {
    s2x3_core::proc::running(JOB)
}

fn spawn_job(
    config: &Config,
    program: &Path,
    args: &[&str],
    env: &[(&str, String)],
) -> Result<u32, String> {
    if job_running() {
        return Err("a Tricky job is already running".into());
    }
    let log = config.paths.saves.join("tricky.log");
    if let Some(dir) = log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let out = std::fs::File::create(&log).map_err(|e| format!("create {}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(&config.engine.root)
        .env("SSX3_ISO", &config.paths.iso)
        .env("SSX3_MEMCARD", config.paths.active_memcard())
        .env(
            "SSX3_SETTINGS",
            config.paths.saves.join("ssx3-settings.cfg"),
        )
        .stdout(out)
        .stderr(err);
    for (k, v) in env {
        cmd.env(k, v);
    }
    s2x3_core::proc::prepare(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("start {}: {e}", program.display()))?;
    let pid = child.id();
    s2x3_core::proc::register(JOB, pid);
    std::thread::spawn(move || {
        let _ = child.wait();
        s2x3_core::proc::unregister(JOB, pid);
        if s2x3_core::proc::take_cancelled(JOB) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&log) {
                let _ = writeln!(f, "\ncancelled");
            }
        }
    });
    Ok(pid)
}

fn git(args: &[&str], cwd: &Path) -> Result<(), String> {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(cwd);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

/// Install the pinned plugin into `<engine>/plugins/tricky`. Runs in the
/// calling thread (a few MB, no game data); the UI shows the status after.
pub fn install(config: &Config) -> Result<(), String> {
    let dir = plugin_dir(config);
    if dir.join("plugin.toml").is_file() {
        return Ok(());
    }
    let plugins = config.engine.root.join("plugins");
    std::fs::create_dir_all(&plugins).map_err(|e| format!("create {}: {e}", plugins.display()))?;
    let tmp = plugins.join(".tricky-install");
    let _ = std::fs::remove_dir_all(&tmp);
    let tmp_arg = tmp.display().to_string();
    git(
        &[
            "clone",
            "--filter=blob:none",
            "--no-checkout",
            TRICKY_REPO,
            &tmp_arg,
        ],
        &plugins,
    )?;
    git(&["fetch", "--depth", "1", "origin", TRICKY_PIN], &tmp)?;
    git(&["checkout", "--detach", TRICKY_PIN], &tmp)?;
    // The plugin folder's name is free; `tricky` matches the manifest id.
    std::fs::rename(&tmp, &dir).map_err(|e| format!("move plugin into place: {e}"))?;
    Ok(())
}

pub fn prepare(config: &Config) -> Result<u32, String> {
    if config.tricky.iso.as_os_str().is_empty() {
        return Err("choose the SSX Tricky disc image first".into());
    }
    if let Some(note) = incomplete_note(&config.tricky.iso) {
        return Err(format!(
            "{note}; wait for the copy to finish, then prepare again"
        ));
    }
    let disc_dir = config
        .tricky
        .iso
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let bin = engine_binary(config);
    spawn_job(
        config,
        &bin,
        &["plugins", "prepare", "tricky"],
        &[
            ("SSX3_DISC_DIR", disc_dir.display().to_string()),
            ("SSX3_PLUGIN_DISC", config.tricky.iso.display().to_string()),
            ("SSX3_BASE_DISC", config.paths.iso.display().to_string()),
        ],
    )
}

pub fn build(config: &Config) -> Result<u32, String> {
    let bin = engine_binary(config);
    // Without a terminal cargo prints no progress line; ask for one so the
    // tab can show how far the build is.
    spawn_job(
        config,
        &bin,
        &["plugins", "build"],
        &[
            ("CARGO_TERM_PROGRESS_WHEN", "always".to_string()),
            ("CARGO_TERM_PROGRESS_WIDTH", "80".to_string()),
        ],
    )
}

/// Validate a Tricky image and put it in `config` (not saved here): the
/// boot serial is the only reliable answer to "is this the USA disc".
pub fn set_iso(config: &mut Config, iso: &str) -> Result<(), String> {
    let path = PathBuf::from(iso);
    if !path.is_file() {
        return Err(format!("file not found: {}", path.display()));
    }
    let serial = s2x3_engines::iso_serial(&path).unwrap_or_default();
    let key: String = serial
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    if key != "SLUS20326" {
        return Err(format!(
            "that is not SSX Tricky (USA): expected SLUS-20326, found {}",
            if serial.is_empty() {
                "no boot serial"
            } else {
                &serial
            }
        ));
    }
    config.tricky.iso = path;
    config.tricky.serial = serial;
    Ok(())
}

// --------------------------------------------------------------- commands

#[tauri::command(async)]
pub fn tricky_state() -> Result<TrickyState, String> {
    let (config, _) = crate::load().map_err(|e| format!("{e:#}"))?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn tricky_install() -> Result<TrickyState, String> {
    let (config, _) = crate::load().map_err(|e| format!("{e:#}"))?;
    install(&config)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn tricky_prepare() -> Result<TrickyState, String> {
    let (config, _) = crate::load().map_err(|e| format!("{e:#}"))?;
    prepare(&config)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn tricky_build() -> Result<TrickyState, String> {
    let (config, _) = crate::load().map_err(|e| format!("{e:#}"))?;
    build(&config)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn tricky_set_enabled(enabled: bool) -> Result<TrickyState, String> {
    let config = Config::update(|c| {
        c.tricky.enabled = enabled;
        Ok(c.clone())
    })
    .map_err(err)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn tricky_set_iso(iso: String) -> Result<TrickyState, String> {
    let config = Config::update(|c| {
        set_iso(c, &iso).map_err(anyhow::Error::msg)?;
        Ok(c.clone())
    })
    .map_err(err)?;
    Ok(state(&config))
}

#[tauri::command]
pub async fn tricky_choose_iso() -> Result<TrickyState, String> {
    let picked = rfd::AsyncFileDialog::new()
        .add_filter("Disc image", &["iso", "bin", "img"])
        .pick_file()
        .await
        .ok_or_else(|| "cancelled".to_string())?;
    tricky_set_iso(picked.path().display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str =
        "plugin tricky: preparing from /discs/tricky.iso\nPrepared 11 native object-sound banks\n";

    #[test]
    fn progress_counts_the_course_in_flight_as_not_done() {
        let log = format!(
            "{HEAD}Importing Garibaldi / race\n  1 bytes\nImporting Garibaldi / freestyle\n"
        );
        assert_eq!(
            prepare_progress(&log, 19),
            Some(ProgressDto {
                done: 1,
                total: 19,
                label: "Importing Garibaldi / freestyle".into()
            })
        );
    }

    #[test]
    fn progress_before_the_first_course_and_after_the_last() {
        let start = prepare_progress(HEAD, 19).unwrap();
        assert_eq!((start.done, start.label.as_str()), (0, "Reading the disc"));
        let end = format!("{HEAD}Importing Alaska / race\nPrepared 19 course/mode archives\n");
        assert_eq!(prepare_progress(&end, 19).unwrap().done, 19);
    }

    #[test]
    fn other_jobs_have_no_course_progress() {
        assert_eq!(prepare_progress("   Compiling ssx3 v0.1.0\n", 19), None);
    }
}
