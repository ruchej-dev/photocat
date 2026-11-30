//! The report of an integrity pass (M27.6, step 5): the verdict, the status line and the text
//! the CLI prints, kept together with the paths the pass was made for.

use photocat_data::db;
use photocat_core::i18n::{self, t};
use crate::screens::integrity::IntegrityJob;
use photocat_engine::verify;
use std::path::PathBuf;

/// The finished result of a pass: it keeps both the report and the paths it was made for.
pub(crate) enum IntegrityOutcome {
    Verify {
        a: PathBuf,
        b: PathBuf,
        report: verify::Report,
    },
    Manifest {
        root: PathBuf,
        out: PathBuf,
        stats: verify::ManifestStats,
    },
    Check {
        root: PathBuf,
        file: PathBuf,
        report: verify::CheckReport,
    },
}

impl IntegrityOutcome {
    pub(crate) fn job(&self) -> IntegrityJob {
        match self {
            IntegrityOutcome::Verify { .. } => IntegrityJob::Verify,
            IntegrityOutcome::Manifest { .. } => IntegrityJob::Manifest,
            IntegrityOutcome::Check { .. } => IntegrityJob::Check,
        }
    }

    /// The pass was stopped by "Stop": some files were not checked, and that is not "matched".
    pub(crate) fn cancelled(&self) -> bool {
        match self {
            IntegrityOutcome::Verify { report, .. } => report.cancelled,
            IntegrityOutcome::Manifest { stats, .. } => stats.cancelled,
            IntegrityOutcome::Check { report, .. } => report.cancelled,
        }
    }

    /// Everything matched or the file was written. A cancel and a read error are not success.
    pub(crate) fn identical(&self) -> bool {
        match self {
            IntegrityOutcome::Verify { report, .. } => report.identical(),
            IntegrityOutcome::Manifest { stats, .. } => stats.written,
            IntegrityOutcome::Check { report, .. } => report.identical(),
        }
    }

    /// One line of verdict for the screen: in words, without guesses.
    pub(crate) fn verdict(&self, lang: i18n::Lang) -> String {
        match self {
            IntegrityOutcome::Verify { report, .. } => {
                if report.cancelled {
                    t(lang, "comparison stopped: not everything was checked").into()
                } else if report.identical() {
                    t(lang, "the copies match").into()
                } else {
                    i18n::fill(
                        lang,
                        "differences found: only in A {}, only in B {}, size {}, content {}, errors {}",
                        &[
                            report.only_a.len().to_string(),
                            report.only_b.len().to_string(),
                            report.size_diff.len().to_string(),
                            report.content_diff.len().to_string(),
                            report.errors().to_string(),
                        ],
                    )
                }
            }
            IntegrityOutcome::Manifest { stats, out, .. } => {
                if stats.written {
                    i18n::fill(
                        lang,
                        "manifest written: {} ({}) → {}",
                        &[
                            i18n::count(lang, stats.files, "file"),
                            db::human_in(lang, stats.bytes as i64),
                            out.display().to_string(),
                        ],
                    )
                } else if stats.cancelled {
                    t(lang, "manifest not written: the pass was stopped").into()
                } else {
                    i18n::fill(
                        lang,
                        "{}: {} {}",
                        &[
                            t(lang, "manifest not written").to_string(),
                            t(lang, "errors").to_string(),
                            stats.errors.to_string(),
                        ],
                    )
                }
            }
            IntegrityOutcome::Check { report, .. } => {
                if report.cancelled {
                    t(lang, "check stopped: not everything was checked").into()
                } else if report.identical() {
                    t(lang, "the folder matches the manifest").into()
                } else {
                    i18n::fill(
                        lang,
                        "the folder differs from the manifest: changed {}, missing in the folder {}, missing in the manifest {}, errors {}",
                        &[
                            report.changed.len().to_string(),
                            report.missing.len().to_string(),
                            report.extra.len().to_string(),
                            report.errors().to_string(),
                        ],
                    )
                }
            }
        }
    }

    /// The report text — the same `verify` functions the CLI prints.
    pub(crate) fn report(&self, all: bool) -> String {
        match self {
            IntegrityOutcome::Verify { a, b, report } => verify::verify_report(a, b, report, all),
            IntegrityOutcome::Manifest { root, out, stats } => {
                verify::manifest_report(root, Some(out), stats)
            }
            IntegrityOutcome::Check { root, file, report } => {
                verify::check_report(file, root, report, all)
            }
        }
    }

    pub(crate) fn status(&self, lang: i18n::Lang) -> String {
        let verdict = self.verdict(lang);
        let seconds = format!("{:.1}", self.seconds());
        match self {
            IntegrityOutcome::Verify { report, .. } => i18n::fill(
                lang,
                "{}; A {}, B {}; {} s",
                &[
                    verdict,
                    report.files_a.to_string(),
                    report.files_b.to_string(),
                    seconds,
                ],
            ),
            IntegrityOutcome::Manifest { .. } => {
                i18n::fill(lang, "{}, {} s", &[verdict, seconds])
            }
            IntegrityOutcome::Check { report, .. } => i18n::fill(
                lang,
                "{}; {} same; {} s",
                &[verdict, report.same.to_string(), seconds],
            ),
        }
    }

    /// The duration of the pass, whatever it was.
    fn seconds(&self) -> f64 {
        match self {
            IntegrityOutcome::Verify { report, .. } => report.seconds,
            IntegrityOutcome::Manifest { stats, .. } => stats.seconds,
            IntegrityOutcome::Check { report, .. } => report.seconds,
        }
    }

}

