//! The report lines of the two CLIP passes (M31.1): the types the CLI and the window print, and
//! the row each pass leaves. They live here so `tags.rs` stays the pass itself.

use photocat_core::i18n::{self, Lang};
use photocat_data::db;

pub struct EmbedStats {
    pub model: &'static str,
    pub total: usize,
    pub computed: usize,
    pub skipped: usize,
    /// Files the pass did not take because their catalog has tags off (M26.9).
    pub pass_skipped: usize,
    pub errors: usize,
    pub seconds: f64,
    pub model_bytes: i64,
    /// The pass was stopped by the owner: the remaining files are left for next time.
    pub cancelled: bool,
    /// The language of the report (M21.6): the caller sets it before printing; English by default.
    pub lang: Lang,
}

impl std::fmt::Display for EmbedStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let prefix = i18n::t(
            self.lang,
            if self.cancelled {
                "stopped: "
            } else {
                ""
            },
        );
        let text = i18n::fill(
            self.lang,
            "CLIP ({}): {}computed {}/{}, skipped {}, errors {}, {} s, model {}",
            &[
                self.model.to_string(),
                prefix.to_string(),
                self.computed.to_string(),
                self.total.to_string(),
                self.skipped.to_string(),
                self.errors.to_string(),
                format!("{:.1}", self.seconds),
                db::human_in(self.lang, self.model_bytes),
            ],
        );
        f.write_str(&text)?;
        if self.pass_skipped > 0 {
            let note = i18n::fill(
                self.lang,
                " ({} skipped — their folders have tags off)",
                &[self.pass_skipped.to_string()],
            );
            f.write_str(&note)?;
        }
        Ok(())
    }
}

/// The row the `embed` pass leaves (M31.1): the report line is the same sentence the CLI prints.
pub(super) fn embed_end(stats: &EmbedStats) -> db::runs::End {
    db::runs::End {
        total: stats.total as i64,
        done: stats.computed as i64,
        skipped: stats.skipped as i64,
        errors: stats.errors as i64,
        bytes: 0,
        seconds: stats.seconds,
        phases: vec![("total", stats.seconds)],
        outcome: if stats.cancelled {
            db::runs::Outcome::Stopped
        } else {
            db::runs::Outcome::Done
        },
        detail: stats.to_string(),
    }
}

pub struct RetagStats {
    pub model: &'static str,
    pub total: usize,
    pub tagged: usize,
    /// Vectors the pass left alone because their catalog has tags off (M26.9).
    pub pass_skipped: usize,
    pub seconds: f64,
    /// The language of the report (M21.6): the caller sets it before printing; English by default.
    pub lang: Lang,
}

impl std::fmt::Display for RetagStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = i18n::fill(
            self.lang,
            "tags ({}): recomputed {}/{}, {} s",
            &[
                self.model.to_string(),
                self.tagged.to_string(),
                self.total.to_string(),
                format!("{:.1}", self.seconds),
            ],
        );
        f.write_str(&text)?;
        if self.pass_skipped > 0 {
            let note = i18n::fill(
                self.lang,
                " ({} skipped — their folders have tags off)",
                &[self.pass_skipped.to_string()],
            );
            f.write_str(&note)?;
        }
        Ok(())
    }
}

/// The row the `retag` pass leaves (M31.1).
pub(super) fn retag_end(stats: &RetagStats) -> db::runs::End {
    db::runs::End {
        total: stats.total as i64,
        done: stats.tagged as i64,
        skipped: stats.pass_skipped as i64,
        phases: vec![("total", stats.seconds)],
        seconds: stats.seconds,
        detail: stats.to_string(),
        ..db::runs::End::default()
    }
}
