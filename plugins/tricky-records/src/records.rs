//! The records file: one line per event and rider, tab separated, beside
//! the memory card. An event's record is the best of its lines. Nothing here knows the game, so `rustc --test src/records.rs` runs
//! the tests without the engine.

/// The file's first line.
pub const HEADER: &str = "#tricky-records\t1";

/// What is kept for an event.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Record {
    /// `<plugin>/<event>`.
    pub event: String,
    /// "race" or "freestyle".
    pub kind: String,
    /// The event's name, for whoever shows the file.
    pub name: String,
    /// The best race time in milliseconds (races only).
    pub time_ms: Option<u32>,
    /// The highest score.
    pub score: Option<u32>,
    /// The best place, 1 for first.
    pub place: Option<u32>,
    /// How many finished runs.
    pub runs: u32,
    /// When the last one finished (seconds since 1970).
    pub last: u64,
    /// What kind of event more exactly ("Big Air"), where the game says.
    pub discipline: String,
    /// Who rode it ("Kaori"); empty in lines from before riders were kept.
    pub rider: String,
}

/// A finished run.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub event: String,
    pub kind: String,
    pub name: String,
    pub time_ms: Option<u32>,
    pub score: Option<u32>,
    pub when: u64,
    pub discipline: String,
    /// The rider's name; empty when it is not known.
    pub rider: String,
}

/// What a run improved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Improved {
    pub time: bool,
    pub score: bool,
}

fn field(text: &str) -> String {
    text.chars().map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c }).collect()
}

fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.parse().ok()
}

/// The records of a file's text. Lines it cannot read are left out: a file
/// from a later version loses what this one does not know, nothing more.
pub fn parse(text: &str) -> Vec<Record> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 8 || f[0].is_empty() {
                return None;
            }
            Some(Record {
                event: f[0].into(),
                kind: f[1].into(),
                name: f[2].into(),
                time_ms: number(f[3]),
                score: number(f[4]),
                place: number(f[5]),
                runs: number(f[6]).unwrap_or(0),
                last: number(f[7]).unwrap_or(0),
                // Columns of later versions: a file without them reads too.
                discipline: f.get(8).copied().unwrap_or("").into(),
                rider: f.get(9).copied().unwrap_or("").into(),
            })
        })
        .collect()
}

/// The file's text for these records.
pub fn format(records: &[Record]) -> String {
    let opt = |v: Option<u32>| v.map(|v| v.to_string()).unwrap_or_default();
    let mut out =
        format!("{HEADER}\n#event\tkind\tname\ttime_ms\tscore\tplace\truns\tlast\tdiscipline\trider\n");
    for r in records {
        out += &format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            field(&r.event),
            field(&r.kind),
            field(&r.name),
            opt(r.time_ms),
            opt(r.score),
            opt(r.place),
            r.runs,
            r.last,
            field(&r.discipline),
            field(&r.rider)
        );
    }
    out
}

/// A finished run goes into its rider's line for the event: a shorter time
/// and a higher score replace what was there, each on its own.
pub fn add(records: &mut Vec<Record>, run: &Run) -> Improved {
    let at = match records.iter().position(|r| r.event == run.event && r.rider == run.rider) {
        Some(at) => at,
        None => {
            records.push(Record { event: run.event.clone(), rider: run.rider.clone(), ..Record::default() });
            records.len() - 1
        }
    };
    let r = &mut records[at];
    let time = matches!((run.time_ms, r.time_ms), (Some(new), old) if old.map_or(true, |old| new < old));
    let score = matches!((run.score, r.score), (Some(new), old) if old.map_or(true, |old| new > old));
    if time {
        r.time_ms = run.time_ms;
    }
    if score {
        r.score = run.score;
    }
    r.kind = run.kind.clone();
    r.name = run.name.clone();
    r.discipline = run.discipline.clone();
    r.runs += 1;
    r.last = run.when;
    Improved { time, score }
}

/// The place of the run just added (1 for first): the best one is kept.
pub fn place(records: &mut [Record], event: &str, rider: &str, place: u32) -> bool {
    let Some(r) = records.iter_mut().find(|r| r.event == event && r.rider == rider) else {
        return false;
    };
    let better = place >= 1 && r.place.map_or(true, |old| place < old);
    if better {
        r.place = Some(place);
    }
    better
}

/// A race's time from the rider's clock: it counts 60 a second from the
/// start of the countdown, `countdown_ms` long.
pub fn race_time_ms(ticks: f32, countdown_ms: f32) -> Option<u32> {
    let ms = f64::from(ticks) * 1000.0 / 60.0 - f64::from(countdown_ms);
    (ticks.is_finite() && countdown_ms.is_finite() && ms > 0.0 && ms < 3.6e6).then(|| ms.round() as u32)
}

/// "3:52.41".
pub fn clock(ms: u32) -> String {
    format!("{}:{:02}.{:02}", ms / 60_000, ms / 1000 % 60, ms / 10 % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(event: &str, time: Option<u32>, score: Option<u32>) -> Run {
        Run { event: event.into(), kind: "race".into(), name: "Garibaldi".into(), time_ms: time, score, when: 7, ..Run::default() }
    }

    #[test]
    fn the_first_run_is_the_record() {
        let mut all = Vec::new();
        assert_eq!(add(&mut all, &run("tricky/garibaldi", Some(200_000), Some(500))), Improved { time: true, score: true });
        assert_eq!(all[0].time_ms, Some(200_000));
        assert_eq!((all[0].runs, all[0].last), (1, 7));
    }

    #[test]
    fn time_and_score_improve_each_on_their_own() {
        let mut all = Vec::new();
        add(&mut all, &run("a/b", Some(200_000), Some(500)));
        // slower, but more points
        assert_eq!(add(&mut all, &run("a/b", Some(210_000), Some(900))), Improved { time: false, score: true });
        // faster, fewer points
        assert_eq!(add(&mut all, &run("a/b", Some(190_000), Some(100))), Improved { time: true, score: false });
        assert_eq!((all[0].time_ms, all[0].score, all[0].runs), (Some(190_000), Some(900), 3));
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn a_run_without_a_time_keeps_the_time() {
        let mut all = Vec::new();
        add(&mut all, &run("a/b", Some(200_000), None));
        assert_eq!(add(&mut all, &run("a/b", None, Some(5))), Improved { time: false, score: true });
        assert_eq!(all[0].time_ms, Some(200_000));
    }

    #[test]
    fn events_are_kept_apart() {
        let mut all = Vec::new();
        add(&mut all, &run("a/b", Some(1), None));
        add(&mut all, &run("a/c", Some(2), None));
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn the_best_place_is_kept() {
        let mut all = Vec::new();
        add(&mut all, &run("a/b", Some(1), None));
        assert!(place(&mut all, "a/b", "", 3));
        assert!(!place(&mut all, "a/b", "", 5));
        assert!(place(&mut all, "a/b", "", 1));
        assert!(!place(&mut all, "a/b", "", 0));
        assert!(!place(&mut all, "x/y", "", 1));
        assert!(!place(&mut all, "a/b", "Mac", 1));
        assert_eq!(all[0].place, Some(1));
    }

    #[test]
    fn the_file_reads_back_as_written() {
        let mut all = Vec::new();
        add(&mut all, &Run { name: "Tab\there".into(), ..run("a/b", Some(123_456), Some(789)) });
        add(&mut all, &Run { kind: "freestyle".into(), ..run("a/c", None, Some(42)) });
        place(&mut all, "a/b", "", 2);
        let text = format(&all);
        assert!(text.starts_with(HEADER));
        let back = parse(&text);
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].name, "Tab here");
        assert_eq!((back[0].time_ms, back[0].score, back[0].place), (Some(123_456), Some(789), Some(2)));
        assert_eq!((back[1].time_ms, back[1].score, back[1].kind.as_str()), (None, Some(42), "freestyle"));
    }

    #[test]
    fn each_record_names_its_rider() {
        let mut all = Vec::new();
        let by = |rider: &str, time, score| Run { rider: rider.into(), discipline: "Big Air".into(), ..run("ssx3/ABA1:3", time, score) };
        add(&mut all, &by("Mac", Some(200_000), Some(500)));
        // Kaori has a line of her own; Mac's is not touched.
        add(&mut all, &by("Kaori", Some(210_000), Some(900)));
        add(&mut all, &by("Kaori", Some(205_000), Some(100)));
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].rider.as_str(), all[0].time_ms, all[0].score, all[0].runs), ("Mac", Some(200_000), Some(500), 1));
        assert_eq!((all[1].rider.as_str(), all[1].time_ms, all[1].score, all[1].runs), ("Kaori", Some(205_000), Some(900), 2));
        let back = parse(&format(&all));
        assert_eq!(back, all);
        assert_eq!(back[0].discipline, "Big Air");
    }

    #[test]
    fn a_file_without_the_later_columns_reads() {
        let back = parse("a/b\trace\tN\t5\t\t\t1\t9\n");
        assert_eq!((back[0].time_ms, back[0].rider.as_str(), back[0].discipline.as_str()), (Some(5), "", ""));
    }

    #[test]
    fn lines_it_cannot_read_are_left_out() {
        let text = format!("{HEADER}\nbroken line\n\ta\tb\t\t\t\t1\t2\na/b\trace\tN\t5\t\t\t1\t9\textra\n");
        let back = parse(&text);
        assert_eq!(back.len(), 1);
        assert_eq!((back[0].event.as_str(), back[0].time_ms), ("a/b", Some(5)));
    }

    #[test]
    fn the_clock_starts_after_the_countdown() {
        // measured: 14145 ticks at the finish, the results screen says 03:52
        let ms = race_time_ms(14145.0, 3333.334).unwrap();
        assert_eq!(ms / 1000, 232);
        assert_eq!(clock(ms), "3:52.41");
        assert_eq!(race_time_ms(100.0, 3333.0), None);
        assert_eq!(race_time_ms(f32::NAN, 3333.0), None);
    }
}
