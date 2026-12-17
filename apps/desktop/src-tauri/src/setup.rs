//! Getting and keeping the engine: what the machine needs before a build,
//! the build itself (download, update, rebuild) as one tracked job, a way
//! back to the previous build, and the launcher's own update check.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use s2x3_core::Config;
use s2x3_engines::{shell_command, SETUP_AND_BUILD};
use serde::Serialize;

use crate::joblog::{self, ProgressDto};
use crate::{err, load};

const ENGINE_URL: &str = "https://github.com/andersfischernielsen/ssx3-decomp.git";
const LAUNCHER_URL: &str = "https://github.com/bitm4ncer/s2x3";

/// The engine build in the process registry.
pub const JOB: &str = "engine-build";

/// Free space a first engine build should have: the checkout, the
/// recompiled sources and cargo's target folder.
const BUILD_SPACE_GB: u64 = 7;

// ------------------------------------------------------------ preflight

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CheckDto {
    pub id: String,
    pub label: String,
    pub ok: bool,
    /// What was found (a version, the free space).
    pub detail: String,
    /// What to do when it is missing.
    pub hint: String,
    /// A missing required item stops the install; the others only warn.
    pub required: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreflightDto {
    /// Every required item is there.
    pub ok: bool,
    pub checks: Vec<CheckDto>,
}

/// The nearest folder that exists at or above `path` (the engine folder is
/// created by the install, so the checks run in its parent).
fn existing_ancestor(path: &Path) -> PathBuf {
    path.ancestors()
        .find(|p| p.is_dir())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

// One shell call answers everything, in the same shell the build uses (so
// "found" means "the build will find it").
#[cfg(not(target_os = "windows"))]
const PROBE: &str = r#"for t in git cargo python3; do if command -v "$t" >/dev/null 2>&1; then echo "$t=$("$t" --version 2>&1 | head -n 1)"; else echo "$t="; fi; done; echo "free_kb=$(df -Pk . 2>/dev/null | tail -n 1 | awk '{print $4}')""#;
#[cfg(target_os = "windows")]
const PROBE: &str = r#"foreach ($t in 'git','cargo','python') { if (Get-Command $t -ErrorAction SilentlyContinue) { "$t=" + ((& $t --version 2>&1 | Select-Object -First 1) -as [string]) } else { "$t=" } }; "free_kb=" + [math]::Floor((Get-Item .).PSDrive.Free / 1024)"#;

fn parse_probe(output: &str) -> Vec<CheckDto> {
    let value = |key: &str| -> String {
        output
            .lines()
            .find_map(|l| l.trim().strip_prefix(&format!("{key}=")))
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let tool = |id: &str, keys: &[&str], label: &str, hint: &str| {
        let detail = keys.iter().map(|k| value(k)).find(|v| !v.is_empty());
        CheckDto {
            id: id.into(),
            label: label.into(),
            ok: detail.is_some(),
            detail: detail.unwrap_or_else(|| "not found".into()),
            hint: hint.into(),
            required: true,
        }
    };
    let mut checks = vec![
        tool(
            "git",
            &["git"],
            "Git",
            "Install Git (git-scm.com) - it downloads the engine sources.",
        ),
        tool(
            "cargo",
            &["cargo"],
            "Rust",
            "Install Rust with rustup (rustup.rs) - the engine is built on this PC.",
        ),
        tool(
            "python",
            &["python3", "python"],
            "Python 3",
            "Install Python 3 (python.org) - the engine's setup step needs it.",
        ),
    ];
    let free_gb = value("free_kb")
        .parse::<u64>()
        .ok()
        .map(|kb| kb / (1024 * 1024));
    checks.push(match free_gb {
        Some(gb) => CheckDto {
            id: "disk".into(),
            label: "Disk space".into(),
            ok: gb >= BUILD_SPACE_GB,
            detail: format!("{gb} GB free"),
            hint: format!("A first build needs about {BUILD_SPACE_GB} GB in the engine folder."),
            required: false,
        },
        None => CheckDto {
            id: "disk".into(),
            label: "Disk space".into(),
            ok: true,
            detail: "not measured".into(),
            hint: String::new(),
            required: false,
        },
    });
    checks
}

fn run_preflight(config: &Config) -> PreflightDto {
    let dir = existing_ancestor(&config.engine.root);
    let output = shell_command(PROBE)
        .current_dir(dir)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let checks = parse_probe(&output);
    PreflightDto {
        ok: checks.iter().all(|c| c.ok || !c.required),
        checks,
    }
}

#[tauri::command(async)]
pub fn preflight() -> Result<PreflightDto, String> {
    let (config, _) = load().map_err(err)?;
    Ok(run_preflight(&config))
}

// ---------------------------------------------------------------- build

struct Build {
    done: Arc<AtomicBool>,
    ok: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
}

/// The latest install/build. One at a time.
static BUILD: Mutex<Option<Build>> = Mutex::new(None);

fn build() -> std::sync::MutexGuard<'static, Option<Build>> {
    BUILD.lock().unwrap_or_else(|p| p.into_inner())
}

fn install_log(config: &Config) -> PathBuf {
    config.paths.saves.join("install.log")
}

/// The default config leaves `engine.root` empty, and `Command::current_dir("")`
/// fails on Windows with os error 123 ("volume label syntax is incorrect").
/// Resolve an empty root to a real folder next to the config and persist it.
fn ensure_engine_root() -> Result<Config, String> {
    Config::update(|config| {
        if config.engine.root.as_os_str().is_empty() {
            config.engine.root = s2x3_core::config_path()
                .parent()
                .map(|p| p.join("engine"))
                .unwrap_or_else(|| PathBuf::from("engine"));
        }
        std::fs::create_dir_all(&config.engine.root)?;
        Ok(config.clone())
    })
    .map_err(err)
}

fn spawn_build(config: &Config, command: &str) -> Result<u32, String> {
    let mut guard = build();
    if guard
        .as_ref()
        .is_some_and(|b| !b.done.load(Ordering::SeqCst))
    {
        return Err("an engine build is already running".into());
    }
    if crate::game::running() {
        return Err("quit the game first: a build replaces the running engine".into());
    }
    let root = &config.engine.root;
    std::fs::create_dir_all(root).map_err(|e| format!("create {}: {e}", root.display()))?;
    let log = install_log(config);
    if let Some(dir) = log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let out = std::fs::File::create(&log).map_err(|e| format!("create {}: {e}", log.display()))?;
    let errs = out.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = shell_command(command);
    cmd.current_dir(root)
        .env("SSX3_ISO", &config.paths.iso)
        .envs(joblog::CARGO_PROGRESS_ENV)
        .stdout(out)
        .stderr(errs);
    s2x3_core::proc::prepare(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("start build: {e}"))?;
    let pid = child.id();
    s2x3_core::proc::register(JOB, pid);
    let state = Build {
        done: Arc::new(AtomicBool::new(false)),
        ok: Arc::new(AtomicBool::new(false)),
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    let (done, ok, cancelled) = (
        state.done.clone(),
        state.ok.clone(),
        state.cancelled.clone(),
    );
    let engine_root = root.clone();
    std::thread::spawn(move || {
        let good = child.wait().map(|s| s.success()).unwrap_or(false);
        s2x3_core::proc::unregister(JOB, pid);
        cancelled.store(s2x3_core::proc::take_cancelled(JOB), Ordering::SeqCst);
        // A new or updated checkout gets the launcher's plugins (and loses
        // one whose engine feature is gone).
        if good {
            crate::plugins::ensure_in_background(engine_root);
        }
        ok.store(good, Ordering::SeqCst);
        done.store(true, Ordering::SeqCst);
    });
    *guard = Some(state);
    Ok(pid)
}

/// What the UI polls while a build runs, in one call.
#[derive(Debug, Clone, Serialize)]
pub struct BuildDto {
    pub running: bool,
    /// The last finished build exited cleanly.
    pub ok: bool,
    pub cancelled: bool,
    /// Cargo's own count, once it compiles.
    pub progress: Option<ProgressDto>,
    pub log: String,
}

#[tauri::command(async)]
pub fn build_status() -> Result<BuildDto, String> {
    let (config, _) = load().map_err(err)?;
    let (running, ok, cancelled) = match build().as_ref() {
        Some(b) => {
            let done = b.done.load(Ordering::SeqCst);
            (
                !done,
                done && b.ok.load(Ordering::SeqCst),
                done && b.cancelled.load(Ordering::SeqCst),
            )
        }
        None => (false, false, false),
    };
    let text = joblog::read_end(&install_log(&config));
    Ok(BuildDto {
        running,
        ok,
        cancelled,
        progress: running.then(|| joblog::build_progress(&text)).flatten(),
        log: joblog::clean_tail(&text, 40),
    })
}

fn missing_tools(config: &Config) -> Result<(), String> {
    let missing: Vec<String> = run_preflight(config)
        .checks
        .into_iter()
        .filter(|c| c.required && !c.ok)
        .map(|c| format!("{}: {}", c.label, c.hint))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the engine cannot be built yet - {}",
            missing.join(" ")
        ))
    }
}

#[tauri::command(async)]
pub fn bootstrap_engine() -> Result<u32, String> {
    let config = ensure_engine_root()?;
    missing_tools(&config)?;
    // An empty folder gets the clone; an existing checkout is only rebuilt.
    #[cfg(target_os = "windows")]
    let cmd = format!(
        "if (-not (Test-Path 'Cargo.toml')) {{ git clone --depth 1 {ENGINE_URL} . }}\nif ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}\n{SETUP_AND_BUILD}"
    );
    #[cfg(not(target_os = "windows"))]
    let cmd = format!(
        "set -e; if [ ! -f Cargo.toml ]; then git clone --depth 1 {ENGINE_URL} .; fi; {SETUP_AND_BUILD}"
    );
    spawn_build(&config, &cmd)
}

/// Rebuild the existing checkout (no download, no pull).
#[tauri::command(async)]
pub fn install() -> Result<u32, String> {
    let (config, _) = load().map_err(err)?;
    let root = &config.engine.root;
    if !root.join("crates/ssx3").is_dir() {
        return Err(format!(
            "{} is not an ssx3-decomp checkout (crates/ssx3 missing)",
            root.display()
        ));
    }
    missing_tools(&config)?;
    spawn_build(&config, SETUP_AND_BUILD)
}

#[tauri::command(async)]
pub fn update_engine() -> Result<u32, String> {
    let config = ensure_engine_root()?;
    missing_tools(&config)?;
    if let Err(e) = keep_previous_build(&config) {
        eprintln!("previous engine build not kept: {e}");
    }
    // Fast-forward only: a checkout with local commits or edits that do not
    // sit on top of upstream stops here with git's message in the log.
    #[cfg(target_os = "windows")]
    let command = format!(
        "git pull --ff-only origin HEAD\nif ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}\n{SETUP_AND_BUILD}"
    );
    #[cfg(not(target_os = "windows"))]
    let command = format!("set -e; git pull --ff-only origin HEAD; {SETUP_AND_BUILD}");
    spawn_build(&config, &command)
}

// ------------------------------------------------------------- rollback

/// `ssx3.prev` next to the engine binary: the build an update replaced.
fn previous_binary(binary: &Path) -> PathBuf {
    let mut name = binary.file_name().unwrap_or_default().to_os_string();
    name.push(".prev");
    binary.with_file_name(name)
}

/// The commit the kept build was made from, one line next to it.
fn previous_note(binary: &Path) -> PathBuf {
    let mut name = binary.file_name().unwrap_or_default().to_os_string();
    name.push(".prev.txt");
    binary.with_file_name(name)
}

/// Before an update: keep the working binary, so a new engine build that
/// turns out worse can be undone without a rebuild.
fn keep_previous_build(config: &Config) -> Result<(), String> {
    let binary = s2x3_core::textures::engine_binary(config);
    if !binary.is_file() {
        return Ok(());
    }
    std::fs::copy(&binary, previous_binary(&binary)).map_err(|e| format!("copy: {e}"))?;
    let commit = git_text(&config.engine.root, &["rev-parse", "HEAD"]).unwrap_or_default();
    std::fs::write(previous_note(&binary), commit).map_err(|e| format!("note: {e}"))
}

/// Swap the engine binary with the kept previous build. Running it again
/// swaps back, so it is its own undo. The sources stay where they are.
#[tauri::command(async)]
pub fn rollback_engine() -> Result<String, String> {
    let (config, _) = load().map_err(err)?;
    if crate::game::running() {
        return Err("quit the game first".into());
    }
    if s2x3_core::proc::running(JOB) {
        return Err("an engine build is running".into());
    }
    let binary = s2x3_core::textures::engine_binary(&config);
    let prev = previous_binary(&binary);
    if !prev.is_file() {
        return Err("no previous engine build is kept".into());
    }
    let note = previous_note(&binary);
    let prev_commit = std::fs::read_to_string(&note).unwrap_or_default();
    let head = git_text(&config.engine.root, &["rev-parse", "HEAD"]).unwrap_or_default();
    let swap = binary.with_extension("swap");
    let io = |e: std::io::Error| format!("swap the engine build: {e}");
    std::fs::rename(&binary, &swap).map_err(io)?;
    if let Err(e) = std::fs::rename(&prev, &binary) {
        let _ = std::fs::rename(&swap, &binary);
        return Err(io(e));
    }
    std::fs::rename(&swap, &prev).map_err(io)?;
    // The note names what the kept file is: the build just swapped out.
    let _ = std::fs::write(&note, head);
    Ok(short(prev_commit.trim()))
}

fn short(commit: &str) -> String {
    commit.chars().take(8).collect()
}

// --------------------------------------------------------- update check

#[derive(Serialize)]
pub struct UpdateDto {
    /// The folder is a git checkout (otherwise there is nothing to update).
    checkout: bool,
    available: bool,
    local: String,
    remote: String,
    /// Upstream commits the checkout lacks; 0 when unknown or up to date.
    behind: u32,
    detail: String,
    /// Subjects of the commits an update brings, newest first (up to 15).
    commits: Vec<String>,
    /// A previous build is kept and can be swapped in.
    rollback: bool,
    /// The commit of the kept build ("" when unknown).
    rollback_commit: String,
}

/// `git -C <root> <args>`, without a console window on Windows.
fn git(root: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut c = std::process::Command::new("git");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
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
pub fn check_engine_update() -> Result<UpdateDto, String> {
    let (config, _) = load().map_err(err)?;
    let binary = s2x3_core::textures::engine_binary(&config);
    let root = config.engine.root;
    let rollback = previous_binary(&binary).is_file();
    let mut dto = UpdateDto {
        checkout: root.join(".git").exists(),
        available: false,
        local: String::new(),
        remote: String::new(),
        behind: 0,
        detail: "not a git checkout".into(),
        commits: Vec::new(),
        rollback,
        rollback_commit: short(
            std::fs::read_to_string(previous_note(&binary))
                .unwrap_or_default()
                .trim(),
        ),
    };
    if !dto.checkout {
        return Ok(dto);
    }
    let local = git_text(&root, &["rev-parse", "HEAD"])?;
    dto.local = short(&local);
    let remote = git_text(&root, &["ls-remote", "origin", "HEAD"])?
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    if remote.is_empty() {
        dto.detail = "cannot reach the repository".into();
        return Ok(dto);
    }
    dto.remote = short(&remote);
    if remote != local {
        // Bring the remote head in so the two can be compared locally.
        let _ = git(&root, &["fetch", "--quiet", "origin", "HEAD"]);
        let contained = git(&root, &["merge-base", "--is-ancestor", &remote, "HEAD"])
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !contained {
            dto.available = true;
            let range = format!("HEAD..{remote}");
            dto.behind = git_text(&root, &["rev-list", "--count", &range])
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            dto.commits = git_text(&root, &["log", "--format=%s", "-n", "15", &range])
                .map(|t| t.lines().map(str::to_string).collect())
                .unwrap_or_default();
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

#[derive(Serialize)]
pub struct LauncherUpdateDto {
    current: String,
    /// Newest released version ("" when it could not be read).
    latest: String,
    available: bool,
    url: String,
}

/// `v1.2.3` → `(1, 2, 3)`; anything else is not a release tag.
fn parse_version(tag: &str) -> Option<(u64, u64, u64)> {
    let mut parts = tag.trim().trim_start_matches('v').splitn(3, '.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

/// The newest `vX.Y.Z` in `git ls-remote --tags` output.
fn newest_tag(listing: &str) -> Option<(u64, u64, u64)> {
    listing
        .lines()
        .filter_map(|l| l.rsplit("refs/tags/").next())
        .filter_map(parse_version)
        .max()
}

/// Is there a newer launcher release? Asks the project's repository for
/// its tags (git is there anyway; nothing about this machine is sent).
#[tauri::command(async)]
pub fn check_launcher_update() -> Result<LauncherUpdateDto, String> {
    let current = env!("CARGO_PKG_VERSION");
    let mut c = std::process::Command::new("git");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let listing = c
        .args(["ls-remote", "--tags", "--refs", LAUNCHER_URL])
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let latest = newest_tag(&listing);
    Ok(LauncherUpdateDto {
        current: current.into(),
        latest: latest
            .map(|(a, b, c)| format!("{a}.{b}.{c}"))
            .unwrap_or_default(),
        available: match (latest, parse_version(current)) {
            (Some(new), Some(have)) => new > have,
            _ => false,
        },
        url: format!("{LAUNCHER_URL}/releases/latest"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_output_becomes_checks() {
        let checks = parse_probe(
            "git=git version 2.47.1\ncargo=\npython3=Python 3.13.1\nfree_kb=52428800\n",
        );
        let by = |id: &str| checks.iter().find(|c| c.id == id).unwrap();
        assert!(by("git").ok);
        assert_eq!(by("git").detail, "git version 2.47.1");
        assert!(!by("cargo").ok && by("cargo").required);
        assert!(by("python").ok, "python3 counts as Python");
        assert_eq!(by("disk").detail, "50 GB free");
        assert!(by("disk").ok);

        let tight = parse_probe("git=g\ncargo=c\npython=Python 3.12\nfree_kb=2097152\n");
        let disk = tight.iter().find(|c| c.id == "disk").unwrap();
        assert!(!disk.ok && !disk.required, "little space only warns");
        assert!(tight.iter().find(|c| c.id == "python").unwrap().ok);

        let silent = parse_probe("");
        assert!(silent.iter().filter(|c| c.required).all(|c| !c.ok));
    }

    #[test]
    fn the_newest_release_tag_wins() {
        let listing = "aaa\trefs/tags/v0.0.1\nbbb\trefs/tags/v0.10.0\nccc\trefs/tags/v0.9.3\nddd\trefs/tags/nightly\n";
        assert_eq!(newest_tag(listing), Some((0, 10, 0)));
        assert_eq!(newest_tag(""), None);
        assert_eq!(parse_version("v1.2"), None);
    }

    #[test]
    fn previous_build_sits_next_to_the_binary() {
        let bin = Path::new("/e/target/game/ssx3");
        assert_eq!(previous_binary(bin), Path::new("/e/target/game/ssx3.prev"));
        let exe = Path::new("/e/target/game/ssx3.exe");
        assert_eq!(
            previous_binary(exe),
            Path::new("/e/target/game/ssx3.exe.prev")
        );
    }
}
