//! Videos through the external programs: the probe and a cover frame.

use crate::tools::{self, Tool};
use anyhow::{Context, Result};
use std::path::Path;

use super::hash::{dhash_of, sharpness};
use super::preview::Profile;

/// What ffprobe knows about a video: the resolution with the rotation applied, and the duration.
#[derive(Debug, Clone, Copy)]
pub struct VideoMeta {
    pub width: u32,
    pub height: u32,
    pub duration_s: f64,
}

/// The duration and the resolution through `ffprobe -of json`. The frame rotation from the side
/// data is taken into account: portrait phone videos would otherwise swap width and height.
pub fn video_probe(tools: &tools::Tools, src: &Path) -> Result<VideoMeta> {
    let out = tools
        .command(Tool::Ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height:stream_tags=rotate:stream_side_data=rotation:format=duration",
            "-of",
            "json",
        ])
        .arg(src)
        .output()
        .with_context(|| format!("running ffprobe for {}", src.display()))?;
    if !out.status.success() {
        anyhow::bail!(
            "ffprobe {}: {}",
            src.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    parse_probe(&out.stdout, src)
}

/// Parsing the ffprobe JSON: split out so the rotation can be checked without starting a process.
pub(super) fn parse_probe(out: &[u8], src: &Path) -> Result<VideoMeta> {
    let v: serde_json::Value = serde_json::from_slice(out).context("parsing the ffprobe answer")?;
    let stream = &v["streams"][0];
    let mut width = stream["width"].as_u64().unwrap_or(0) as u32;
    let mut height = stream["height"].as_u64().unwrap_or(0) as u32;
    let rotation = stream["side_data_list"][0]["rotation"]
        .as_i64()
        .or_else(|| stream["tags"]["rotate"].as_str().and_then(|s| s.trim().parse().ok()))
        .unwrap_or(0);
    if rotation.rem_euclid(180) == 90 {
        std::mem::swap(&mut width, &mut height);
    }
    let duration_s = v["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| v["format"]["duration"].as_f64())
        .unwrap_or(0.0);
    if width == 0 || height == 0 {
        anyhow::bail!("ffprobe gave no resolution for {}", src.display());
    }
    Ok(VideoMeta { width, height, duration_s })
}

/// A cover frame from a video: 10% into the duration, a fast seek to the keyframe reads only what it needs.
///
/// ffmpeg writes into `<name>.part` and the frame is renamed into place when the process is done
/// (M29.5): a killed run never leaves half a JPEG where a cover should be. `-f image2` is needed
/// because a `.part` extension says nothing about the container.
fn extract_frame(
    tools: &tools::Tools,
    src: &Path,
    dst: &Path,
    seek: f64,
    profile: Profile,
) -> Result<()> {
    let vf = format!(
        "scale={side}:{side}:force_original_aspect_ratio=decrease",
        side = profile.side
    );
    // ffmpeg counts the JPEG quality downwards (2 is best, 31 is worst), so the profile's 60–90
    // is read backwards into the same 2–14 span.
    let q = 2 + (100 - profile.quality as u32) * 29 / 100;
    let part = crate::atomic::part_path(dst);
    let out = tools
        .command(Tool::Ffmpeg)
        .args(["-nostdin", "-v", "error", "-ss", &format!("{seek:.3}"), "-i"])
        .arg(src)
        .args(["-frames:v", "1", "-vf", &vf, "-q:v", &q.to_string()])
        .args(["-f", "image2", "-y"])
        .arg(&part)
        .output()
        .with_context(|| format!("running ffmpeg for {}", src.display()))?;
    if !out.status.success() {
        crate::atomic::discard(&part);
        anyhow::bail!(
            "ffmpeg {}: {}",
            src.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    if !part.exists() {
        anyhow::bail!("ffmpeg produced no frame for {}", src.display());
    }
    crate::atomic::commit_part(&part, dst)
}

/// The full pass over a video: ffprobe, the cover frame, dHash and sharpness over that frame.
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub duration_s: f64,
    pub dhash: u64,
    pub sharpness: f32,
    pub thumb: String,
}

pub fn analyze_video(
    tools: &tools::Tools,
    src: &Path,
    thumbs_dir: &Path,
    key: &str,
    profile: Profile,
) -> Result<VideoInfo> {
    let meta = video_probe(tools, src)?;
    let rel = profile.rel(key);
    let path = thumbs_dir.join(&rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let empty = std::fs::metadata(&path).map(|m| m.len() == 0).unwrap_or(true);
    if empty {
        let seek = if meta.duration_s > 1.0 { meta.duration_s * 0.1 } else { 0.0 };
        if let Err(e) = extract_frame(tools, src, &path, seek, profile) {
            // A short or broken file may have no frame at the seek point — try from the start.
            if seek > 0.0 {
                extract_frame(tools, src, &path, 0.0, profile)?;
            } else {
                return Err(e);
            }
        }
    }
    let img = image::ImageReader::open(&path)?
        .with_guessed_format()?
        .decode()
        .with_context(|| format!("decoding the frame {}", path.display()))?;
    let gray = img.to_luma8();
    Ok(VideoInfo {
        width: meta.width,
        height: meta.height,
        duration_s: meta.duration_s,
        dhash: dhash_of(&gray),
        sharpness: sharpness(&gray),
        thumb: rel,
    })
}

