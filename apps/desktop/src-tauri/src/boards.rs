//! The BOARDS tab: the board editor's designs on disk, and the way they get
//! into the game (the `custom-boards` engine plugin).
//!
//! The editor runs in the web view; this module stores what it hands over.
//! A design lives in `<boards>/<id>/`: `design.json` (layers, as the editor
//! writes it), `top.rgba` and `base.rgba` (the faces, RGBA, lying with the
//! nose on the left, each as seen from its side, `w`×`h` of the design's
//! meta; designs saved before shapes existed have 48×128 faces standing,
//! `w` 0), `thumb.png`, and `assets/` (uploaded pictures). The list, with
//! each design's save slot, shape and binding colour, is
//! `<boards>/designs.json`. The importer puts the faces on the shape's model.
//!
//! "Apply to game" writes `export.json` and runs the plugin's importer
//! (`ssx3 plugins prepare custom-boards`), which builds the boards from the
//! SSX 3 disc and copies what it applied to `applied.json` in its cache.
//! The tab compares that with the designs to say whether there are changes
//! not in the game yet.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

use s2x3_core::Config;

use crate::err;
use crate::joblog::{build_progress, log_tail, ProgressDto};
use crate::tricky::{engine_binary, job_running, plugin_installed, plugin_prepared, spawn_logged};

const PLUGIN: &str = s2x3_engines::BOARDS_PLUGIN;
const LOG: &str = "boards.log";
/// Designs alive at once.
pub const MAX_DESIGNS: usize = 20;
/// Save slots ever handed out (ids `first + slot`); never reused, so a
/// memory card never mistakes one board for another.
pub const MAX_SLOTS: u32 = 40;
/// The board shapes the importer knows (its `models.SHAPES`).
pub const SHAPES: [&str; 5] = ["standard", "skate", "surf", "cardboard", "snowskate"];
/// A face picture's sides at most.
const FACE_MAX: u32 = 1024;
/// Uploaded pictures at most (the editor scales them down before).
const ASSET_MAX: usize = 12 << 20;
pub const RIDERS: [&str; 10] = [
    "Moby", "Kaori", "Allegra", "Mac", "Zoe", "Griff", "Elise", "Nate", "Psymon", "Viggo",
];
const NAME_MAX: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Meta {
    pub id: String,
    pub slot: u32,
    pub name: String,
    pub riders: Vec<u8>,
    /// Unix seconds of the last save.
    #[serde(default)]
    pub updated: u64,
    /// Of the faces, name, riders, shape and bindings: what the game would show.
    #[serde(default)]
    pub hash: String,
    /// One of [`SHAPES`].
    #[serde(default = "standard")]
    pub shape: String,
    /// The bindings' colour, `#rrggbb`, or empty for the board's own.
    #[serde(default)]
    pub bindings: String,
    /// The faces' size; 0 for the first format (48×128 standing).
    #[serde(default)]
    pub w: u32,
    #[serde(default)]
    pub h: u32,
}

fn standard() -> String {
    "standard".into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Index {
    #[serde(default)]
    next_slot: u32,
    #[serde(default)]
    designs: Vec<Meta>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DesignDto {
    #[serde(flatten)]
    pub meta: Meta,
    /// The thumbnail as a data URL, empty before the first save.
    pub thumb: String,
    /// In the game as it is now (applied, unchanged since).
    pub in_game: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RiderDto {
    pub index: u8,
    pub name: String,
    /// Custom boards this rider can still take (from the importer; 20 before).
    pub free: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct BoardsState {
    pub designs: Vec<DesignDto>,
    pub riders: Vec<RiderDto>,
    /// `not_installed`, `not_set_up`, `changes`, `in_game`, `off`, `empty`.
    pub status: String,
    /// Boards in the game now.
    pub in_game: usize,
    pub enabled: bool,
    pub installed: bool,
    pub prepared: bool,
    /// The plugin front end includes this plugin's code.
    pub built: bool,
    pub busy: bool,
    pub progress: Option<ProgressDto>,
    pub log: String,
    pub game_running: bool,
    pub max_designs: usize,
    /// The importer's stock boards per rider are there for the editor.
    pub stock: bool,
}

// ---------------------------------------------------------------- storage

pub fn dir(config: &Config) -> PathBuf {
    config
        .paths
        .saves
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| config.paths.saves.clone())
        .join("boards")
}

fn cache() -> Option<PathBuf> {
    s2x3_engines::engine_cache_root().map(|c| c.join("plugins").join(PLUGIN))
}

fn read_index(root: &Path) -> Index {
    std::fs::read_to_string(root.join("designs.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_index(root: &Path, index: &Index) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| format!("create {}: {e}", root.display()))?;
    let tmp = root.join("designs.json.tmp");
    let text = serde_json::to_string_pretty(index).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, root.join("designs.json")).map_err(|e| e.to_string())
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_id() -> String {
    let mut h = Sha256::new();
    h.update(now().to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    h.update(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0)
            .to_le_bytes(),
    );
    format!("{:x}", h.finalize())[..16].to_string()
}

fn valid_id(id: &str) -> Result<(), String> {
    if id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err("unknown board".into())
    }
}

/// The name as the game can draw it, or why not.
pub fn check_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("give the board a name".into());
    }
    if name.chars().count() > NAME_MAX {
        return Err(format!("a name has at most {NAME_MAX} characters"));
    }
    let bad: String = name
        .chars()
        .filter(|c| !(c.is_ascii_alphanumeric() || " '!&.-".contains(*c)))
        .collect();
    if !bad.is_empty() {
        return Err(format!(
            "the game cannot draw {bad}: use letters, digits, space and ' ! & . -"
        ));
    }
    Ok(name.to_string())
}

fn hash_of(meta: &Meta, top: &[u8], base: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(meta.name.as_bytes());
    h.update(&meta.riders);
    // The first format hashed only these; keep its hashes valid.
    if meta.shape != "standard" || !meta.bindings.is_empty() || meta.w != 0 {
        h.update(format!("{}|{}|{}x{}", meta.shape, meta.bindings, meta.w, meta.h).as_bytes());
    }
    h.update(top);
    h.update(base);
    format!("{:x}", h.finalize())[..16].to_string()
}

fn check_colour(c: &str) -> Result<String, String> {
    let ok = c.is_empty()
        || (c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()));
    if ok {
        Ok(c.to_ascii_lowercase())
    } else {
        Err(format!("'{c}' is not a colour"))
    }
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", b64().encode(bytes))
}

fn decode(data: &str) -> Result<Vec<u8>, String> {
    let raw = data.split_once(";base64,").map_or(data, |(_, d)| d);
    b64()
        .decode(raw)
        .map_err(|_| "the picture data is broken".to_string())
}

/// What the importer applied last: design id → hash.
fn applied() -> Vec<(String, String)> {
    #[derive(Deserialize)]
    struct Applied {
        #[serde(default)]
        designs: Vec<AppliedDesign>,
    }
    #[derive(Deserialize)]
    struct AppliedDesign {
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        hash: Option<String>,
    }
    cache()
        .and_then(|c| std::fs::read_to_string(c.join("applied.json")).ok())
        .and_then(|t| serde_json::from_str::<Applied>(&t).ok())
        .map(|a| {
            a.designs
                .into_iter()
                .filter_map(|d| Some((d.id?, d.hash.unwrap_or_default())))
                .collect()
        })
        .unwrap_or_default()
}

/// Free custom boards per rider from the importer's `riders.json`.
fn riders() -> (Vec<RiderDto>, bool) {
    let info: Option<serde_json::Value> = cache()
        .and_then(|c| std::fs::read_to_string(c.join("preview/riders.json")).ok())
        .and_then(|t| serde_json::from_str(&t).ok());
    let stock = info.is_some();
    let free = |i: usize| -> u32 {
        info.as_ref()
            .and_then(|v| v["riders"].as_array())
            .and_then(|a| a.iter().find(|r| r["rider"].as_u64() == Some(i as u64)))
            .and_then(|r| r["free"].as_u64())
            .map(|f| f.min(MAX_DESIGNS as u64) as u32)
            .unwrap_or(MAX_DESIGNS as u32)
    };
    (
        RIDERS
            .iter()
            .enumerate()
            .map(|(i, n)| RiderDto {
                index: i as u8,
                name: (*n).to_string(),
                free: free(i),
            })
            .collect(),
        stock,
    )
}

/// The plugin front end was built with this plugin's code.
fn built(config: &Config) -> bool {
    std::fs::read_to_string(config.engine.root.join("target/ssx3-custom/Cargo.toml"))
        .map(|t| t.contains(PLUGIN))
        .unwrap_or(false)
        && config
            .engine
            .root
            .join("target/game")
            .join(format!("ssx3-custom{}", std::env::consts::EXE_SUFFIX))
            .is_file()
}

pub fn state(config: &Config) -> BoardsState {
    let root = dir(config);
    let index = read_index(&root);
    let applied = applied();
    let designs: Vec<DesignDto> = index
        .designs
        .iter()
        .map(|m| DesignDto {
            thumb: std::fs::read(root.join(&m.id).join("thumb.png"))
                .map(|b| data_url("image/png", &b))
                .unwrap_or_default(),
            in_game: applied.iter().any(|(id, h)| *id == m.id && *h == m.hash),
            meta: m.clone(),
        })
        .collect();
    let installed = plugin_installed(config, PLUGIN);
    let prepared = plugin_prepared(PLUGIN);
    let built = built(config);
    let busy = job_running();
    let log = config.paths.saves.join(LOG);
    let progress = busy
        .then(|| crate::joblog::read_end(&log))
        .and_then(|text| build_progress(&text));
    let same = applied.len() == designs.len() && designs.iter().all(|d| d.in_game);
    let status = if !installed {
        "not_installed"
    } else if !prepared || !built {
        "not_set_up"
    } else if !config.tricky.boards {
        "off"
    } else if !same {
        "changes"
    } else if designs.is_empty() {
        "empty"
    } else {
        "in_game"
    };
    let (riders, stock) = riders();
    BoardsState {
        in_game: applied.len(),
        designs,
        riders,
        status: status.into(),
        enabled: config.tricky.boards,
        installed,
        prepared,
        built,
        busy,
        progress,
        log: log_tail(&log, 4),
        game_running: crate::game::running(),
        max_designs: MAX_DESIGNS,
        stock,
    }
}

// ---------------------------------------------------------------- actions

/// A new design: the lowest slot never used, all riders.
pub fn create(root: &Path, name: &str) -> Result<Meta, String> {
    let mut index = read_index(root);
    if index.designs.len() >= MAX_DESIGNS {
        return Err(format!("{MAX_DESIGNS} boards at most: delete one first"));
    }
    if index.next_slot >= MAX_SLOTS {
        return Err(
            "all board slots have been used; apply your boards again after deleting some".into(),
        );
    }
    let meta = Meta {
        id: new_id(),
        slot: index.next_slot,
        name: check_name(name)?,
        riders: {
            let (riders, _) = riders();
            let room: Vec<u8> = riders
                .iter()
                .filter(|r| r.free > 0)
                .map(|r| r.index)
                .collect();
            if room.is_empty() {
                (0..10).collect()
            } else {
                room
            }
        },
        updated: now(),
        hash: String::new(),
        shape: standard(),
        bindings: String::new(),
        w: 0,
        h: 0,
    };
    index.next_slot += 1;
    std::fs::create_dir_all(root.join(&meta.id).join("assets")).map_err(|e| e.to_string())?;
    index.designs.push(meta.clone());
    write_index(root, &index)?;
    Ok(meta)
}

#[derive(Debug, Deserialize)]
pub struct SaveArgs {
    pub id: String,
    pub name: String,
    pub riders: Vec<u8>,
    pub design: serde_json::Value,
    /// The faces, `w`×`h` RGBA, base64.
    pub top: String,
    pub base: String,
    #[serde(default = "standard")]
    pub shape: String,
    #[serde(default)]
    pub bindings: String,
    pub w: u32,
    pub h: u32,
    /// PNG data URL.
    pub thumb: String,
}

pub fn save(root: &Path, args: SaveArgs) -> Result<Meta, String> {
    valid_id(&args.id)?;
    let name = check_name(&args.name)?;
    let mut riders = args.riders.clone();
    riders.sort_unstable();
    riders.dedup();
    if riders.is_empty() || riders.iter().any(|&r| r as usize >= RIDERS.len()) {
        return Err("choose at least one rider".into());
    }
    if !SHAPES.contains(&args.shape.as_str()) {
        return Err(format!("unknown board shape '{}'", args.shape));
    }
    let bindings = check_colour(&args.bindings)?;
    if !(16..=FACE_MAX).contains(&args.w) || !(16..=FACE_MAX).contains(&args.h) {
        return Err("the board picture has the wrong size".into());
    }
    let top = decode(&args.top)?;
    let base = decode(&args.base)?;
    let bytes = (args.w * args.h * 4) as usize;
    if top.len() != bytes || base.len() != bytes {
        return Err("the board picture has the wrong size".into());
    }
    let mut index = read_index(root);
    let Some(meta) = index.designs.iter_mut().find(|m| m.id == args.id) else {
        return Err("this board was deleted".into());
    };
    let folder = root.join(&args.id);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let write = |file: &str, bytes: &[u8]| {
        let tmp = folder.join(format!("{file}.tmp"));
        std::fs::write(&tmp, bytes)
            .and_then(|_| std::fs::rename(&tmp, folder.join(file)))
            .map_err(|e| format!("save {file}: {e}"))
    };
    let design = serde_json::to_vec_pretty(&args.design).map_err(|e| e.to_string())?;
    write("design.json", &design)?;
    write("top.rgba", &top)?;
    write("base.rgba", &base)?;
    if let Ok(png) = decode(&args.thumb) {
        write("thumb.png", &png)?;
    }
    meta.name = name;
    meta.riders = riders;
    meta.shape = args.shape;
    meta.bindings = bindings;
    meta.w = args.w;
    meta.h = args.h;
    meta.updated = now();
    meta.hash = hash_of(meta, &top, &base);
    let out = meta.clone();
    write_index(root, &index)?;
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct LoadedDto {
    #[serde(flatten)]
    pub meta: Meta,
    /// `null` for a design never saved.
    pub design: serde_json::Value,
}

pub fn load(root: &Path, id: &str) -> Result<LoadedDto, String> {
    valid_id(id)?;
    let index = read_index(root);
    let meta = index
        .designs
        .iter()
        .find(|m| m.id == id)
        .cloned()
        .ok_or("this board was deleted")?;
    let design = std::fs::read_to_string(root.join(id).join("design.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(serde_json::Value::Null);
    Ok(LoadedDto { meta, design })
}

/// Store an uploaded picture; returns its name in the design's assets.
pub fn put_asset(root: &Path, id: &str, data: &str) -> Result<String, String> {
    valid_id(id)?;
    let bytes = decode(data)?;
    if bytes.len() > ASSET_MAX {
        return Err("the picture is too large (12 MB at most)".into());
    }
    let ext = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        return Err("only PNG, JPEG and WebP pictures can be used".into());
    };
    let mut h = Sha256::new();
    h.update(&bytes);
    let name = format!("{}.{ext}", &format!("{:x}", h.finalize())[..16]);
    let folder = root.join(id).join("assets");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let path = folder.join(&name);
    if !path.exists() {
        std::fs::write(&path, &bytes).map_err(|e| format!("save the picture: {e}"))?;
    }
    Ok(name)
}

pub fn asset(root: &Path, id: &str, name: &str) -> Result<String, String> {
    valid_id(id)?;
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return Err("unknown picture".into());
    }
    let bytes = std::fs::read(root.join(id).join("assets").join(name))
        .map_err(|_| "a picture of this board is missing".to_string())?;
    let mime = match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    Ok(data_url(mime, &bytes))
}

/// Delete a design: its folder goes to `.trash` so it can come back.
pub fn delete(root: &Path, id: &str) -> Result<(), String> {
    valid_id(id)?;
    let mut index = read_index(root);
    let before = index.designs.len();
    index.designs.retain(|m| m.id != id);
    if index.designs.len() == before {
        return Ok(());
    }
    let trash = root.join(".trash");
    std::fs::create_dir_all(&trash).map_err(|e| e.to_string())?;
    let meta = read_index(root)
        .designs
        .into_iter()
        .find(|m| m.id == id)
        .ok_or("unknown board")?;
    let _ = std::fs::remove_dir_all(trash.join(id));
    if root.join(id).exists() {
        std::fs::rename(root.join(id), trash.join(id)).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        trash.join(format!("{id}.json")),
        serde_json::to_string(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    write_index(root, &index)
}

/// Bring a deleted design back, with its slot.
pub fn restore(root: &Path, id: &str) -> Result<(), String> {
    valid_id(id)?;
    let trash = root.join(".trash");
    let meta: Meta = std::fs::read_to_string(trash.join(format!("{id}.json")))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("this board cannot be brought back")?;
    let mut index = read_index(root);
    if index.designs.len() >= MAX_DESIGNS {
        return Err(format!("{MAX_DESIGNS} boards at most"));
    }
    if trash.join(id).exists() {
        std::fs::rename(trash.join(id), root.join(id)).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(trash.join(format!("{id}.json")));
    if !index.designs.iter().any(|m| m.id == id) {
        index.designs.push(meta);
        index.designs.sort_by_key(|m| m.slot);
    }
    write_index(root, &index)
}

/// A copy of a design under a new slot.
pub fn duplicate(root: &Path, id: &str) -> Result<Meta, String> {
    valid_id(id)?;
    let src = read_index(root)
        .designs
        .into_iter()
        .find(|m| m.id == id)
        .ok_or("this board was deleted")?;
    let mut name = format!("{} 2", src.name);
    if name.chars().count() > NAME_MAX {
        name = name.chars().take(NAME_MAX).collect();
    }
    let mut meta = create(root, &name)?;
    copy_dir(&root.join(id), &root.join(&meta.id)).map_err(|e| e.to_string())?;
    let mut index = read_index(root);
    if let Some(m) = index.designs.iter_mut().find(|m| m.id == meta.id) {
        m.riders = src.riders.clone();
        m.shape = src.shape.clone();
        m.bindings = src.bindings.clone();
        m.w = src.w;
        m.h = src.h;
        let top = std::fs::read(root.join(&meta.id).join("top.rgba")).unwrap_or_default();
        let base = std::fs::read(root.join(&meta.id).join("base.rgba")).unwrap_or_default();
        m.hash = hash_of(m, &top, &base);
        meta = m.clone();
    }
    write_index(root, &index)?;
    Ok(meta)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// `export.json` for the importer: every saved design with its faces.
pub fn export(root: &Path) -> Result<PathBuf, String> {
    let index = read_index(root);
    let mut designs = Vec::new();
    for m in &index.designs {
        let top = root.join(&m.id).join("top.rgba");
        let base = root.join(&m.id).join("base.rgba");
        if !top.is_file() || !base.is_file() {
            return Err(format!(
                "'{}' was never saved: open it in the editor once",
                m.name
            ));
        }
        let mut d = serde_json::json!({
            "id": m.id, "slot": m.slot, "name": m.name, "riders": m.riders,
            "hash": m.hash, "top": top, "base": base,
            "shape": m.shape, "bindings": m.bindings,
        });
        if m.w > 0 {
            d["w"] = m.w.into();
            d["h"] = m.h.into();
        }
        designs.push(d);
    }
    let path = root.join("export.json");
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&serde_json::json!({"version": 2, "designs": designs}))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(path)
}

/// Run the importer with the current designs.
pub fn apply(config: &Config) -> Result<u32, String> {
    if crate::game::running() {
        return Err("close the game first: boards are put in while it is not running".into());
    }
    if !plugin_installed(config, PLUGIN) {
        return Err("the custom-boards plugin is not in the engine's plugin folder".into());
    }
    if !config.paths.iso.is_file() {
        return Err("the SSX 3 disc image is missing: choose it in the setup".into());
    }
    let export = export(&dir(config))?;
    // The engine runs an importer only while its `ready` mark is missing.
    // The importer puts it back when it fails, keeping the last boards.
    let ready = cache().map(|c| c.join("ready"));
    let had_ready = ready.as_ref().is_some_and(|r| r.is_file());
    if let Some(r) = &ready {
        let _ = std::fs::remove_file(r);
    }
    let started = spawn_logged(
        config,
        &engine_binary(config),
        &["plugins", "prepare", PLUGIN],
        &[
            ("SSX3_BASE_DISC", config.paths.iso.display().to_string()),
            ("S2X3_BOARDS", export.display().to_string()),
        ],
        LOG,
    );
    if started.is_err() && had_ready {
        if let Some(r) = &ready {
            let _ = std::fs::write(r, "custom-boards\n");
        }
    }
    started
}

/// Read the board models and stock boards from the disc for the editor
/// (`preview/` in the plugin's cache) without touching the boards in the
/// game: the importer's preview-only run, about 3 s. Returns `models()`.
pub fn preview(config: &Config) -> Result<serde_json::Value, String> {
    if crate::game::running() {
        return Err("close the game first".into());
    }
    if !plugin_installed(config, PLUGIN) {
        return Err(
            "the custom-boards plugin is not installed in the engine's plugin folder".into(),
        );
    }
    if !config.paths.iso.is_file() {
        return Err("choose the SSX 3 disc in Setup to see the boards in 3D".into());
    }
    let out = cache().ok_or("no cache folder for the engine")?;
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let script =
        s2x3_engines::tricky_plugin_dir(&config.engine.root, PLUGIN).join("prepare/prepare.py");
    let res = std::process::Command::new("python3")
        .arg(&script)
        .env("SSX3_BASE_DISC", &config.paths.iso)
        .env("SSX3_PLUGIN_OUT", &out)
        .env("S2X3_BOARDS_PREVIEW", "1")
        .output()
        .map_err(|e| format!("run python3 (is Python installed?): {e}"))?;
    if !res.status.success() {
        let err = String::from_utf8_lossy(&res.stderr);
        let last = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("the board importer failed");
        return Err(last.trim_start_matches("[custom-boards] ").to_string());
    }
    Ok(models())
}

/// Build the plugin front end (with this plugin's code).
pub fn build(config: &Config) -> Result<u32, String> {
    if crate::game::running() {
        return Err("close the game first".into());
    }
    spawn_logged(
        config,
        &engine_binary(config),
        &["plugins", "build"],
        &[
            ("CARGO_TERM_PROGRESS_WHEN", "always".to_string()),
            ("CARGO_TERM_PROGRESS_WIDTH", "80".to_string()),
        ],
        LOG,
    )
}

/// A stock board texture (128×128 PNG) the importer exported, as a data URL.
pub fn stock(rider: u8, file: &str) -> Result<String, String> {
    if rider as usize >= RIDERS.len() || !file.ends_with(".png") || file.contains(['/', '\\']) {
        return Err("unknown board".into());
    }
    let path = cache()
        .ok_or("no cache folder")?
        .join("preview")
        .join(rider.to_string())
        .join(file);
    std::fs::read(&path)
        .map(|b| data_url("image/png", &b))
        .map_err(|_| "set up the boards first".to_string())
}

/// The importer's list of riders and their stock boards.
pub fn stock_list() -> serde_json::Value {
    cache()
        .and_then(|c| std::fs::read_to_string(c.join("preview/riders.json")).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(serde_json::Value::Null)
}

/// The importer's board shapes (proportions, outline, triangles), with each
/// shape's texture as a data URL; `null` before the first set-up.
pub fn models() -> serde_json::Value {
    let Some(c) = cache() else {
        return serde_json::Value::Null;
    };
    let Some(mut v) = std::fs::read_to_string(c.join("preview/models.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    else {
        return serde_json::Value::Null;
    };
    if let Some(shapes) = v.get_mut("shapes").and_then(|s| s.as_array_mut()) {
        for s in shapes {
            let file = s.get("texture").and_then(|t| t.as_str()).unwrap_or("");
            let ok = file.starts_with("shapes/") && file.ends_with(".png") && !file.contains("..");
            let url = if ok {
                std::fs::read(c.join("preview").join(file))
                    .map(|b| data_url("image/png", &b))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            s["texture"] = url.into();
        }
    }
    v
}

// --------------------------------------------------------------- commands

fn loaded() -> Result<Config, String> {
    crate::load().map(|(c, _)| c).map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub fn boards_preview() -> Result<serde_json::Value, String> {
    preview(&loaded()?)
}

#[tauri::command(async)]
pub fn boards_state() -> Result<BoardsState, String> {
    Ok(state(&loaded()?))
}

#[tauri::command(async)]
pub fn boards_create(name: String) -> Result<Meta, String> {
    create(&dir(&loaded()?), &name)
}

#[tauri::command(async)]
pub fn boards_save(args: SaveArgs) -> Result<Meta, String> {
    save(&dir(&loaded()?), args)
}

#[tauri::command(async)]
pub fn boards_load(id: String) -> Result<LoadedDto, String> {
    load(&dir(&loaded()?), &id)
}

#[tauri::command(async)]
pub fn boards_put_asset(id: String, data: String) -> Result<String, String> {
    put_asset(&dir(&loaded()?), &id, &data)
}

#[tauri::command(async)]
pub fn boards_asset(id: String, name: String) -> Result<String, String> {
    asset(&dir(&loaded()?), &id, &name)
}

#[tauri::command(async)]
pub fn boards_delete(id: String) -> Result<BoardsState, String> {
    let config = loaded()?;
    delete(&dir(&config), &id)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn boards_restore(id: String) -> Result<BoardsState, String> {
    let config = loaded()?;
    restore(&dir(&config), &id)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn boards_duplicate(id: String) -> Result<Meta, String> {
    duplicate(&dir(&loaded()?), &id)
}

#[tauri::command(async)]
pub fn boards_apply() -> Result<BoardsState, String> {
    let config = loaded()?;
    apply(&config)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn boards_build() -> Result<BoardsState, String> {
    let config = loaded()?;
    build(&config)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn boards_set_enabled(enabled: bool) -> Result<BoardsState, String> {
    let config = Config::update(|c| {
        c.tricky.boards = enabled;
        Ok(c.clone())
    })
    .map_err(err)?;
    Ok(state(&config))
}

#[tauri::command(async)]
pub fn boards_stock(rider: u8, file: String) -> Result<String, String> {
    stock(rider, &file)
}

#[tauri::command(async)]
pub fn boards_stock_list() -> Result<serde_json::Value, String> {
    Ok(stock_list())
}

#[tauri::command(async)]
pub fn boards_models() -> Result<serde_json::Value, String> {
    Ok(models())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(v: u8) -> String {
        b64().encode(vec![v; 48 * 128 * 4])
    }

    fn save_args(id: &str, name: &str) -> SaveArgs {
        SaveArgs {
            id: id.into(),
            name: name.into(),
            riders: vec![3, 0, 3],
            design: serde_json::json!({"version": 1}),
            top: face(1),
            base: face(2),
            shape: "standard".into(),
            bindings: String::new(),
            w: 48,
            h: 128,
            thumb: String::new(),
        }
    }

    #[test]
    fn preview_needs_a_disc() {
        let tmp = tempfile::tempdir().unwrap();
        let mut c = Config::default();
        c.paths.iso = tmp.path().join("missing.iso");
        c.engine.root = tmp.path().to_path_buf();
        let plugin = s2x3_engines::tricky_plugin_dir(&c.engine.root, PLUGIN);
        std::fs::create_dir_all(&plugin).unwrap();
        std::fs::write(plugin.join("plugin.toml"), "").unwrap();
        let e = preview(&c).unwrap_err();
        assert!(e.contains("SSX 3 disc"), "{e}");
    }

    #[test]
    fn preview_needs_the_plugin() {
        let tmp = tempfile::tempdir().unwrap();
        let mut c = Config::default();
        c.engine.root = tmp.path().to_path_buf();
        let e = preview(&c).unwrap_err();
        assert!(e.contains("not installed"), "{e}");
    }

    #[test]
    fn slots_are_never_reused() {
        let tmp = tempfile::tempdir().unwrap();
        let a = create(tmp.path(), "One").unwrap();
        let b = create(tmp.path(), "Two").unwrap();
        assert_eq!((a.slot, b.slot), (0, 1));
        delete(tmp.path(), &a.id).unwrap();
        let c = create(tmp.path(), "Three").unwrap();
        assert_eq!(c.slot, 2);
        // a deleted design comes back with its slot
        restore(tmp.path(), &a.id).unwrap();
        let slots: Vec<u32> = read_index(tmp.path())
            .designs
            .iter()
            .map(|m| m.slot)
            .collect();
        assert_eq!(slots, vec![0, 1, 2]);
    }

    #[test]
    fn save_checks_and_hashes() {
        let tmp = tempfile::tempdir().unwrap();
        let a = create(tmp.path(), "One").unwrap();
        let meta = save(tmp.path(), save_args(&a.id, " Mac Attack ")).unwrap();
        assert_eq!(meta.name, "Mac Attack");
        assert_eq!(meta.riders, vec![0, 3]);
        assert!(!meta.hash.is_empty());
        assert!(tmp.path().join(&a.id).join("top.rgba").is_file());
        // the same faces give the same hash; another name another one
        let again = save(tmp.path(), save_args(&a.id, "Mac Attack")).unwrap();
        assert_eq!(again.hash, meta.hash);
        let renamed = save(tmp.path(), save_args(&a.id, "Ice Cold")).unwrap();
        assert_ne!(renamed.hash, meta.hash);
        // wrong sizes and names are refused with a reason
        let mut bad = save_args(&a.id, "Ok");
        bad.top = b64().encode([0u8; 10]);
        assert!(save(tmp.path(), bad).is_err());
        assert!(save(tmp.path(), save_args(&a.id, "Snow ☃")).is_err());
        assert!(save(tmp.path(), save_args(&a.id, &"x".repeat(21))).is_err());
        let mut none = save_args(&a.id, "Ok");
        none.riders.clear();
        assert!(save(tmp.path(), none).is_err());
    }

    #[test]
    fn shape_and_bindings_are_kept_checked_and_exported() {
        let tmp = tempfile::tempdir().unwrap();
        let a = create(tmp.path(), "One").unwrap();
        let plain = save(tmp.path(), save_args(&a.id, "Mac")).unwrap();
        let mut args = save_args(&a.id, "Mac");
        args.shape = "surf".into();
        args.bindings = "#2F8FD4".into();
        let surf = save(tmp.path(), args).unwrap();
        assert_eq!(
            (surf.shape.as_str(), surf.bindings.as_str()),
            ("surf", "#2f8fd4")
        );
        assert_ne!(surf.hash, plain.hash);
        let mut bad = save_args(&a.id, "Mac");
        bad.shape = "sled".into();
        assert!(save(tmp.path(), bad).is_err());
        let mut bad = save_args(&a.id, "Mac");
        bad.bindings = "blue".into();
        assert!(save(tmp.path(), bad).is_err());
        let mut bad = save_args(&a.id, "Mac");
        bad.w = 64; // the faces do not match the size
        assert!(save(tmp.path(), bad).is_err());
        let path = export(tmp.path()).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let d = &v["designs"][0];
        assert_eq!(v["version"], 2);
        assert_eq!(
            (d["shape"].as_str(), d["w"].as_u64(), d["h"].as_u64()),
            (Some("surf"), Some(48), Some(128))
        );
    }

    #[test]
    fn a_first_format_design_keeps_its_hash_and_exports_without_size() {
        let meta: Meta =
            serde_json::from_str(r#"{"id":"abc","slot":0,"name":"Old","riders":[3]}"#).unwrap();
        assert_eq!((meta.shape.as_str(), meta.w), ("standard", 0));
        let mut h = Sha256::new();
        h.update(b"Old");
        h.update([3u8]);
        h.update(b"t");
        h.update(b"b");
        assert_eq!(
            hash_of(&meta, b"t", b"b"),
            format!("{:x}", h.finalize())[..16].to_string()
        );
    }

    #[test]
    fn export_lists_saved_designs_and_refuses_unsaved() {
        let tmp = tempfile::tempdir().unwrap();
        let a = create(tmp.path(), "One").unwrap();
        assert!(export(tmp.path()).is_err());
        save(tmp.path(), save_args(&a.id, "One")).unwrap();
        let path = export(tmp.path()).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(v["designs"][0]["slot"], 0);
        assert_eq!(v["designs"][0]["riders"], serde_json::json!([0, 3]));
    }

    #[test]
    fn duplicate_takes_a_new_slot_and_keeps_the_pictures() {
        let tmp = tempfile::tempdir().unwrap();
        let a = create(tmp.path(), "One").unwrap();
        let saved = save(tmp.path(), save_args(&a.id, "One")).unwrap();
        let b = duplicate(tmp.path(), &a.id).unwrap();
        assert_eq!(b.slot, 1);
        assert_eq!(b.name, "One 2");
        assert_eq!(b.riders, saved.riders);
        assert!(tmp.path().join(&b.id).join("base.rgba").is_file());
    }

    #[test]
    fn assets_are_checked() {
        let tmp = tempfile::tempdir().unwrap();
        let a = create(tmp.path(), "One").unwrap();
        let png = format!(
            "data:image/png;base64,{}",
            b64().encode(b"\x89PNG\r\n\x1a\nrest")
        );
        let name = put_asset(tmp.path(), &a.id, &png).unwrap();
        assert!(name.ends_with(".png"));
        assert!(asset(tmp.path(), &a.id, &name)
            .unwrap()
            .starts_with("data:image/png"));
        assert!(put_asset(tmp.path(), &a.id, &b64().encode(b"GIF89a")).is_err());
        assert!(asset(tmp.path(), &a.id, "../designs.json").is_err());
    }
}
