//! Previews and frames: a scaled preview in the cache and a fast frame for the viewer.

use anyhow::{Context, Result};
use image::GenericImageView;
use std::path::{Path, PathBuf};

/// The preview profile (M33.1): the size of the long side and the JPEG quality are settings, not
/// a constant in the indexer, and together they name a folder of the cache — `thumbs/320-q75/…`.
///
/// A profile is a folder rather than a rewrite in place: changing either number starts a new set
/// of previews beside the old one, the rows that still name the old one keep showing, and the
/// owner drops what is no longer wanted with “Clear the previews” (one profile or all).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    /// The long side of a preview, px.
    pub side: u32,
    /// The JPEG quality, 60–90 (ADR 0007, amendment of M33.1).
    pub quality: u8,
}

impl Default for Profile {
    fn default() -> Self {
        Profile { side: 320, quality: 75 }
    }
}

impl Profile {
    /// The sides the settings offer; `Auto` resolves to 320 × the screen scale, which is one of
    /// these on every usual scale (1.0, 1.25, 1.5, 2.0).
    pub const SIDES: [u32; 4] = [256, 320, 480, 640];
    /// The quality range the settings allow.
    pub const QUALITY: std::ops::RangeInclusive<u8> = 60..=90;

    pub fn new(side: u32, quality: u8) -> Self {
        Profile {
            side: side.clamp(64, 2048),
            quality: quality.clamp(*Self::QUALITY.start(), *Self::QUALITY.end()),
        }
    }

    /// The name of the cache folder: `320-q75`.
    pub fn name(self) -> String {
        format!("{}-q{}", self.side, self.quality)
    }

    /// The preview of `key` relative to the cache root: `<profile>/<2 chars>/<key>.jpg`.
    pub fn rel(self, key: &str) -> String {
        let sub = &key[..2.min(key.len())];
        format!("{}/{sub}/{key}.jpg", self.name())
    }

    pub fn path(self, thumbs_dir: &Path, key: &str) -> PathBuf {
        thumbs_dir.join(self.rel(key))
    }
}

/// The frame scaled into the profile's square: the long side is at most `side`, the proportions are
/// kept and a preview is never upscaled.
pub(super) fn fit(img: &image::DynamicImage, side: u32) -> ((u32, u32), image::RgbImage) {
    let (w, h) = img.dimensions();
    let scale = (side as f32 / w.max(h).max(1) as f32).min(1.0);
    let nw = (w as f32 * scale).round().max(1.0) as u32;
    let nh = (h as f32 * scale).round().max(1.0) as u32;
    let small = img
        .resize_exact(nw, nh, image::imageops::FilterType::Triangle)
        .to_rgb8();
    ((nw, nh), small)
}

/// A JPEG at the profile's quality. The bytes written into the cache and the bytes the settings
/// line measures are the same ones (M33.1), so the estimate cannot drift from the cache.
pub fn encode_jpeg(img: &image::RgbImage, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
        .encode_image(img)
        .context("encoding a preview")?;
    Ok(out)
}

/// Save a scaled preview into the cache. Returns the preview file name relative to the cache.
pub fn save_thumb(src: &Path, thumbs_dir: &Path, key: &str, profile: Profile) -> Result<String> {
    let img = image::ImageReader::open(src)?
        .with_guessed_format()?
        .decode()
        .with_context(|| format!("decoding {}", src.display()))?;
    let (_, small) = fit(&img, profile.side);
    let rel = profile.rel(key);
    let path = thumbs_dir.join(&rel);
    if !path.exists() {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_preview(&path, &small, profile.quality)?;
    }
    Ok(rel)
}

/// One preview file, written into `<name>.part` and renamed when it is whole: a killed run leaves
/// no preview that looks complete (M29.5).
pub(super) fn write_preview(path: &Path, small: &image::RgbImage, quality: u8) -> Result<()> {
    let bytes = encode_jpeg(small, quality)?;
    let part = crate::atomic::part_path(path);
    if let Err(e) = std::fs::write(&part, bytes) {
        crate::atomic::discard(&part);
        return Err(e).with_context(|| format!("writing the preview {}", path.display()));
    }
    crate::atomic::commit_part(&part, path)
}

/// The JPEG a photo would get under `profile`, without writing anything (M33.1): the settings line
/// measures twenty photos so that the estimate of the whole cache is a measurement, not a guess.
pub fn preview_bytes(src: &Path, profile: Profile) -> Result<Vec<u8>> {
    let bytes = std::fs::read(src)?;
    preview_bytes_of(&bytes, profile)
}

/// The same from bytes already read.
pub fn preview_bytes_of(bytes: &[u8], profile: Profile) -> Result<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        let orientation = exif_orientation_bytes(bytes).unwrap_or(1);
        if let Ok(Some((frame, _))) = fast_frame_bytes(bytes, profile.side, orientation) {
            let (_, small) = fit(&frame, profile.side);
            return encode_jpeg(&small, profile.quality);
        }
    }
    let frame = load_oriented_bytes(bytes)?;
    let (_, small) = fit(&frame, profile.side);
    encode_jpeg(&small, profile.quality)
}

/// The EXIF orientation from bytes already in memory.
pub fn exif_orientation_bytes(bytes: &[u8]) -> Option<u8> {
    let r = exif::Reader::new();
    let exif = r
        .read_from_container(&mut std::io::Cursor::new(bytes))
        .ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)
        .map(|v| v as u8)
}

pub fn thumb_path(thumbs_dir: &Path, rel: &str) -> PathBuf {
    thumbs_dir.join(rel)
}


/// Decode a photo with the EXIF rotation applied: everything that looks for coordinates (faces,
/// OCR) must see the frame the way a person does.
pub fn load_oriented(src: &Path) -> Result<image::DynamicImage> {
    decode_oriented(image::ImageReader::open(src)?.with_guessed_format()?)
}

/// The same decode from bytes already in memory (M32.1): the index hashed those bytes, so the
/// frame is decoded from them instead of reading the file a second time.
pub fn load_oriented_bytes(bytes: &[u8]) -> Result<image::DynamicImage> {
    decode_oriented(image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?)
}

fn decode_oriented<R>(reader: image::ImageReader<R>) -> Result<image::DynamicImage>
where
    R: std::io::BufRead + std::io::Seek,
{
    use image::ImageDecoder;
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut img = image::DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(img)
}

/// The pixel size from the header alone, without decoding the frame (M30.2): a pass reserves the
/// memory of a photo before it decodes it, and the header is a few hundred bytes.
pub fn image_dimensions(src: &Path) -> Option<(u32, u32)> {
    let (w, h) = image::ImageReader::open(src)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    (w > 0 && h > 0).then_some((w, h))
}

/// The pixel size from the first bytes of a file (M32.1): the budget is asked for the frame
/// before the rest of the file is read, so the reservation is the same as it was with a header
/// read of its own. A header that does not fit in the given bytes answers `None`, and the caller
/// reserves the reference frame instead.
pub fn dimensions_from_head(head: &[u8]) -> Option<(u32, u32)> {
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(head))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    (w > 0 && h > 0).then_some((w, h))
}

/// A fast frame for the full-screen viewer: a JPEG is decoded downscaled straight away
/// through libjpeg-turbo (Linux), the EXIF rotation is applied afterwards. Other formats
/// and platforms go through `load_oriented` + `thumbnail`.
pub fn fast_view(src: &Path, max_side: u32) -> Result<(usize, usize, Vec<u8>)> {
    #[cfg(target_os = "linux")]
    if let Ok(frame) = fast_jpeg(src, max_side) {
        return Ok(frame);
    }
    let img = load_oriented(src)?.thumbnail(max_side, max_side).to_rgba8();
    Ok((
        img.width() as usize,
        img.height() as usize,
        img.into_raw(),
    ))
}

/// TurboJPEG DCT scaling: for a 108 MP photo 1/4 gives 3008 px in ~0.5 s instead of a full
/// decode of 12 032×9 024 and a later resize (~1.3 s).
#[cfg(target_os = "linux")]
fn fast_jpeg(src: &Path, max_side: u32) -> Result<(usize, usize, Vec<u8>)> {
    use turbojpeg::{Decompressor, PixelFormat, ScalingFactor};
    let data = std::fs::read(src)?;
    let mut d = Decompressor::new()?;
    let head = d.read_header(&data)?;
    let factor = dct_factor(head.width.max(head.height), max_side).unwrap_or(ScalingFactor::ONE);
    d.set_scaling_factor(factor)?;
    let scaled = head.scaled(factor);
    let mut img = turbojpeg::Image {
        pixels: vec![0u8; scaled.width * scaled.height * 4],
        width: scaled.width,
        pitch: scaled.width * 4,
        height: scaled.height,
        format: PixelFormat::RGBA,
    };
    d.decompress(&data, img.as_deref_mut())?;
    let orientation = exif_orientation(src).unwrap_or(1);
    Ok(orient_rgba(scaled.width, scaled.height, img.pixels, orientation))
}

/// The DCT scale that makes a frame at most `max_side` px on the long side, or `None` when even
/// the cheapest scaling is not cheaper than the full decode (a frame already small): the viewer
/// falls back to `ScalingFactor::ONE`, the index to the full decode (M32.5).
#[cfg(target_os = "linux")]
fn dct_factor(long: usize, max_side: u32) -> Option<turbojpeg::ScalingFactor> {
    let target = max_side.max(64) as usize;
    if long / 8 >= target {
        Some(turbojpeg::ScalingFactor::new(1, 8))
    } else if long / 4 >= target {
        Some(turbojpeg::ScalingFactor::new(1, 4))
    } else if long / 2 >= target {
        Some(turbojpeg::ScalingFactor::new(1, 2))
    } else {
        None
    }
}

/// A JPEG decoded straight to a fraction of its pixels (M32.5): a 12 MP frame reaches the index as
/// 750 px, which is more than the 320 px preview, the 8×8 dHash and the 512 px sharpness can use.
///
/// `None` when the frame is small enough that the DCT saves nothing — the caller decodes it whole.
/// Linux only: `turbojpeg` links libjpeg-turbo through pkg-config there (ADR 0028), and the other
/// systems keep the full decode, so their hashes are computed the old way (ADR 0061).
#[cfg(target_os = "linux")]
pub fn fast_frame_bytes(
    bytes: &[u8],
    max_side: u32,
    orientation: u8,
) -> Result<Option<(image::DynamicImage, (u32, u32))>> {
    use turbojpeg::{Decompressor, PixelFormat};
    // Only a JPEG: the index hands every image format here, and libjpeg-turbo must not be asked
    // to sniff a PNG or a GIF.
    if !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok(None);
    }
    let mut d = Decompressor::new()?;
    let head = d.read_header(bytes)?;
    let Some(factor) = dct_factor(head.width.max(head.height), max_side) else {
        return Ok(None);
    };
    d.set_scaling_factor(factor)?;
    let scaled = head.scaled(factor);
    let mut img = turbojpeg::Image {
        pixels: vec![0u8; scaled.width * scaled.height * 3],
        width: scaled.width,
        pitch: scaled.width * 3,
        height: scaled.height,
        format: PixelFormat::RGB,
    };
    d.decompress(bytes, img.as_deref_mut())?;
    let rgb = image::RgbImage::from_raw(scaled.width as u32, scaled.height as u32, img.pixels)
        .ok_or_else(|| anyhow::anyhow!("the DCT-scaled frame has the wrong size"))?;
    let mut frame = image::DynamicImage::ImageRgb8(rgb);
    // The pixels of the original, turned the way the frame is turned: the row carries them, and
    // the frame itself is only a fraction of them (M32.5).
    let (mut w, mut h) = (head.width as u32, head.height as u32);
    if let Some(o) = image::metadata::Orientation::from_exif(orientation) {
        frame.apply_orientation(o);
        if o != image::metadata::Orientation::NoTransforms {
            // 5–8 rotate by 90°, so the sides swap; the mirroring ones (2–4) do not.
            let turns = matches!(
                o,
                image::metadata::Orientation::Rotate90
                    | image::metadata::Orientation::Rotate90FlipH
                    | image::metadata::Orientation::Rotate270
                    | image::metadata::Orientation::Rotate270FlipH
            );
            if turns {
                std::mem::swap(&mut w, &mut h);
            }
        }
    }
    Ok(Some((frame, (w, h))))
}

/// The EXIF orientation without decoding pixels.
pub fn exif_orientation(src: &Path) -> Option<u8> {
    use std::io::BufReader;
    let file = std::fs::File::open(src).ok()?;
    let r = exif::Reader::new();
    let exif = r.read_from_container(&mut BufReader::new(file)).ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)
        .map(|v| v as u8)
}

/// Apply the EXIF rotation to already decoded RGBA pixels.
fn orient_rgba(w: usize, h: usize, data: Vec<u8>, orientation: u8) -> (usize, usize, Vec<u8>) {
    if orientation <= 1 {
        return (w, h, data);
    }
    let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, data) else {
        return (w, h, Vec::new());
    };
    let out = match orientation {
        2 => image::imageops::flip_horizontal(&img),
        3 => image::imageops::rotate180(&img),
        4 => image::imageops::flip_vertical(&img),
        5 => {
            let t = image::imageops::rotate90(&img);
            image::imageops::flip_horizontal(&t)
        }
        6 => image::imageops::rotate90(&img),
        7 => {
            let t = image::imageops::rotate90(&img);
            image::imageops::flip_vertical(&t)
        }
        8 => image::imageops::rotate270(&img),
        _ => img,
    };
    let (w, h) = out.dimensions();
    (w as usize, h as usize, out.into_raw())
}

