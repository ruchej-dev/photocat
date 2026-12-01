//! The machine learning of photocat (ADR 0055): CLIP embeddings, faces, OCR and the labelled
//! check. `ort` and `tokenizers` live here alone; nothing here knows about the window.

pub mod check;
pub mod embed;
pub mod eval;
pub mod faces;
pub mod ocr;
