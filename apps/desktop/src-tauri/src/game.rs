//! The play session: start the engine, know that it runs, stop it, and keep
//! what a bug report needs when it ends badly.
//!
//! One game at a time. The launcher's own window stays usable while the
//! game runs; the session is plain process state, so closing the launcher
//! leaves the game running.

use std::collections::BTreeMap;
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use s2x3_core::{Config, LaunchConfig};
use serde::Serialize;
use tauri::Emitter;

use crate::{err, load, texreplace, textures};

struct Session {
    pid: u32,
    started_at: u64,
    child: Arc<Mutex<Child>>,
    /// Stop was asked for: the exit that follows is not a crash.
    stopped: Arc<std::sync::atomic::AtomicBool>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static LAST_EXIT: Mutex<Option<ExitDto>> = Mutex::new(None);

fn session() -> std::sync::MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(|p| p.into_inner())
}

fn last_exit() -> std::sync::MutexGuard<'static, Option<ExitDto>> {
    LAST_EXIT.lock().unwrap_or_else(|p| p.into_inner())
}

/// How the last session ended.
#[derive(Debug, Clone, Serialize)]
pub struct ExitDto {
    pub code: Option<i32>,
    /// A clean exit, or one the player asked for with Stop.
    pub ok: bool,
    pub stopped: bool,
    pub seconds: u64,
    /// Unix seconds the session ended.
    pub at: u64,
    /// The end of the engine log when the exit was not clean.
    pub tail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameDto {
    pub running: bool,
    pub pid: u32,
    /// Unix seconds the running session started; 0 when none runs.
    pub started_at: u64,
    pub last_exit: Option<ExitDto>,
    pub play_seconds: u64,
    pub sessions: u64,
    pub last_played: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn running() -> bool {
    session().is_some()
}

pub fn status(config: &Config) -> GameDto {
    let guard = session();
    GameDto {
        running: guard.is_some(),
        pid: guard.as_ref().map(|s| s.pid).unwrap_or(0),
        started_at: guard.as_ref().map(|s| s.started_at).unwrap_or(0),
        last_exit: last_exit().clone(),
        play_seconds: config.stats.play_seconds,
        sessions: config.stats.sessions,
        last_played: config.stats.last_played,
    }
}

/// Start the engine. `on_exit` runs once, after the session's bookkeeping,
/// when the game has ended.
pub fn start(
    variant: Option<&str>,
    on_exit: impl FnOnce(&ExitDto) + Send + 'static,
) -> Result<u32, String> {
    // Held until the session is registered: two quick presses (the Play
    // button and the pad's A) must not start two engines.
    let mut guard = session();
    if guard.is_some() {
        return Err("the game is already running".into());
    }
    let (config, engine) = load().map_err(err)?;
    // A variant is the adapter's data: values for this run only.
    let overrides: BTreeMap<String, String> = match variant {
        None => BTreeMap::new(),
        Some(id) => engine
            .launch_variants()
            .iter()
            .find(|v| v.id == id)
            .ok_or_else(|| format!("unknown launch option `{id}`"))?
            .values
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    };
    let log = config.paths.saves.join("launcher.log");

    // Xbox prompts: if the prompt atlases are not patched yet, this run
    // doubles as the texture dump and the pack is generated when the game
    // quits. If the dump already has the atlases, the pack is generated
    // right now. The dump lives under paths.textures (launcher data, never
    // inside the engine checkout).
    let dump_dir = config.paths.textures_dump();
    let out_dir = config
        .paths
        .textures_packs()
        .join("xbox-buttons")
        .join("textures");
    let needs_patch = config.ui.buttons == "xbox" && !texreplace::complete(&dump_dir, &out_dir);
    let dumped = needs_patch && texreplace::dumped(&dump_dir);
    let run_dump = needs_patch && !dumped;
    let mut extra_env = BTreeMap::new();
    if dumped {
        if let Err(e) = Config::update(textures::generate_xbox_pack) {
            eprintln!("texreplace patch failed: {e:#}");
        }
    } else if run_dump {
        extra_env.insert("SSX3_TEX_DUMP".into(), dump_dir.display().to_string());
    }

    // The adapter reads the config it was built from: build it again so the
    // launch sees the pack that was just generated.
    let (config, engine) = load().map_err(err)?;
    let child = engine
        .launch(&LaunchConfig {
            overrides,
            extra_env,
            extra_args: vec![],
            log: Some(log.clone()),
            wrapper: config.launch.wrapper_argv(),
        })
        .map_err(err)?;
    let pid = child.id();
    let child = Arc::new(Mutex::new(child));
    let stopped = Arc::new(std::sync::atomic::AtomicBool::new(false));
    *guard = Some(Session {
        pid,
        started_at: now(),
        child: child.clone(),
        stopped: stopped.clone(),
    });
    drop(guard);

    std::thread::spawn(move || {
        let began = Instant::now();
        // Poll instead of a blocking wait: Stop needs the child too.
        let status = loop {
            let polled = child.lock().unwrap_or_else(|p| p.into_inner()).try_wait();
            match polled {
                Ok(Some(status)) => break Some(status),
                Ok(None) => std::thread::sleep(Duration::from_millis(250)),
                Err(_) => break None,
            }
        };
        let seconds = began.elapsed().as_secs();
        let was_stopped = stopped.load(std::sync::atomic::Ordering::SeqCst);
        let clean = status.is_some_and(|s| s.success());
        let ok = clean || was_stopped;
        let exit = ExitDto {
            code: status.and_then(|s| s.code()),
            ok,
            stopped: was_stopped,
            seconds,
            at: now(),
            tail: if ok {
                String::new()
            } else {
                s2x3_core::tail(&log, 12).unwrap_or_default()
            },
        };
        // The config is read again here: whatever changed in the launcher
        // while the game ran stays.
        let stats = Config::update(|c| {
            c.stats.play_seconds += seconds;
            c.stats.sessions += 1;
            c.stats.last_played = exit.at;
            Ok(())
        });
        if let Err(e) = stats {
            eprintln!("play time not saved: {e:#}");
        }
        // After the game quits: if this run wrote the dump, generate the
        // pack so the next start shows Xbox glyphs.
        if run_dump {
            if let Err(e) = Config::update(textures::generate_xbox_pack) {
                eprintln!("texreplace patch failed: {e:#}");
            }
        }
        *last_exit() = Some(exit.clone());
        *session() = None;
        on_exit(&exit);
    });
    Ok(pid)
}

/// End the running game. Returns whether one was running.
pub fn stop() -> Result<bool, String> {
    let guard = session();
    let Some(s) = guard.as_ref() else {
        return Ok(false);
    };
    s.stopped.store(true, std::sync::atomic::Ordering::SeqCst);
    // Windows: the whole tree, a wrapper would otherwise leave the engine
    // behind. Elsewhere wrappers replace themselves with the engine.
    #[cfg(windows)]
    s2x3_core::proc::kill_tree(s.pid);
    #[cfg(not(windows))]
    s.child
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .kill()
        .map_err(|e| format!("stop the game: {e}"))?;
    Ok(true)
}

/// `--play`: start the game without the launcher window and return its exit
/// code when it ends. For desktop shortcuts and game libraries.
pub fn play_and_wait() -> i32 {
    let (tx, rx) = std::sync::mpsc::channel();
    match start(None, move |exit| {
        let _ = tx.send(exit.clone());
    }) {
        Ok(_) => match rx.recv() {
            Ok(exit) if exit.ok => 0,
            Ok(exit) => {
                eprintln!(
                    "s2X3: the game ended with {}\n{}",
                    exit.code
                        .map(|c| format!("exit code {c}"))
                        .unwrap_or_else(|| "a signal".into()),
                    exit.tail
                );
                exit.code.unwrap_or(1)
            }
            Err(_) => 1,
        },
        Err(message) => {
            eprintln!("s2X3: cannot start the game: {message}");
            // Started from a shortcut there is no terminal to read this in.
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("s2X3")
                .set_description(format!("Cannot start the game:\n{message}"))
                .show();
            1
        }
    }
}

// --------------------------------------------------------------- commands

#[tauri::command(async)]
pub fn launch(app: tauri::AppHandle, variant: Option<String>) -> Result<u32, String> {
    start(variant.as_deref(), move |exit| {
        let _ = app.emit("game-exit", exit);
    })
}

#[tauri::command(async)]
pub fn game_status() -> Result<GameDto, String> {
    let (config, _) = load().map_err(err)?;
    Ok(status(&config))
}

#[tauri::command(async)]
pub fn game_stop() -> Result<bool, String> {
    stop()
}
