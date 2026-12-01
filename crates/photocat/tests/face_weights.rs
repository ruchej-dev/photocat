//! M35.1: the weights are verified where the check has always happened — in front of a pass, before
//! the model is loaded — and a file that was cut short stops it with a sentence that names the file.
//!
//! The test lives with the integration tests rather than beside the module: it builds a models
//! folder of its own under the OS temp dir and clears it again, which the archive guard allows
//! here (`crates/*/tests/*.rs`) and not in the production sources.

use photocat_data::db;
use photocat_ml::faces::{FaceModel, MODEL_DIR};

fn temp_models(tag: &str) -> std::path::PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("photocat-{tag}-{}-{stamp}", std::process::id()))
}

#[test]
fn a_pass_refuses_a_truncated_face_weight_file() {
    let models = temp_models("faces-truncated-weights");
    let faces = models.join(MODEL_DIR);
    std::fs::create_dir_all(&faces).unwrap();
    // The names the downloads carry, present but a few bytes long: `check_model` hashes and refuses.
    for name in ["det.onnx", "rec.onnx"] {
        std::fs::write(faces.join(name), vec![0u8; 1024]).unwrap();
    }
    let settings = db::Settings {
        models_dir: models.clone(),
        ..db::Settings::default()
    };
    let text = match FaceModel::load(&settings, 1) {
        Ok(_) => panic!("a short weight file is accepted"),
        Err(e) => format!("{e:#}"),
    };
    assert!(
        text.contains("is damaged"),
        "the refusal hides the damage: {text}"
    );
    assert!(
        text.contains("det.onnx") || text.contains("rec.onnx"),
        "the refusal does not name the file: {text}"
    );
    assert!(text.contains("sha256"), "the refusal keeps no hash: {text}");
    // A file that is not there at all names the command that brings it back.
    std::fs::remove_file(faces.join("det.onnx")).unwrap();
    let text = match FaceModel::load(&settings, 1) {
        Ok(_) => panic!("a missing weight file is accepted"),
        Err(e) => format!("{e:#}"),
    };
    assert!(
        text.contains("missing"),
        "the refusal hides the gap: {text}"
    );
    assert!(text.contains("faces download --yes"), "no way out: {text}");
    std::fs::remove_dir_all(&models).unwrap();
}
