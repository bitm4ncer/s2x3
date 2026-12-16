//! Texture pack commands for the desktop UI: list/import/toggle/remove,
//! the background extraction against the ISO, the upscale job, and the
//! generated `xbox-buttons` pack (spec: textures design).
//!
//! Packs live under `paths.textures`; the engine gets the merge folder
//! `active/` as `SSX3_TEX_REPLACE` — always explicit, `0` when nothing is
//! enabled.

use s2x3_core::textures::{self as tx, MergeReport, PackEntry, MANIFEST};
use s2x3_core::Config;

use crate::err;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Emitter;

/// One pack as the UI shows it.
#[derive(Debug, Clone, Serialize)]
pub struct TexturePackDto {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub kind: String,
    pub texture_count: usize,
    pub enabled: bool,
    pub error: Option<String>,
    pub conflicts: usize,
    /// Made and switched by a launcher feature (Controls, Menu): shown
    /// there, not in the pack list.
    pub managed: bool,
    /// 1–2 example images from the pack's `preview/` folder, if any.
    pub previews: Vec<String>,
}

fn dto_from(e: &PackEntry, enabled: Option<bool>, conflicts: usize) -> TexturePackDto {
    let (name, author, version, kind, previews) = match &e.pack {
        Some(p) => (
            p.manifest.name.clone(),
            p.manifest.author.clone(),
            p.manifest.version.clone(),
            p.manifest.kind.to_string(),
            preview_list(&p.dir),
        ),
        None => (
            e.id.clone(),
            String::new(),
            String::new(),
            "?".into(),
            Vec::new(),
        ),
    };
    TexturePackDto {
        id: e.id.clone(),
        name,
        author,
        version,
        kind,
        texture_count: e.texture_count,
        enabled: enabled.unwrap_or(false),
        error: e.error.clone(),
        conflicts,
        managed: s2x3_core::textures::MANAGED_PACKS.contains(&e.id.as_str()),
        previews,
    }
}

fn preview_list(pack_dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(pack_dir.join("preview")) {
        for f in rd.flatten() {
            if f.path()
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("png"))
            {
                out.push(f.path().display().to_string());
                if out.len() == 2 {
                    break;
                }
            }
        }
    }
    out
}

/// Write the `xbox-buttons` pack manifest once; never overwrite.
fn write_manifest_if_missing(dir: &Path) {
    let path = dir.join(MANIFEST);
    if path.is_file() {
        return;
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(
        path,
        "name = \"Xbox Buttons\"\n\
         author = \"s2x3\"\n\
         version = \"1.0.0\"\n\
         kind = \"upscale\"\n\
         [targets]\n\
         \"f897162c0f661c8b\" = \"Steuerkreuz-Atlas (Frontend)\"\n\
         \"75df99fccd7d9d0b\" = \"Steuerkreuz-Atlas (Pause/HUD)\"\n",
    );
}

/// Generate the `xbox-buttons` pack from the texture dump: patch the two
/// known atlases with the launcher's own glyphs (no game art in the repo —
/// the input atlas stays in the dump, the output stays on this machine),
/// manifest it, enable it while the user wants Xbox prompts, merge. Changes
/// `config` without saving: call it through `Config::update`.
pub fn generate_xbox_pack(config: &mut s2x3_core::Config) -> anyhow::Result<()> {
    let dir = config.paths.textures_packs().join("xbox-buttons");
    let out = dir.join("textures");
    let dump = config.paths.textures_dump();
    if !dump.is_dir() {
        return Ok(());
    }
    crate::texreplace::patch(&dump, &out)?;
    write_manifest_if_missing(&dir);
    if config.ui.buttons == "xbox" {
        config
            .textures
            .enabled
            .entry("xbox-buttons".into())
            .or_insert(true);
    }
    config.textures.generated_xbox = true;
    merge_active(config)?;
    Ok(())
}

/// Rebuild `active/` from the config state; logs conflicts to stderr.
fn merge_active(config: &s2x3_core::Config) -> anyhow::Result<MergeReport> {
    let report = tx::merge(
        &config.paths.textures_packs(),
        &config.paths.textures_active(),
        &config.textures.enabled,
        &config.textures.priority,
    )?;
    if !report.conflicts.is_empty() {
        eprintln!(
            "texture packs: several active packs replace the same textures: {}",
            report.conflicts.join(", ")
        );
    }
    Ok(report)
}

fn pack_dtos(config: &s2x3_core::Config) -> Vec<TexturePackDto> {
    let conflicts: std::collections::HashSet<String> = tx::conflicts(
        &config.paths.textures_packs(),
        &config.textures.enabled,
        &config.textures.priority,
    )
    .into_iter()
    .collect();
    tx::list(&config.paths.textures_packs())
        .iter()
        // An empty folder without a manifest is leftover work (a failed
        // upscale, a half-copied import), not a pack the user can act on.
        .filter(|e| e.pack.is_some() || e.texture_count > 0)
        .map(|e| {
            let enabled = config.textures.enabled.get(&e.id).copied();
            // Only an enabled pack can overlap; skip the folder read for
            // the rest and when nothing overlaps at all.
            let conflict_count = if conflicts.is_empty() || enabled != Some(true) {
                0
            } else {
                conflict_hits(e, &conflicts)
            };
            dto_from(e, enabled, conflict_count)
        })
        .collect()
}

/// What the textures tab needs to show the dump state without hashing the
/// disc: live file count, when it was read, and whether it still matches the
/// configured ISO (cheap size + mtime fingerprint).
#[derive(Debug, Clone, Serialize)]
pub struct TexturesStatusDto {
    pub dump_path: String,
    pub dump_count: usize,
    pub read_at: u64,
    pub needs_read: bool,
    pub up_to_date: bool,
    /// Short, user-facing explanation of the state.
    pub reason: String,
    pub iso_present: bool,
    pub iso_name: String,
    pub hd_count: usize,
    pub hd_enabled: bool,
}

fn iso_stamp(path: &Path) -> Option<(u64, u64)> {
    let md = std::fs::metadata(path).ok()?;
    let mtime = md
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some((md.len(), mtime))
}

/// A folder holding only empty directories (the leftovers of a failed
/// upscale: `hd-upscale/textures/`). Only those are safe to clean up.
fn only_empty_dirs(dir: &Path) -> bool {
    let Ok(read) = std::fs::read_dir(dir) else {
        return false;
    };
    read.flatten().all(|e| {
        let p = e.path();
        p.is_dir()
            && std::fs::read_dir(&p)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false)
    })
}

fn status_dto(config: &s2x3_core::Config) -> TexturesStatusDto {
    let dump = config.paths.textures_dump();
    let dump_count = tx::texture_files(&dump);
    let iso = &config.paths.iso;
    let iso_present = iso.is_file();
    let stamp = iso_stamp(iso);
    let mut needs_read = false;
    let mut reason = "Textures ready".to_string();
    if dump_count == 0 {
        needs_read = true;
        reason = if iso_present {
            "No textures read yet".into()
        } else {
            "No disc image".into()
        };
    } else if config.textures.iso_marker.is_empty() {
        needs_read = true;
        reason = "Disc textures were never read".into();
    } else if let Some((size, mtime)) = stamp {
        let known = config.textures.iso_size != 0;
        if known && (size != config.textures.iso_size || mtime != config.textures.iso_mtime) {
            needs_read = true;
            reason = "The disc image changed".into();
        } else if config.textures.dump_count != 0 && dump_count != config.textures.dump_count {
            needs_read = true;
            reason = "The texture dump is incomplete".into();
        }
    }
    // Older configs predate `dump_read_at`; the dump folder's mtime is the
    // best available "when was this read" hint.
    let read_at = if config.textures.dump_read_at != 0 {
        config.textures.dump_read_at
    } else {
        std::fs::metadata(&dump)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0)
    };
    let pack = config.paths.textures_packs().join("hd-upscale");
    let hd_count = tx::texture_files(&pack.join("textures"));
    if hd_count == 0 && !pack.join(MANIFEST).is_file() && only_empty_dirs(&pack) {
        // Clean up the shell older builds left behind on a failed run.
        let _ = std::fs::remove_dir_all(&pack);
    }
    TexturesStatusDto {
        dump_path: dump.display().to_string(),
        dump_count,
        read_at,
        needs_read,
        up_to_date: !needs_read,
        reason,
        iso_present,
        iso_name: iso
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string(),
        hd_count,
        hd_enabled: config
            .textures
            .enabled
            .get("hd-upscale")
            .copied()
            .unwrap_or(false),
    }
}

#[tauri::command(async)]
pub fn textures_status() -> Result<TexturesStatusDto, String> {
    let (config, _) = crate::load().map_err(|e| format!("{e:#}"))?;
    Ok(status_dto(&config))
}

/// How many of the pack's texture files are claimed by another enabled pack
/// too — counted on the actual file stems, so it works for packs whose
/// manifest lists no targets.
fn conflict_hits(e: &PackEntry, conflicts: &std::collections::HashSet<String>) -> usize {
    let Some(p) = &e.pack else {
        return 0;
    };
    std::fs::read_dir(p.dir.join("textures"))
        .map(|rd| {
            rd.flatten()
                .filter_map(|f| {
                    let stem = f.path().file_stem()?.to_str()?.to_ascii_lowercase();
                    conflicts.contains(&stem).then_some(())
                })
                .count()
        })
        .unwrap_or(0)
}

/// Open a file dialog and import the picked pack (zip or folder).
#[tauri::command]
pub async fn textures_pick_import() -> Result<Vec<TexturePackDto>, String> {
    let picked = rfd::AsyncFileDialog::new()
        .add_filter("Texture pack", &["zip"])
        .pick_file()
        .await
        .ok_or_else(|| "cancelled".to_string())?;
    textures_import(picked.path().display().to_string())
}

/// Open a folder dialog and import the picked folder as a pack.
#[tauri::command]
pub async fn textures_pick_import_folder() -> Result<Vec<TexturePackDto>, String> {
    let picked = rfd::AsyncFileDialog::new()
        .pick_folder()
        .await
        .ok_or_else(|| "cancelled".to_string())?;
    textures_import(picked.path().display().to_string())
}

#[tauri::command(async)]
pub fn textures_list() -> Result<Vec<TexturePackDto>, String> {
    let (config, _) = crate::load().map_err(|e| format!("{e:#}"))?;
    Ok(pack_dtos(&config))
}

#[tauri::command(async)]
pub fn textures_import(path: String) -> Result<Vec<TexturePackDto>, String> {
    let config = Config::update(|config| {
        tx::import(Path::new(&path), &config.paths.textures_packs(), false)?;
        merge_active(config)?;
        Ok(config.clone())
    })
    .map_err(err)?;
    Ok(pack_dtos(&config))
}

#[tauri::command(async)]
pub fn textures_remove(id: String) -> Result<Vec<TexturePackDto>, String> {
    let config = Config::update(|config| {
        tx::remove(&config.paths.textures_packs(), &id)?;
        config.textures.enabled.remove(&id);
        config.textures.priority.retain(|p| p != &id);
        merge_active(config)?;
        Ok(config.clone())
    })
    .map_err(err)?;
    Ok(pack_dtos(&config))
}

#[tauri::command(async)]
pub fn textures_toggle(id: String, enabled: bool) -> Result<Vec<TexturePackDto>, String> {
    let config = Config::update(|config| {
        if enabled {
            // Records the pack's place in the order the first time.
            tx::enable_and_merge(config, &id)?;
        } else {
            config.textures.enabled.insert(id.clone(), false);
            merge_active(config)?;
        }
        Ok(config.clone())
    })
    .map_err(err)?;
    Ok(pack_dtos(&config))
}

/// Move the pack `id` one place up or down in the order that decides which
/// pack wins a texture two of them replace.
#[tauri::command(async)]
pub fn textures_move(id: String, up: bool) -> Result<Vec<TexturePackDto>, String> {
    let config = Config::update(|config| {
        let order = &mut config.textures.priority;
        if !order.iter().any(|p| p == &id) {
            order.push(id.clone());
        }
        let at = order.iter().position(|p| p == &id).unwrap_or(0);
        let to = if up {
            at.saturating_sub(1)
        } else {
            (at + 1).min(order.len() - 1)
        };
        order.swap(at, to);
        merge_active(config)?;
        Ok(config.clone())
    })
    .map_err(err)?;
    Ok(pack_dtos(&config))
}

/// Background job marker so a second call does not start a second run.
static EXTRACT_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Run the offline extraction in the background: on ISO change, read every
/// texture from the disc into `paths.textures/dump` (no game start), then
/// (re)generate the xbox-buttons pack. Emits `textures-extract` events.
#[tauri::command(async)]
pub fn textures_extract(app: tauri::AppHandle) -> Result<String, String> {
    use std::sync::atomic::Ordering;
    if EXTRACT_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok("already running".into());
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let emit = |state: &str, message: &str| {
            let _ = app.emit(
                "textures-extract",
                serde_json::json!({ "state": state, "message": message }),
            );
        };
        emit("running", "Reading textures from the disc …");
        let r = (|| -> anyhow::Result<String> {
            let (config, _) = crate::load()?;
            if !config.paths.iso.is_file() {
                anyhow::bail!(
                    "disc image not found: {} — set the disc image first",
                    config.paths.iso.display()
                );
            }
            let current = tx::iso_marker(&config)?;
            // The extractor is idempotent (existing files are skipped), so an
            // explicit click always runs it: the pack follows the dump.
            // Stream the growing file count while it works.
            let dump = config.paths.textures_dump();
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let monitor = {
                let app = app.clone();
                let stop = stop.clone();
                let dump = dump.clone();
                std::thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let n = tx::texture_files(&dump);
                        let _ = app.emit(
                            "textures-extract",
                            serde_json::json!({
                                "state": "progress",
                                "message": format!("{n} textures read …"),
                                "count": n,
                            }),
                        );
                        std::thread::sleep(Duration::from_millis(1200));
                    }
                })
            };
            let extracted = tx::run_extract(&config);
            stop.store(true, Ordering::Relaxed);
            let _ = monitor.join();
            let summary = extracted?;
            let stamp = iso_stamp(&config.paths.iso);
            let count = tx::texture_files(&dump);
            emit("progress", "Patching Xbox button prompts …");
            // The read took minutes: apply its result to the config as it
            // is now, not as it was when the job started.
            Config::update(|config| {
                config.textures.iso_marker = current;
                if let Some((size, mtime)) = stamp {
                    config.textures.iso_size = size;
                    config.textures.iso_mtime = mtime;
                }
                config.textures.dump_count = count;
                config.textures.dump_read_at = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                generate_xbox_pack(config)
            })?;
            Ok(format!("{summary} - {count} textures"))
        })();
        match r {
            Ok(summary) => emit("done", &summary),
            Err(e) if e.to_string() == "cancelled" => emit("cancelled", "Reading cancelled"),
            Err(e) => emit("error", &format!("{e:#}")),
        }
        EXTRACT_RUNNING.store(false, Ordering::SeqCst);
    });
    Ok("started".into())
}

/// Run the ESRGAN upscale in the background; emits `textures-upscale`.
#[tauri::command(async)]
pub fn textures_upscale(app: tauri::AppHandle) -> Result<String, String> {
    static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering;
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Ok("already running".into());
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let emit = |state: &str, message: &str| {
            let _ = app.emit(
                "textures-upscale",
                serde_json::json!({ "state": state, "message": message }),
            );
        };
        emit("running", "Upscaling textures …");
        let r = (|| -> anyhow::Result<String> {
            let (config, _) = crate::load()?;
            let mut on_line = |line: &str| emit("progress", line);
            let pack = tx::run_upscale_streaming(&config, &mut on_line)?;
            emit("progress", "Activating the HD pack …");
            // The upscale ran for an hour or more: enable the pack in the
            // config as it is now. Enable BEFORE merging: the merge only
            // takes enabled packs.
            Config::update(|config| tx::enable_and_merge(config, "hd-upscale"))?;
            Ok(pack.display().to_string())
        })();
        match r {
            Ok(p) => emit("done", &p),
            Err(e) if e.to_string() == "cancelled" => emit("cancelled", "Upscale cancelled"),
            Err(e) => emit("error", &format!("{e:#}")),
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
    Ok("started".into())
}

/// Whether re-reading the disc makes sense: no dump yet, the ISO fingerprint
/// changed, or an earlier read stopped halfway.
#[tauri::command(async)]
pub fn textures_dump_stale() -> Result<bool, String> {
    let (config, _) = crate::load().map_err(|e| format!("{e:#}"))?;
    Ok(status_dto(&config).needs_read)
}

#[tauri::command(async)]
pub fn textures_open_folder(id: String) -> Result<(), String> {
    let (config, _) = crate::load().map_err(err)?;
    let dir: PathBuf = if id.is_empty() {
        config.paths.textures_dump()
    } else {
        // A pack id is one folder name; anything else would open (and
        // create) a folder outside the pack store.
        let is_name = !id.starts_with('.')
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !is_name {
            return Err(format!("`{id}` is not a pack name"));
        }
        config.paths.textures_packs().join(&id)
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    crate::open_in_file_manager(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    const PACK: &str = "\
name = \"Xbox Buttons\"
author = \"s2x3\"
version = \"1.0.0\"
kind = \"own-art\"
";

    #[test]
    fn managed_packs_are_marked() {
        let own = dto_from(&entry_with("xbox-buttons", None, 2), Some(true), 0);
        let mine = dto_from(&entry_with("my-pack", None, 2), Some(true), 0);
        assert!(own.managed);
        assert!(!mine.managed);
    }

    fn entry_with(id: &str, err: Option<&str>, count: usize) -> s2x3_core::textures::PackEntry {
        s2x3_core::textures::PackEntry {
            id: id.to_string(),
            pack: None,
            error: err.map(|e| e.to_string()),
            texture_count: count,
        }
    }

    fn config_in(tmp: &Path) -> s2x3_core::Config {
        let mut c = s2x3_core::Config::default();
        c.paths.textures = tmp.join("textures");
        c.paths.iso = tmp.join("game.iso");
        c
    }

    #[test]
    fn dto_carries_state_and_errors() {
        let e = entry_with("xbox-buttons", None, 2);
        let d = dto_from(&e, Some(true), 0);
        assert_eq!(d.id, "xbox-buttons");
        assert!(d.enabled);
        assert_eq!(d.texture_count, 2);
        assert_eq!(d.name, "xbox-buttons", "fallback label without a pack");

        let e = entry_with("broken", Some("kaputt"), 0);
        let d = dto_from(&e, None, 1);
        assert_eq!(d.error.as_deref(), Some("kaputt"));
        assert!(!d.enabled);
        assert_eq!(d.conflicts, 1);
    }

    #[test]
    fn xbox_pack_manifest_is_written_once() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("xbox-buttons");
        fs::create_dir_all(&dir).unwrap();

        write_manifest_if_missing(&dir);
        let m = s2x3_core::textures::read_manifest(&dir).unwrap();
        assert_eq!(m.name, "Xbox Buttons");
        assert_eq!(m.kind, s2x3_core::textures::PackKind::Upscale);

        fs::write(
            &dir.join(s2x3_core::textures::MANIFEST),
            "name = \"x\"\nauthor = \"a\"\nversion = \"1\"\nkind = \"upscale\"\n",
        )
        .unwrap();
        write_manifest_if_missing(&dir);
        let m = s2x3_core::textures::read_manifest(&dir).unwrap();
        assert_eq!(m.name, "x", "an existing manifest is not overwritten");
    }

    #[test]
    fn status_tracks_the_dump_and_the_disc() {
        let tmp = TempDir::new().unwrap();
        let mut c = config_in(tmp.path());
        fs::write(&c.paths.iso, b"disc-one").unwrap();
        let dump = c.paths.textures_dump();
        fs::create_dir_all(&dump).unwrap();

        let s = status_dto(&c);
        assert!(s.needs_read);
        assert_eq!(s.reason, "No textures read yet");
        assert_eq!(s.dump_count, 0);

        fs::write(dump.join("aaaaaaaaaaaaaaaa.png"), b"x").unwrap();
        assert!(
            status_dto(&c).read_at > 0,
            "legacy configs fall back to the dump folder's mtime"
        );
        let (size, mtime) = iso_stamp(&c.paths.iso).unwrap();
        c.textures.iso_marker = "marker".into();
        c.textures.iso_size = size;
        c.textures.iso_mtime = mtime;
        c.textures.dump_count = 1;
        c.textures.dump_read_at = 123;
        let s = status_dto(&c);
        assert!(!s.needs_read, "{}", s.reason);
        assert_eq!(s.read_at, 123);
        assert_eq!(s.dump_count, 1);

        fs::write(&c.paths.iso, b"disc-two-is-longer").unwrap();
        let s = status_dto(&c);
        assert!(s.needs_read);
        assert_eq!(s.reason, "The disc image changed");
    }

    #[test]
    fn failed_upscale_shell_is_recognised() {
        let tmp = TempDir::new().unwrap();
        let shell = tmp.path().join("hd-upscale");
        fs::create_dir_all(shell.join("textures")).unwrap();
        assert!(only_empty_dirs(&shell));
        fs::write(shell.join("textures/aaaaaaaaaaaaaaaa.png"), b"x").unwrap();
        assert!(!only_empty_dirs(&shell));
    }

    #[test]
    fn empty_folders_do_not_show_up_as_broken_packs() {
        let tmp = TempDir::new().unwrap();
        let c = config_in(tmp.path());
        let packs = c.paths.textures_packs();
        fs::create_dir_all(packs.join("hd-upscale")).unwrap();
        fs::create_dir_all(packs.join("good").join("textures")).unwrap();
        fs::write(packs.join("good").join(MANIFEST), PACK).unwrap();
        fs::write(
            packs.join("good").join("textures/aaaaaaaaaaaaaaaa.png"),
            b"x",
        )
        .unwrap();

        let list = pack_dtos(&c);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "good");
        assert_eq!(list[0].texture_count, 1);
    }
}
