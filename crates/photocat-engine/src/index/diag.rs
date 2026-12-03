//! Where the time of an index run went (M40.1): the diagnostics of `index --diag`.
//!
//! The report line of M32.2 names the phases — “videos: 2010 files (234.5 GiB) in 14301.8 s” — and
//! stops there. That is enough to know the pass is slow and not enough to know why: a video costs
//! seconds because the medium scatters its reads, because `ffprobe` reads a whole index, because
//! `ffmpeg` decodes a minute of film for one cover, or because the pass has three readers on a
//! sixteen-core machine. This module answers that, and only that.
//!
//! It is opt-in (`index --diag`) and it costs one clock read a file: the block is a page of numbers,
//! not a sentence for every run. What it keeps is bounded — the slowest [`SLOWEST`] files and the
//! first [`FAILURES`] failures — so a run of twenty thousand files stays a run and not a log.

use photocat_core::derive;
use photocat_core::i18n::{self, Lang};
use photocat_core::media::Reading;
use photocat_core::sysinfo;
use std::collections::BTreeMap;

use super::probe_sentence;

/// How many of the slowest files the block names.
pub const SLOWEST: usize = 10;

/// How many failures the block keeps: the count is honest for all of them, the text for these.
pub const FAILURES: usize = 20;

/// The constants of the run: everything about the machine, the folder and the choices that does
/// not change while the pass walks. Owned, so the writer's thread can hold it.
#[derive(Clone)]
pub(super) struct Facts {
    pub root: String,
    pub readers: usize,
    pub readers_forced: bool,
    pub choice: usize,
    pub threads: usize,
    pub machine: sysinfo::MachineFacts,
    pub medium: Option<Reading>,
    pub scattered: Option<Reading>,
    pub profile: derive::Profile,
    pub stored_algo: Option<String>,
    pub build_algo: &'static str,
    pub ffmpeg: String,
    pub os: &'static str,
}

/// What one container cost: the files of that class and their seconds.
#[derive(Default)]
struct Cost {
    files: usize,
    seconds: f64,
}

/// The accumulation of one pass, and the block it prints.
pub(super) struct Diag {
    facts: Facts,
    /// The files that were timed (a skipped file costs nothing and is not one of them).
    timed: usize,
    videos: usize,
    probe_s: f64,
    frame_s: f64,
    hash_s: f64,
    covers: usize,
    reused: usize,
    restarts: usize,
    containers: BTreeMap<&'static str, Cost>,
    slowest: Vec<(f64, String)>,
    failures: Vec<String>,
    failed: usize,
}

impl Diag {
    pub(super) fn new(facts: Facts) -> Diag {
        Diag {
            facts,
            timed: 0,
            videos: 0,
            probe_s: 0.0,
            frame_s: 0.0,
            hash_s: 0.0,
            covers: 0,
            reused: 0,
            restarts: 0,
            containers: BTreeMap::new(),
            slowest: Vec::new(),
            failures: Vec::new(),
            failed: 0,
        }
    }

    /// One finished file: its wall time and, for a video, the cost of its steps.
    pub(super) fn file(&mut self, path: &str, seconds: f64, video: Option<&derive::VideoInfo>) {
        self.timed += 1;
        if let Some(v) = video {
            self.videos += 1;
            self.probe_s += v.probe_s;
            self.frame_s += v.frame_s;
            self.hash_s += v.hash_s;
            if v.fresh {
                self.covers += 1;
            } else {
                self.reused += 1;
            }
            if v.restarted {
                self.restarts += 1;
            }
            let cost = self.containers.entry(v.container).or_default();
            cost.files += 1;
            cost.seconds += seconds;
        }
        self.slowest.push((seconds, path.to_string()));
        if self.slowest.len() > SLOWEST {
            // Ten rows is a page; the sort only runs when the page overflows.
            self.slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
            self.slowest.truncate(SLOWEST);
        }
    }

    /// A file the pass could not do its work on — hard (no row) or soft (a row without a preview).
    pub(super) fn failure(&mut self, text: String) {
        self.failed += 1;
        if self.failures.len() < FAILURES {
            self.failures.push(text);
        }
    }

    /// The block `index --diag` prints and the run row keeps.
    pub(super) fn block(&self, lang: Lang) -> String {
        let mut out = String::new();
        let mut line = |text: String| {
            out.push('\n');
            out.push_str(&text);
        };
        line(i18n::t(lang, "diagnostics").to_string());
        let f = &self.facts;
        line(i18n::fill(
            lang,
            "  host: {} · {} · {} RAM, {} available · ffmpeg {}",
            &[
                f.os.to_string(),
                i18n::count(lang, f.machine.cores, "core"),
                db_human(lang, f.machine.ram_total),
                db_human(lang, f.machine.ram_available),
                f.ffmpeg.clone(),
            ],
        ));
        line(self.readers_line(lang));
        line(i18n::fill(
            lang,
            "  medium: {}",
            &[probe_sentence(lang, f.medium.as_ref(), f.scattered.as_ref())],
        ));
        line(i18n::fill(
            lang,
            "  folder: {} · preview {} px · hash {} (stored {})",
            &[
                f.root.clone(),
                f.profile.side.to_string(),
                f.build_algo.to_string(),
                f.stored_algo.clone().unwrap_or_else(|| "—".to_string()),
            ],
        ));
        line(i18n::fill(
            lang,
            "  timed {}: videos {} · probe {} s · cover {} s · hash {} s · covers written {}, reused {}, from the start {}",
            &[
                i18n::count(lang, self.timed, "file"),
                self.videos.to_string(),
                secs(self.probe_s),
                secs(self.frame_s),
                secs(self.hash_s),
                self.covers.to_string(),
                self.reused.to_string(),
                self.restarts.to_string(),
            ],
        ));
        for (container, cost) in &self.containers {
            let per = cost.seconds / cost.files.max(1) as f64;
            line(i18n::fill(
                lang,
                "  {}: {}, {} s, {} s a file",
                &[
                    container.to_string(),
                    i18n::count(lang, cost.files, "file"),
                    secs(cost.seconds),
                    format!("{per:.2}"),
                ],
            ));
        }
        line(i18n::t(lang, "  slowest:").to_string());
        for (seconds, path) in &self.slowest {
            line(i18n::fill(
                lang,
                "    {} s  {}",
                &[format!("{seconds:.2}"), path.clone()],
            ));
        }
        if self.failed == 0 {
            line(i18n::t(lang, "  no failures").to_string());
        } else {
            line(i18n::fill(
                lang,
                "  failures: {}",
                &[self.failed.to_string()],
            ));
            for text in &self.failures {
                line(i18n::fill(lang, "    failure: {}", std::slice::from_ref(text)));
            }
        }
        out
    }

    /// The line about the readers: the number that ran, the number the budget allowed, and whether
    /// the number came from the medium or from the owner's `--readers`.
    fn readers_line(&self, lang: Lang) -> String {
        let f = &self.facts;
        if f.readers_forced {
            i18n::fill(
                lang,
                "  readers: {} of {} threads · forced, the medium would give {}",
                &[
                    f.readers.to_string(),
                    f.threads.to_string(),
                    f.choice.to_string(),
                ],
            )
        } else {
            i18n::fill(
                lang,
                "  readers: {} of {} threads · the medium gives {}",
                &[
                    f.readers.to_string(),
                    f.threads.to_string(),
                    f.choice.to_string(),
                ],
            )
        }
    }
}

fn secs(seconds: f64) -> String {
    format!("{seconds:.1}")
}

fn db_human(lang: Lang, bytes: u64) -> String {
    photocat_data::db::human_in(lang, bytes as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use photocat_core::derive::Profile;

    fn facts() -> Facts {
        Facts {
            root: "/mnt/photo".into(),
            readers: 3,
            readers_forced: false,
            choice: 3,
            threads: 12,
            machine: sysinfo::MachineFacts {
                cores: 16,
                ram_total: 16 << 30,
                ram_available: 8 << 30,
            },
            medium: Some(Reading {
                bytes: 16 << 20,
                seconds: 0.16,
            }),
            scattered: Some(Reading {
                bytes: (12 * 64) << 10,
                seconds: 0.25,
            }),
            profile: Profile::default(),
            stored_algo: Some("dct8/linux".into()),
            build_algo: "dct8/linux",
            ffmpeg: "ffmpeg version 6.1.1".into(),
            os: "linux",
        }
    }

    fn video(container: &'static str, frame: f64, fresh: bool) -> derive::VideoInfo {
        derive::VideoInfo {
            width: 1920,
            height: 1080,
            duration_s: 12.0,
            dhash: 7,
            sharpness: 1.0,
            thumb: "p/01/abc.jpg".into(),
            container,
            probe_s: 0.01,
            frame_s: frame,
            hash_s: 0.02,
            fresh,
            restarted: false,
        }
    }

    /// The block names the number that mattered: three readers of twelve, and the container the
    /// hours went into.
    #[test]
    fn the_block_names_the_readers_and_the_container() {
        let mut diag = Diag::new(facts());
        diag.file("/mnt/photo/a.MTS", 20.9, Some(&video("mpegts", 20.0, true)));
        diag.file("/mnt/photo/b.mp4", 0.2, Some(&video("mov/mp4", 0.1, true)));
        diag.file("/mnt/photo/c.jpg", 0.1, None);
        diag.failure("a video without a preview /mnt/photo/d.AVI: ffmpeg gave nothing".into());
        let block = diag.block(Lang::En);
        assert!(
            block.contains("3 of 12 threads"),
            "the readers against the budget: {block}"
        );
        assert!(block.contains("mpegts: 1 file, 20.9 s"), "{block}");
        assert!(block.contains("/mnt/photo/a.MTS"), "the slowest file: {block}");
        assert!(block.contains("timed 3 files"), "{block}");
        assert!(block.contains("failures: 1"), "{block}");
        assert!(block.contains("ffmpeg version 6.1.1"), "{block}");
        // The Russian block is translated, not the English one with Russian numbers.
        let ru = diag.block(Lang::Ru);
        assert!(ru.contains("диагностика"), "{ru}");
    }

    /// A pass with nothing to complain about says so instead of leaving a heading over nothing.
    #[test]
    fn a_clean_pass_has_no_failure_lines() {
        let mut diag = Diag::new(facts());
        diag.file("/mnt/photo/a.jpg", 0.1, None);
        let block = diag.block(Lang::En);
        assert!(block.contains("no failures"), "{block}");
        assert!(!block.contains("    failure:"), "{block}");
    }

    /// The bounds: a run of twenty thousand files keeps ten slowest and twenty failures.
    #[test]
    fn the_block_is_bounded() {
        let mut diag = Diag::new(facts());
        for i in 0..100 {
            diag.file(&format!("/mnt/photo/{i}.jpg"), i as f64, None);
            diag.failure(format!("failure {i}"));
        }
        assert_eq!(diag.slowest.len(), SLOWEST);
        assert_eq!(diag.failures.len(), FAILURES);
        assert_eq!(diag.failed, 100, "the count is honest for all of them");
        assert_eq!(diag.slowest[0].1, "/mnt/photo/99.jpg", "the slowest first");
    }
}
