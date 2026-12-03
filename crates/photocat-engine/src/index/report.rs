//! What a finished index pass reports (M32.2, M40.1): the phase numbers, the one line the CLI
//! prints and the runs row keeps, and the sentences about the medium.
//!
//! Split out of `index/mod.rs` when the diagnostics of M40.1 pushed that file over the module
//! budget: a report is a thing of its own, and the pass is easier to read without it.

use photocat_core::i18n::{self, Lang};
use photocat_core::sysinfo;

use photocat_data::db;

/// What one phase of a pass did (M32.2): photos then videos for the index.
#[derive(Clone, Debug)]
pub struct PhaseStats {
    /// The stable key of the phase in the run row's `phases` (`photos`, `videos`).
    pub key: &'static str,
    /// The phase's word for the report, already translated.
    pub label: String,
    /// The files the phase finished with — indexed, unchanged or failed.
    pub files: usize,
    pub bytes: i64,
    pub seconds: f64,
}

pub struct Stats {
    pub total: usize,
    pub indexed: usize,
    /// Files with the same path, size and mtime: the content was not read again.
    pub skipped: usize,
    pub errors: usize,
    /// Photos bigger than one worker's share of the budget: they keep the streaming path (M32.1).
    pub streamed: usize,
    /// The catalogue was re-read because its hashes came from another algorithm (M32.5).
    pub rehashed: bool,
    /// How fast the folder read and how many readers that gave (M32.3); `None` — not measured.
    pub medium: Option<(photocat_core::media::Reading, usize)>,
    /// Where the time went, in the words of the diagnostics (M40.1): `None` — the pass was not
    /// asked for one. The block starts with a newline of its own, so the report line stays one
    /// line and the block reads as a block.
    pub diag: Option<String>,
    /// What each phase of the pass did, in the order it ran (M32.2).
    pub phases: Vec<PhaseStats>,
    pub bytes: i64,
    pub seconds: f64,
    /// The pass was stopped by the owner: the remaining files were not processed.
    pub cancelled: bool,
    /// The memory the pass held and the time its workers waited for it (M30.2).
    pub spend: sysinfo::Spend,
    /// The language of the report (M21.6): the caller sets it before printing; English by default.
    pub lang: Lang,
}

impl std::fmt::Display for Stats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let prefix = i18n::t(
            self.lang,
            if self.cancelled {
                "stopped: "
            } else {
                ""
            },
        );
        let body = i18n::fill(
            self.lang,
            "indexed {}/{} files ({}), unchanged {}, errors {}, {} s",
            &[
                self.indexed.to_string(),
                self.total.to_string(),
                db::human_in(self.lang, self.bytes),
                self.skipped.to_string(),
                self.errors.to_string(),
                format!("{:.1}", self.seconds),
            ],
        );
        write!(f, "{prefix}{body}")?;
        for ph in &self.phases {
            // The phases of M32.2 with their own seconds and bytes, so the report says where the
            // time went without opening the window.
            f.write_str(&i18n::fill(
                self.lang,
                " · {}: {} ({}) in {} s",
                &[
                    ph.label.clone(),
                    i18n::count(self.lang, ph.files, "file"),
                    db::human_in(self.lang, ph.bytes),
                    format!("{:.1}", ph.seconds),
                ],
            ))?;
        }
        if let Some((reading, readers)) = &self.medium {
            // The number the readers were chosen by, so “slow” has a measurement behind it.
            f.write_str(" · ")?;
            f.write_str(&media_sentence(self.lang, reading, *readers))?;
        }
        if self.rehashed {
            // The one line that explains why a run that used to take a second took minutes: every
            // file was decoded because the hashes of this build differ from the stored ones.
            f.write_str(i18n::t(
                self.lang,
                " · the hashes changed: every file was read again",
            ))?;
        }
        if self.streamed > 0 {
            // Said out loud: these files were read twice, and the number is the reason the run's
            // read count is not the file count (M32.1).
            f.write_str(&i18n::fill(
                self.lang,
                " ({} read twice: larger than one worker's share)",
                &[self.streamed.to_string()],
            ))?;
        }
        f.write_str(&self.spend.note(self.lang))?;
        if let Some(block) = &self.diag {
            // M40.1: the numbers behind the line, in the same words the run row keeps.
            f.write_str(block)?;
        }
        Ok(())
    }
}

/// A rate for the owner: "2.3 GiB/s", in the language of the report.
pub fn media_rate(lang: Lang, bytes_per_second: f64) -> String {
    i18n::fill(
        lang,
        "{}/s",
        &[db::human_in(lang, bytes_per_second.max(0.0) as i64)],
    )
}

/// The two readings of a medium in one sentence (M40.1): how it streams a sample and how it answers
/// scattered reads. The first number is the one ADR 0062 chose the readers by; the second is the one
/// a pass lives with, and the two are far apart on a spinning disk, a fragmented volume and a share
/// with a round trip.
pub fn probe_sentence(
    lang: Lang,
    stream: Option<&photocat_core::media::Reading>,
    scattered: Option<&photocat_core::media::Reading>,
) -> String {
    let rate = |r: Option<&photocat_core::media::Reading>| {
        r.map(|x| media_rate(lang, x.bps()))
            .unwrap_or_else(|| "—".to_string())
    };
    i18n::fill(
        lang,
        "{} streaming · {} scattered",
        &[rate(stream), rate(scattered)],
    )
}

/// The one sentence about the measured medium (M32.3), shared by the run's row and by the report.
pub fn media_sentence(lang: Lang, reading: &photocat_core::media::Reading, readers: usize) -> String {
    i18n::fill(
        lang,
        "the medium reads {} · {}",
        &[
            media_rate(lang, reading.bps()),
            i18n::count(lang, readers, "thread"),
        ],
    )
}

