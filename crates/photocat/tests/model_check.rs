//! M35.2: one check of every downloaded weight set. The window asks for it on a press, and the
//! answer names each model, its size and what the sha256 said — a damaged file carries the command
//! that brings it back.
//!
//! The test lives with the integration tests rather than beside the module: it builds a models
//! folder of its own under the OS temp dir and clears it again, which the archive guard allows here
//! (`crates/*/tests/*.rs`) and not in the production sources.

use photocat_data::db;
use photocat_ml::check::{check_all, SetOutcome};
use photocat_ml::embed;
use photocat_ml::faces::MODEL_DIR;

fn temp_models(tag: &str) -> std::path::PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("photocat-{tag}-{}-{stamp}", std::process::id()))
}

#[test]
fn one_check_names_every_set_and_the_way_out_of_a_damaged_file() {
    let models = temp_models("both-weight-sets");
    let settings = db::Settings {
        models_dir: models.clone(),
        ..db::Settings::default()
    };
    // Both sets on disk, every file a few bytes long: the sha256 cannot match the catalogue's.
    let entry = embed::active_entry(&settings);
    let clip = models.join(entry.dir);
    std::fs::create_dir_all(&clip).unwrap();
    for f in entry.files {
        std::fs::write(clip.join(f.name), vec![0u8; 1024]).unwrap();
    }
    let faces = models.join(MODEL_DIR);
    std::fs::create_dir_all(&faces).unwrap();
    for name in ["det.onnx", "rec.onnx"] {
        std::fs::write(faces.join(name), vec![0u8; 1024]).unwrap();
    }
    let report = check_all(&settings);
    assert_eq!(report.sets.len(), 2, "a weight set left the report");
    assert!(
        report.sets.iter().all(|s| matches!(s.outcome, SetOutcome::Failed(_))),
        "a short weight file was accepted: {:?}",
        report.sets
    );
    assert!(
        report.sets[0].bytes > 0 && report.sets[1].bytes > 0,
        "the report keeps no size: {:?}",
        report.sets
    );
    let clip_text = report.failure().expect("the CLIP damage is not reported");
    assert!(
        clip_text.contains(entry.files[0].name) && clip_text.contains("models download --id"),
        "the CLIP verdict names neither the file nor the way out: {clip_text}"
    );
    let face_text = match &report.sets[1].outcome {
        SetOutcome::Failed(text) => text.clone(),
        other => panic!("the face set is not reported as damaged: {other:?}"),
    };
    assert!(
        face_text.contains("det.onnx") && face_text.contains("faces download --yes"),
        "the face verdict names neither the file nor the way out: {face_text}"
    );
    // The face model is optional: without it the check skips the set instead of failing.
    std::fs::remove_dir_all(&faces).unwrap();
    let report = check_all(&settings);
    assert_eq!(
        report.sets[1].outcome,
        SetOutcome::Absent,
        "a missing face model is not skipped: {:?}",
        report.sets[1]
    );
    std::fs::remove_dir_all(&models).unwrap();
}
