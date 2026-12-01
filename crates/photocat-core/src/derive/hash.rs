//! The hashes: sha256 of the bytes, the perceptual dHash and the sharpness of a frame.

use anyhow::Result;
use image_hasher::{HashAlg, HasherConfig};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

pub fn sha256_file(p: &Path) -> Result<String> {
    let mut f = BufReader::with_capacity(1 << 20, File::open(p)?);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// sha256 of bytes already in memory (M32.1): an index run hashes the buffer it decodes, so the
/// file is read once instead of once per step.
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex(&h.finalize())
}

fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        s.push_str(&format!("{x:02x}"));
    }
    s
}

/// A 64-bit perceptual hash (dHash = gradient): it reacts to structure, not to colour.
pub fn dhash(p: &Path) -> Result<u64> {
    let img = image::ImageReader::open(p)?
        .with_guessed_format()?
        .decode()?;
    Ok(dhash_of(&img.to_luma8()))
}

pub(super) fn dhash_of(gray: &image::GrayImage) -> u64 {
    let hasher = HasherConfig::new()
        .hash_alg(HashAlg::Gradient)
        .hash_size(8, 8)
        .to_hasher();
    let h = hasher.hash_image(gray);
    let mut v = 0u64;
    for b in h.as_bytes() {
        v = (v << 8) | *b as u64;
    }
    v
}

pub fn hamming(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Sharpness: the variance of the Laplacian over grey. The more edges in the frame, the higher it is.
/// Computed on a copy no larger than 512 px on the long side, so photos of different
/// resolutions stay comparable.
pub fn sharpness(gray: &image::GrayImage) -> f32 {
    const MAX_SIDE: u32 = 512;
    let (w, h) = gray.dimensions();
    let scale = (MAX_SIDE as f32 / w.max(h) as f32).min(1.0);
    let small = if scale < 1.0 {
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);
        image::imageops::resize(gray, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        gray.clone()
    };
    let (w, h) = small.dimensions();
    if w < 3 || h < 3 {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut sum2 = 0.0f64;
    let mut n = 0u64;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let c = small.get_pixel(x, y)[0] as f64;
            let l = small.get_pixel(x - 1, y)[0] as f64;
            let r = small.get_pixel(x + 1, y)[0] as f64;
            let u = small.get_pixel(x, y - 1)[0] as f64;
            let d = small.get_pixel(x, y + 1)[0] as f64;
            let lap = 4.0 * c - l - r - u - d;
            sum += lap;
            sum2 += lap * lap;
            n += 1;
        }
    }
    let mean = sum / n as f64;
    (sum2 / n as f64 - mean * mean).max(0.0) as f32
}
