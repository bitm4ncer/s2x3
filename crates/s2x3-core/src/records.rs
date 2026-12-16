//! Records of courses (best times, high scores, who rode them).
//!
//! The engine keeps the results of plugin events off the memory card, so the
//! `tricky-records` engine plugin writes them to a file of its own beside
//! the card: `<card>.tricky-records.tsv`, one tab-separated line per event.
//! It keeps the game's own events there too (`ssx3/<course code>:<event>`):
//! the game has those on the card, where the launcher does not read them.
//! The launcher only reads that file and moves it along with its card.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// The records file that belongs to a memory card.
pub fn records_path(card: &Path) -> PathBuf {
    card.with_extension("tricky-records.tsv")
}

/// One rider's record on one event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseRecord {
    /// `<plugin>/<event>`.
    pub event: String,
    /// "race" or "freestyle".
    pub kind: String,
    pub name: String,
    /// Best race time in milliseconds.
    pub time_ms: Option<u32>,
    /// The best time as text ("3:52.41").
    pub time: Option<String>,
    pub score: Option<u32>,
    /// Best place, 1 for first.
    pub place: Option<u32>,
    pub runs: u32,
    /// Last finished run, unix seconds.
    pub last: i64,
    /// "ssx3" for the game's own events, else the plugin's id ("tricky").
    pub game: String,
    /// What kind of event more exactly ("Big Air"), where the file says.
    pub discipline: Option<String>,
    /// Who rode it ("Kaori"); the file has a line per event and rider.
    pub rider: Option<String>,
}

/// "3:52.41".
pub fn clock(ms: u32) -> String {
    format!("{}:{:02}.{:02}", ms / 60_000, ms / 1000 % 60, ms / 10 % 100)
}

/// The records in a file's text; lines that cannot be read are left out.
pub fn parse(text: &str) -> Vec<CourseRecord> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 8 || f[0].is_empty() {
                return None;
            }
            let time_ms = f[3].parse().ok();
            // Columns a file of an earlier plugin version does not have.
            let later = |i: usize| {
                f.get(i)
                    .map(|t| t.trim())
                    .filter(|t| !t.is_empty())
                    .map(String::from)
            };
            Some(CourseRecord {
                event: f[0].into(),
                kind: f[1].into(),
                name: f[2].into(),
                time_ms,
                time: time_ms.map(clock),
                score: f[4].parse().ok(),
                place: f[5].parse().ok(),
                runs: f[6].parse().unwrap_or(0),
                last: f[7].parse().unwrap_or(0),
                game: f[0].split('/').next().unwrap_or("").into(),
                discipline: later(8),
                rider: later(9),
            })
        })
        .collect()
}

/// A card's records; none when it has no file.
pub fn read(card: &Path) -> Vec<CourseRecord> {
    std::fs::read_to_string(records_path(card))
        .map(|t| parse(&t))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_sits_beside_its_card() {
        assert_eq!(
            records_path(Path::new("/saves/cards/career.ps2")),
            PathBuf::from("/saves/cards/career.tricky-records.tsv")
        );
    }

    #[test]
    fn reads_what_the_plugin_writes() {
        let text = "#tricky-records\t1\n#event\tkind\tname\ttime_ms\tscore\tplace\truns\tlast\n\
                    tricky/garibaldi\trace\tGaribaldi\t232417\t11342\t5\t1\t1797256645\n\
                    tricky/garibaldi-showoff\tfreestyle\tGaribaldi\t\t88000\t\t3\t1797256700\n\
                    broken\n";
        let all = parse(text);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].time.as_deref(), Some("3:52.41"));
        assert_eq!(
            (all[0].score, all[0].place, all[0].runs),
            (Some(11342), Some(5), 1)
        );
        assert_eq!(
            (all[1].time_ms, all[1].score, all[1].place),
            (None, Some(88000), None)
        );
    }

    #[test]
    fn reads_the_game_s_own_events_and_the_riders() {
        let text = "ssx3/ABA1:3\tfreestyle\tCrow's Nest\t\t312000\t1\t2\t9\tBig Air\tKaori\n\
                    tricky/garibaldi\trace\tGaribaldi\t232417\t11342\t5\t1\t9\n";
        let all = parse(text);
        assert_eq!(
            (all[0].game.as_str(), all[0].discipline.as_deref()),
            ("ssx3", Some("Big Air"))
        );
        assert_eq!(all[0].rider.as_deref(), Some("Kaori"));
        // a line of the first version: no rider, no discipline
        assert_eq!(
            (
                all[1].game.as_str(),
                all[1].discipline.as_deref(),
                all[1].rider.as_deref()
            ),
            ("tricky", None, None)
        );
    }

    #[test]
    fn a_card_without_a_file_has_no_records() {
        assert!(read(Path::new("/nonexistent/card.ps2")).is_empty());
    }
}
