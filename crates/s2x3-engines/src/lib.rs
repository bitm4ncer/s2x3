//! Engine adapters. One module per engine; [`by_id`] is the registry.

mod ps2;

pub use ps2::{
    backup_memcard, backups_dir, card_backups, engine_cache_root, iso_missing_bytes, iso_serial,
    iso_serial_cached, menu_variants_dir, plugin_env, shell_command, tricky_plugin_dir, Ps2Rust,
    TrickyPlugins, BOARDS_PLUGIN, CARD_BACKUPS, COURSES_PLUGIN, HUD_PLUGIN, MENU_PLUGIN,
    MUSIC_PLUGIN, RECORDS_PLUGIN, SETUP_AND_BUILD,
};

use s2x3_core::{Config, EngineAdapter};

/// Build the adapter named in the config. Unknown ids are an error, so a
/// typo never silently launches the wrong engine.
pub fn by_id(config: &Config) -> anyhow::Result<Box<dyn EngineAdapter>> {
    match config.engine.id.as_str() {
        ps2::ID => Ok(Box::new(Ps2Rust::new(config.clone().resolved()))),
        other => anyhow::bail!("unknown engine `{other}` (known: {})", ps2::ID),
    }
}
