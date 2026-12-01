//! What a photo looks like to the model: the one-decode analysis, the CLIP and SigLIP inputs.

use anyhow::{Context, Result};
use image::GenericImageView;
use std::path::Path;

use super::hash::{dhash_of, sharpness};
use super::preview::{load_oriented, load_oriented_bytes};

/// One decode per file: sizes, dHash, preview.
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    pub dhash: u64,
    pub sharpness: f32,
    pub thumb: String,
}

pub fn analyze_image(
    src: &Path,
    thumbs_dir: &Path,
    key: &str,
    max_side: u32,
) -> Result<ImageInfo> {
    // Read with the EXIF rotation applied: a phone portrait physically lies on its side, and
    // without `apply_orientation` the preview, dHash and sharpness would be computed from the
    // rotated frame. The sizes after the rotation are what the owner sees, so they go into the DB.
    analyze_frame(load_oriented(src)?, thumbs_dir, key, max_side)
}

/// The analysis of a photo from bytes already read (M32.1, M32.5): on Linux a JPEG is decoded at a
/// fraction of its pixels, which is all the preview, the dHash and the sharpness need; every other
/// file, and every other system, keeps the full decode.
pub fn analyze_bytes(
    bytes: &[u8],
    thumbs_dir: &Path,
    key: &str,
    max_side: u32,
) -> Result<ImageInfo> {
    #[cfg(target_os = "linux")]
    {
        let orientation = super::exif::orientation_from_bytes(bytes).unwrap_or(1);
        // A file libjpeg-turbo refuses (an eye of a corrupted JPEG that `image` tolerates) is not
        // an error of the pass: the full decode below says what is really wrong with it.
        if let Ok(Some((frame, size))) = super::preview::fast_frame_bytes(bytes, max_side, orientation)
        {
            return analyze_frame_at(frame, size, thumbs_dir, key, max_side);
        }
    }
    analyze_frame(load_oriented_bytes(bytes)?, thumbs_dir, key, max_side)
}

/// The analysis of a frame that is already decoded (M32.1): the index decodes the bytes it hashed
/// and hands the frame here, so one read serves the hash, the preview, the dHash and the sharpness.
pub fn analyze_frame(
    img: image::DynamicImage,
    thumbs_dir: &Path,
    key: &str,
    max_side: u32,
) -> Result<ImageInfo> {
    let (w, h) = img.dimensions();
    analyze_frame_at(img, (w, h), thumbs_dir, key, max_side)
}

/// The analysis of a frame that may be smaller than the photo it came from (M32.5): `size` is what
/// the row reports — the pixels of the original — while `img` is what the preview, the dHash and
/// the sharpness are computed from, and it is allowed to be a DCT-scaled fraction of the frame.
pub fn analyze_frame_at(
    img: image::DynamicImage,
    size: (u32, u32),
    thumbs_dir: &Path,
    key: &str,
    max_side: u32,
) -> Result<ImageInfo> {
    let (w, h) = size;
    let (fw, fh) = img.dimensions();
    let gray = img.to_luma8();
    let dhash = dhash_of(&gray);
    let scale = (max_side as f32 / fw.max(fh) as f32).min(1.0);
    let (nw, nh) = (
        (fw as f32 * scale).round().max(1.0) as u32,
        (fh as f32 * scale).round().max(1.0) as u32,
    );
    let small = img.resize_exact(nw, nh, image::imageops::FilterType::Triangle);
    // Sharpness over the same scaled frame that goes into the preview: cheap and comparable.
    let sharpness = sharpness(&small.to_luma8());
    let sub = &key[..2.min(key.len())];
    let dir = thumbs_dir.join(sub);
    std::fs::create_dir_all(&dir)?;
    let rel = format!("{sub}/{key}.jpg");
    let path = thumbs_dir.join(&rel);
    // The cached preview may come from an older version — without the EXIF rotation. Its
    // size is compared with the expected one and only then rewritten: the cache stays a cache,
    // and a phone portrait stops lying on its side without `--refresh` of the whole archive.
    let cached = image::ImageReader::open(&path)
        .ok()
        .and_then(|r| r.into_dimensions().ok());
    if cached != Some((nw, nh)) {
        // The preview is written into `<name>.part` and renamed when it is whole (M29.5), so a
        // killed run leaves no half JPEG that `files.thumb` would point at.
        let part = crate::atomic::part_path(&path);
        if let Err(e) = small
            .to_rgb8()
            .save_with_format(&part, image::ImageFormat::Jpeg)
        {
            crate::atomic::discard(&part);
            return Err(e).with_context(|| format!("writing the preview {}", path.display()));
        }
        crate::atomic::commit_part(&part, &path)?;
    }
    Ok(ImageInfo { width: w, height: h, dhash, sharpness, thumb: rel })
}

/// The CLIP input: two frames per photo — a centre crop and the whole frame with margins (letterbox).
///
/// The centre crop gives a large object, but on portrait and wide frames it cuts the context
/// off (white shelves without top or bottom read to CLIP as a sheet of paper). The whole
/// frame keeps the proportions, so `embed` averages the vectors: the model sees both the
/// detail and the surroundings. The preview is decoded once for both frames.
/// The layout is CHW with the model normalization.
pub fn clip_inputs(
    thumb: &Path,
    size: u32,
    norm: &ImageNorm,
) -> Result<(Vec<f32>, Vec<f32>)> {
    let img = image::ImageReader::open(thumb)?
        .with_guessed_format()?
        .decode()
        .with_context(|| format!("decoding the preview {}", thumb.display()))?
        .to_rgb8();
    let (w, h) = img.dimensions();
    let side = w.min(h).max(1);
    let (x0, y0) = ((w - side) / 2, (h - side) / 2);
    let crop = image::imageops::crop_imm(&img, x0, y0, side, side).to_image();
    let filter = norm.filter();
    let center = image::imageops::resize(&crop, size, size, filter);
    Ok((
        to_chw(&center, size, norm),
        to_chw(&letterbox_with(&img, size, filter), size, norm),
    ))
}

/// The SigLIP input: the whole frame is stretched into a `size` square (SigLIP has no centre crop).
/// No margins are added: processor_config.json describes a plain 224×224 resize.
pub fn squash_input(thumb: &Path, size: u32, norm: &ImageNorm) -> Result<Vec<f32>> {
    let img = image::ImageReader::open(thumb)?
        .with_guessed_format()?
        .decode()
        .with_context(|| format!("decoding the preview {}", thumb.display()))?
        .to_rgb8();
    let scaled = image::imageops::resize(&img, size, size, norm.filter());
    Ok(to_chw(&scaled, size, norm))
}

/// The preprocessing parameters: CLIP and SigLIP differ in mean/variance and in the filter.
#[derive(Clone, Copy, Debug)]
pub struct ImageNorm {
    pub mean: [f32; 3],
    pub std: [f32; 3],
    /// SigLIP was trained on a bicubic resize; the CLIP path stays bilinear so the vectors
    /// already computed do not have to be recomputed.
    pub cubic: bool,
}

impl ImageNorm {
    fn filter(self) -> image::imageops::FilterType {
        if self.cubic {
            image::imageops::FilterType::CatmullRom
        } else {
            image::imageops::FilterType::Triangle
        }
    }
}

/// The CLIP ViT-B/32 normalization (and that of its multilingual text tower).
pub const CLIP_NORM: ImageNorm = ImageNorm {
    mean: [0.481_454_7, 0.457_827_5, 0.408_210_7],
    std: [0.268_629_5, 0.261_302_6, 0.275_777_1],
    cubic: false,
};

/// The SigLIP normalization: mean/std 0.5 per processor_config.json.
pub const SIGLIP_NORM: ImageNorm = ImageNorm {
    mean: [0.5, 0.5, 0.5],
    std: [0.5, 0.5, 0.5],
    cubic: true,
};

/// The model normalization and the RGB → CHW layout.
fn to_chw(img: &image::RgbImage, size: u32, norm: &ImageNorm) -> Vec<f32> {
    let plane = (size * size) as usize;
    let mut out = vec![0f32; plane * 3];
    for y in 0..size {
        for x in 0..size {
            let px = img.get_pixel(x, y);
            let i = (y * size + x) as usize;
            for c in 0..3 {
                out[c * plane + i] = (px[c] as f32 / 255.0 - norm.mean[c]) / norm.std[c];
            }
        }
    }
    out
}

/// Fit the frame into a `size` square keeping the proportions; the margins take the mean colour.
/// The mean colour does not put a black frame into the picture that the archive does not have.
pub(super) fn letterbox(img: &image::RgbImage, size: u32) -> image::RgbImage {
    letterbox_with(img, size, image::imageops::FilterType::Triangle)
}

fn letterbox_with(
    img: &image::RgbImage,
    size: u32,
    filter: image::imageops::FilterType,
) -> image::RgbImage {
    let (w, h) = img.dimensions();
    let scale = (size as f32 / w.max(1) as f32).min(size as f32 / h.max(1) as f32);
    let nw = ((w as f32 * scale).round() as u32).clamp(1, size);
    let nh = ((h as f32 * scale).round() as u32).clamp(1, size);
    let small = image::imageops::resize(img, nw, nh, filter);
    let mut canvas = image::RgbImage::from_pixel(size, size, average_color(img));
    image::imageops::overlay(
        &mut canvas,
        &small,
        ((size - nw) / 2) as i64,
        ((size - nh) / 2) as i64,
    );
    canvas
}

/// The mean colour of the frame (over all pixels, without transparency).
fn average_color(img: &image::RgbImage) -> image::Rgb<u8> {
    let n = (img.width() as u64 * img.height() as u64).max(1);
    let mut sum = [0u64; 3];
    for px in img.pixels() {
        for c in 0..3 {
            sum[c] += px[c] as u64;
        }
    }
    image::Rgb([
        (sum[0] / n) as u8,
        (sum[1] / n) as u8,
        (sum[2] / n) as u8,
    ])
}

