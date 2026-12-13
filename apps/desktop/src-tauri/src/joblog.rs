//! Reading a running job's log file: what a terminal would show of it, and
//! how far cargo says the build is.

use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProgressDto {
    /// Steps finished so far: courses imported or crates compiled.
    pub done: usize,
    pub total: usize,
    /// What the job is working on right now.
    pub label: String,
}

/// The end of a log file as text (the last 256 KB): a build log grows to
/// megabytes, and the status is polled every second or two.
pub fn read_end(path: &Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    const WINDOW: u64 = 256 * 1024;
    let Ok(mut f) = std::fs::File::open(path) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if f.seek(SeekFrom::Start(len.saturating_sub(WINDOW))).is_err() {
        return String::new();
    }
    let mut bytes = Vec::new();
    let _ = f.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Read a cargo build's progress from its log. The jobs ask cargo for its
/// progress line (`Building [===>  ] 78/79: crate`), which cargo redraws
/// with carriage returns; the last one is the current state. Returns `None`
/// until cargo has printed one.
pub fn build_progress(log: &str) -> Option<ProgressDto> {
    let line = &log[log.rfind("Building [")?..];
    let line = line.split(['\r', '\n']).next()?;
    let rest = line.split_once("] ")?.1;
    let (counts, names) = rest.split_once(':').unwrap_or((rest, ""));
    let (done, total) = counts.trim().split_once('/')?;
    let (done, total) = (done.parse().ok()?, total.parse().ok()?);
    // cargo lists what is compiling right now, e.g. `wgpu, ssx3-gfx(build)`
    let current = names.split(',').next().unwrap_or("").trim();
    Some(ProgressDto {
        done,
        total,
        label: if current.is_empty() {
            "Compiling".into()
        } else {
            format!("Compiling {current}")
        },
    })
}

/// The last `lines` lines of `text` as a terminal would show them: cargo's
/// progress line redraws itself with carriage returns, so only the last
/// non-empty segment of each line counts, and the progress line itself is
/// left out (it is shown as a bar).
pub fn clean_tail(text: &str, lines: usize) -> String {
    let mut out: Vec<&str> = text
        .lines()
        .map(|l| {
            l.rsplit('\r')
                .find(|part| !part.trim().is_empty())
                .unwrap_or("")
                .trim_end()
        })
        .filter(|l| !l.is_empty() && !l.trim_start().starts_with("Building ["))
        .rev()
        .take(lines)
        .collect();
    out.reverse();
    out.join("\n")
}

pub fn log_tail(path: &Path, lines: usize) -> String {
    clean_tail(&read_end(path), lines)
}

/// Environment that makes cargo print its progress line into a log file
/// (without a terminal it prints none).
pub const CARGO_PROGRESS_ENV: [(&str, &str); 2] = [
    ("CARGO_TERM_PROGRESS_WHEN", "always"),
    ("CARGO_TERM_PROGRESS_WIDTH", "80"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_progress_reads_cargos_last_progress_line() {
        let log = "building ssx3-custom with: ssx3-plugin-tricky\n   Compiling wgpu v31.0.1\n    Building [=>      ] 12/347: wgpu, cpal(build)      \r   Compiling ssx3-gfx v0.1.0\n    Building [===>    ] 78/347: ssx3-gfx              \r";
        assert_eq!(
            build_progress(log),
            Some(ProgressDto {
                done: 78,
                total: 347,
                label: "Compiling ssx3-gfx".into()
            })
        );
        assert_eq!(build_progress("   Compiling wgpu v31.0.1\n"), None);
    }

    #[test]
    fn log_tail_shows_what_a_terminal_would() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("job.log");
        std::fs::write(
            &path,
            "   Compiling a v1\n    Building [> ] 1/3: a   \r    Building [=> ] 2/3: b   \r   Compiling b v1\n    Building [==> ] 3/3: c   \r",
        )
        .unwrap();
        assert_eq!(log_tail(&path, 4), "   Compiling a v1\n   Compiling b v1");
        assert_eq!(log_tail(&dir.path().join("none.log"), 4), "");
    }
}
