#![allow(dead_code)]
//! Metadata extraction: sha256, perceptual dHash, EXIF (date, GPS, camera), previews, video
//! probes, the OCR input and the CLIP inputs. Split by subject (M27.8): `hash`, `exif`,
//! `preview`, `video`, `text`, `vision`; the public surface is re-exported below.

mod exif;
mod hash;
mod preview;
mod text;
mod video;
mod vision;

#[cfg(test)]
mod tests;

pub use exif::*;
pub use hash::*;
pub use preview::*;
pub use text::*;
pub use video::*;
pub use vision::*;

use std::path::Path;

pub const IMG_EXT: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "avif",
];
pub const VID_EXT: &[&str] = &["mp4", "mov", "avi", "mkv", "m4v", "3gp", "webm", "mts"];

pub fn kind_of(p: &Path) -> Option<&'static str> {
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
    if IMG_EXT.contains(&ext.as_str()) {
        Some("image")
    } else if VID_EXT.contains(&ext.as_str()) {
        Some("video")
    } else {
        None
    }
}
