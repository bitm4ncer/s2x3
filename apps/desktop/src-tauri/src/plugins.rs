//! The engine plugins that come with the launcher (`plugins/` of this
//! repository, put into the binary by `build.rs`), and their installation
//! into the engine checkout's `plugins/<id>`.
//!
//! Code plugins must live in the engine checkout: their `Cargo.toml` reaches
//! the engine's crates with `../../crates/...`. Each installed copy carries a
//! mark with the hash of the bundled files; a launcher with other files
//! replaces it, one with the same files leaves it alone. A folder without the
//! mark (a developer's link or own copy) is never touched.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

mod bundle {
    include!(concat!(env!("OUT_DIR"), "/plugins_bundle.rs"));
}

/// The file in an installed plugin that says the launcher put it there.
const MARK: &str = ".s2x3-bundle";

/// Plugins that need an engine feature not every engine has: the engine
/// file that has to exist. A plugin's code that calls a missing API breaks
/// the build of the whole custom front end, so it is not installed then.
const NEEDS: &[(&str, &str, &str)] = &[(
    "tricky-music",
    "crates/ssx3-iop/src/voices.rs",
    "needs an engine that lets plugins play sound (not merged upstream yet)",
)];

/// One bundled plugin: its files, `plugins/<id>/`-relative.
struct Bundled {
    files: Vec<(&'static str, &'static [u8])>,
}

fn bundled() -> BTreeMap<&'static str, Bundled> {
    let mut map: BTreeMap<&str, Bundled> = BTreeMap::new();
    for (path, bytes) in bundle::FILES {
        if let Some((id, rel)) = path.split_once('/') {
            map.entry(id)
                .or_insert_with(|| Bundled { files: Vec::new() })
                .files
                .push((rel, bytes));
        }
    }
    map
}

impl Bundled {
    /// The hash of the plugin's files and their paths.
    fn hash(&self) -> String {
        let mut h = Sha256::new();
        for (rel, bytes) in &self.files {
            h.update(rel.as_bytes());
            h.update([0]);
            h.update((bytes.len() as u64).to_le_bytes());
            h.update(bytes);
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }

    fn write_to(&self, dir: &Path, hash: &str) -> Result<(), String> {
        for (rel, bytes) in &self.files {
            let path = dir.join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("create {}: {e}", parent.display()))?;
            }
            // Scripts run as `python3 <file>`: no file needs an execute bit.
            std::fs::write(&path, bytes).map_err(|e| format!("write {}: {e}", path.display()))?;
        }
        std::fs::write(dir.join(MARK), format!("{hash}\n"))
            .map_err(|e| format!("write {}: {e}", dir.join(MARK).display()))
    }
}

/// What happened to one plugin.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Placed {
    /// Written now: it was not there.
    Installed,
    /// The launcher's older copy was replaced.
    Updated,
    /// The launcher's copy is the bundled one.
    Current,
    /// A folder or link the launcher did not make: left alone.
    Own,
    /// The engine lacks a feature the plugin needs: not installed (and a
    /// copy the launcher made earlier was taken out).
    NeedsEngine,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginDto {
    pub id: String,
    pub placed: Placed,
    /// Why it is not installed, for `needs_engine`.
    pub note: String,
}

/// The engine folder holds an engine checkout plugins can build against.
fn engine_checkout(engine_root: &Path) -> bool {
    engine_root.join("crates/ssx3-plugin").is_dir()
}

/// The launcher made this folder (and may replace it).
fn launcher_copy(dir: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(dir).ok()?;
    if meta.file_type().is_symlink() {
        return None;
    }
    std::fs::read_to_string(dir.join(MARK))
        .ok()
        .map(|s| s.trim().to_string())
}

fn missing_need(engine_root: &Path, id: &str) -> Option<&'static str> {
    NEEDS
        .iter()
        .find(|(need_id, file, _)| *need_id == id && !engine_root.join(file).is_file())
        .map(|(_, _, note)| *note)
}

/// Install or update every bundled plugin in `<engine>/plugins/`. Without an
/// engine checkout it does nothing; the engine install calls it again.
pub fn ensure(engine_root: &Path) -> Result<Vec<PluginDto>, String> {
    if !engine_checkout(engine_root) {
        return Ok(Vec::new());
    }
    let plugins = engine_root.join("plugins");
    std::fs::create_dir_all(&plugins).map_err(|e| format!("create {}: {e}", plugins.display()))?;
    let mut report = Vec::new();
    let mut errors = Vec::new();
    for (id, plugin) in bundled() {
        match place(&plugins, engine_root, id, &plugin) {
            Ok((placed, note)) => report.push(PluginDto {
                id: id.to_string(),
                placed,
                note: note.to_string(),
            }),
            Err(e) => errors.push(format!("{id}: {e}")),
        }
    }
    if errors.is_empty() {
        Ok(report)
    } else {
        Err(errors.join("; "))
    }
}

fn place(
    plugins: &Path,
    engine_root: &Path,
    id: &str,
    plugin: &Bundled,
) -> Result<(Placed, &'static str), String> {
    let dir = plugins.join(id);
    let exists = std::fs::symlink_metadata(&dir).is_ok();
    let ours = launcher_copy(&dir);
    if exists && ours.is_none() {
        return Ok((Placed::Own, ""));
    }
    if let Some(note) = missing_need(engine_root, id) {
        if ours.is_some() {
            std::fs::remove_dir_all(&dir).map_err(|e| format!("remove {}: {e}", dir.display()))?;
        }
        return Ok((Placed::NeedsEngine, note));
    }
    let hash = plugin.hash();
    if ours.as_deref() == Some(hash.as_str()) {
        return Ok((Placed::Current, ""));
    }
    // Write beside it, then swap: a cut-off install never looks complete.
    let tmp = plugins.join(format!(".{id}-install"));
    let _ = std::fs::remove_dir_all(&tmp);
    plugin.write_to(&tmp, &hash)?;
    if ours.is_some() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("remove {}: {e}", dir.display()))?;
    }
    std::fs::rename(&tmp, &dir).map_err(|e| format!("move {} into place: {e}", dir.display()))?;
    Ok((
        if ours.is_some() {
            Placed::Updated
        } else {
            Placed::Installed
        },
        "",
    ))
}

/// Why a bundled plugin is not in the engine, for the UI; empty when it can
/// be installed.
pub fn engine_note(engine_root: &Path, id: &str) -> String {
    missing_need(engine_root, id).unwrap_or("").to_string()
}

/// Called at start-up and after an engine build: install in the background
/// unless a plugin job is reading the folder right now.
pub fn ensure_in_background(engine_root: PathBuf) {
    std::thread::spawn(move || {
        if crate::tricky::job_running() || s2x3_core::proc::running(crate::setup::JOB) {
            return;
        }
        if let Err(e) = ensure(&engine_root) {
            eprintln!("s2x3: installing the engine plugins: {e}");
        }
    });
}

#[tauri::command(async)]
pub fn plugins_install() -> Result<Vec<PluginDto>, String> {
    let (config, _) = crate::load().map_err(|e| format!("{e:#}"))?;
    if !engine_checkout(&config.engine.root) {
        return Err("install the engine first: the plugins go into its checkout".into());
    }
    if crate::tricky::job_running() {
        return Err("a plugin job is running; try again when it is done".into());
    }
    ensure(&config.engine.root)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("crates/ssx3-plugin")).unwrap();
        t
    }

    fn placed(r: &[PluginDto], id: &str) -> Placed {
        r.iter().find(|p| p.id == id).unwrap().placed.clone()
    }

    #[test]
    fn the_bundle_holds_the_plugins_but_not_the_logo() {
        let b = bundled();
        for id in [
            "custom-boards",
            "fresh-menu",
            "tricky-hud",
            "tricky-music",
            "tricky-records",
        ] {
            assert!(b[id].files.iter().any(|(f, _)| *f == "plugin.toml"), "{id}");
        }
        assert!(!b["fresh-menu"]
            .files
            .iter()
            .any(|(f, _)| f.ends_with("logo.png")));
        assert!(!b
            .values()
            .flat_map(|p| &p.files)
            .any(|(f, _)| f.contains("target/")));
    }

    #[test]
    fn nothing_happens_without_an_engine_checkout() {
        let t = tempfile::tempdir().unwrap();
        assert!(ensure(t.path()).unwrap().is_empty());
        assert!(!t.path().join("plugins").exists());
    }

    #[test]
    fn installs_once_then_leaves_its_copy_alone() {
        let e = engine();
        let r = ensure(e.path()).unwrap();
        assert_eq!(placed(&r, "fresh-menu"), Placed::Installed);
        assert!(e.path().join("plugins/fresh-menu/plugin.toml").is_file());
        let r = ensure(e.path()).unwrap();
        assert_eq!(placed(&r, "fresh-menu"), Placed::Current);
    }

    #[test]
    fn replaces_an_older_launcher_copy() {
        let e = engine();
        ensure(e.path()).unwrap();
        let dir = e.path().join("plugins/custom-boards");
        std::fs::write(dir.join(MARK), "old\n").unwrap();
        std::fs::write(dir.join("stale.txt"), "x").unwrap();
        let r = ensure(e.path()).unwrap();
        assert_eq!(placed(&r, "custom-boards"), Placed::Updated);
        assert!(!dir.join("stale.txt").exists());
    }

    #[test]
    fn a_folder_it_did_not_make_is_never_touched() {
        let e = engine();
        let dir = e.path().join("plugins/tricky-hud");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mine.txt"), "x").unwrap();
        let r = ensure(e.path()).unwrap();
        assert_eq!(placed(&r, "tricky-hud"), Placed::Own);
        assert!(dir.join("mine.txt").is_file());
        assert!(!dir.join("plugin.toml").exists());
    }

    #[test]
    fn a_plugin_that_needs_a_missing_engine_feature_stays_out() {
        let e = engine();
        let r = ensure(e.path()).unwrap();
        assert_eq!(placed(&r, "tricky-music"), Placed::NeedsEngine);
        assert!(!e.path().join("plugins/tricky-music").exists());
        // With the feature it goes in; without it again, it comes out.
        let voices = e.path().join("crates/ssx3-iop/src/voices.rs");
        std::fs::create_dir_all(voices.parent().unwrap()).unwrap();
        std::fs::write(&voices, "").unwrap();
        assert_eq!(
            placed(&ensure(e.path()).unwrap(), "tricky-music"),
            Placed::Installed
        );
        std::fs::remove_file(&voices).unwrap();
        assert_eq!(
            placed(&ensure(e.path()).unwrap(), "tricky-music"),
            Placed::NeedsEngine
        );
        assert!(!e.path().join("plugins/tricky-music").exists());
    }
}
