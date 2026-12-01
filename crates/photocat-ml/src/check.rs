//! One check for every weight set the app has downloaded (M35.2): the CLIP tower this build runs
//! and the face model, when it is there.
//!
//! Settings → Models used to verify the CLIP weights alone, on the frame thread; the face weights
//! had a button of their own on the People screen, which M35.1 removed because the passes already
//! check them. One press now hashes both sets in one background thread — 218 MiB and 182 MiB, about
//! a third of a second on a warm page cache — and the answer names every model with its size. A set
//! that was never downloaded is skipped rather than failed: the face model is optional, and so is a
//! new CLIP model the owner has not fetched yet.

use crate::{embed, faces};
use photocat_data::db;
use std::time::Instant;

/// What one weight set said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetOutcome {
    /// Every file of the set is on disk and matches its sha256.
    Verified,
    /// The set was never downloaded: nothing was hashed, and that is not a failure.
    Absent,
    /// A file is missing or damaged. The text names the file and the command that brings it back.
    Failed(String),
}

/// One line of the report: the model, its size on disk and what the check said about it.
#[derive(Debug, Clone)]
pub struct SetReport {
    /// The name the interface shows — a translation key for CLIP, the model id for the faces.
    pub title: &'static str,
    /// The bytes of the files that are there; 0 for a set that is not downloaded.
    pub bytes: i64,
    pub outcome: SetOutcome,
}

/// The answer of one check over every weight set.
#[derive(Debug, Clone)]
pub struct CheckReport {
    /// The CLIP tower first, then the faces: the order the pane reads.
    pub sets: Vec<SetReport>,
    /// How long both sha256 passes took, seconds (M35.2 measured this, see `docs/ARCHITECTURE.md`).
    pub seconds: f64,
}

impl CheckReport {
    /// The first set that failed: its text names the file and the command that repairs it.
    pub fn failure(&self) -> Option<&str> {
        self.sets.iter().find_map(|s| match &s.outcome {
            SetOutcome::Failed(text) => Some(text.as_str()),
            _ => None,
        })
    }

    /// Whether anything was hashed at all — false when no set is downloaded.
    pub fn checked_any(&self) -> bool {
        self.sets.iter().any(|s| s.outcome != SetOutcome::Absent)
    }

    /// The sets whose sha256 matched, in the words of the report line.
    pub fn verified(&self) -> impl Iterator<Item = &SetReport> {
        self.sets
            .iter()
            .filter(|s| s.outcome == SetOutcome::Verified)
    }
}

/// Check every downloaded weight set. One thread, both hashes, one answer: nothing here touches the
/// database, the archive or the network.
pub fn check_all(settings: &db::Settings) -> CheckReport {
    let started = Instant::now();
    let clip = embed::active_entry(settings);
    let clip = if embed::model_present_in(&settings.models_dir, clip) {
        SetReport {
            title: clip.title,
            bytes: embed::model_bytes_in(&settings.models_dir, clip),
            outcome: verdict(embed::check_model_in(&settings.models_dir, clip)),
        }
    } else {
        SetReport {
            title: clip.title,
            bytes: 0,
            outcome: SetOutcome::Absent,
        }
    };
    let faces = if faces::model_present(settings) {
        SetReport {
            title: faces::MODEL_ID,
            bytes: faces::model_bytes(settings),
            outcome: verdict(faces::check_model(settings)),
        }
    } else {
        SetReport {
            title: faces::MODEL_ID,
            bytes: 0,
            outcome: SetOutcome::Absent,
        }
    };
    CheckReport {
        sets: vec![clip, faces],
        seconds: started.elapsed().as_secs_f64(),
    }
}

fn verdict(result: anyhow::Result<()>) -> SetOutcome {
    match result {
        Ok(()) => SetOutcome::Verified,
        // The chain, not just the last link: a read that failed says which file it failed on.
        Err(e) => SetOutcome::Failed(format!("{e:#}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A models folder that holds nothing is not a failure: the check says what is absent and
    /// leaves the verdict to the owner. (The folder is never created — the path is only stat'ed.)
    #[test]
    fn an_empty_models_folder_is_no_failure() {
        let settings = db::Settings {
            models_dir: std::env::temp_dir()
                .join(format!("photocat-check-empty-{}", std::process::id())),
            ..db::Settings::default()
        };
        let report = check_all(&settings);
        assert_eq!(report.sets.len(), 2, "a weight set left the report");
        assert!(
            report.sets.iter().all(|s| s.outcome == SetOutcome::Absent),
            "a set without weights is reported as something else: {:?}",
            report.sets
        );
        assert!(report.failure().is_none(), "an absent set counts as damage");
        assert!(!report.checked_any(), "nothing was hashed, yet a set claims it was");
        assert_eq!(report.verified().count(), 0);
    }

    /// M35.2 (measurement): the check hashes the CLIP tower and the face model in one thread —
    /// 218 + 182 MiB. Ignored: it needs the downloaded weights and it measures the machine.
    #[test]
    #[ignore = "needs the downloaded weights and measures the machine"]
    fn hashing_both_weight_sets_takes() {
        let settings = db::Settings::default();
        if !embed::model_present(&settings) || !faces::model_present(&settings) {
            println!(
                "the weights are not in {}: nothing to measure",
                settings.models_dir.display()
            );
            return;
        }
        let first = check_all(&settings);
        let second = check_all(&settings);
        println!(
            "both sets: {:.3} s first, {:.3} s second",
            first.seconds, second.seconds
        );
        for set in &second.sets {
            println!(
                "  {} · {:.1} MiB · {:?}",
                set.title,
                set.bytes as f64 / (1024.0 * 1024.0),
                set.outcome
            );
        }
    }
}
