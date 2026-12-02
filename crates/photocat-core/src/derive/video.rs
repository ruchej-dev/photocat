//! Videos through the external programs: the probe and a cover frame.

use crate::tools::{self, Tool};
use anyhow::{Context, Result};
use std::path::Path;
use std::time::Instant;

use super::hash::{dhash_of, sharpness};
use super::preview::Profile;

/// What ffprobe knows about a video: the resolution with the rotation applied, the duration, and
/// the container as it names it (M40.1: `mov,mp4,m4a,3gp,3g2,mj2` and `mpegts` cost very
/// different time for the same cover, and the report has to be able to say so).
#[derive(Debug, Clone, Copy)]
pub struct VideoMeta {
    pub width: u32,
    pub height: u32,
    pub duration_s: f64,
    pub container: &'static str,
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
            "stream=width,height:stream_tags=rotate:stream_side_data=rotation:format=duration,format_name",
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
    // The container of this file, as one word of the report: the list `ffprobe` answers with can be
    // long (`mov,mp4,m4a,3gp,3g2,mj2`), so the first name is the one that is kept.
    let container = v["format"]["format_name"]
        .as_str()
        .and_then(|s| s.split(',').next())
        .filter(|s| !s.is_empty())
        .unwrap_or("?");
    // The names the parser can meet are a short fixed list, so the class is a `&'static str` and the
    // report does not allocate one string per file.
    let container = match container {
        "mov" | "mp4" | "m4a" | "3gp" | "3g2" | "mj2" => "mov/mp4",
        "matroska" | "webm" => "matroska",
        "mpegts" => "mpegts",
        "avi" => "avi",
        "mpeg" => "mpeg",
        "flv" => "flv",
        _ => "other",
    };
    Ok(VideoMeta {
        width,
        height,
        duration_s,
        container,
    })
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
///
/// The answer carries the cost of every step (M40.1): a pass of five hours has to be able to say
/// whether the time went into the probe, into `ffmpeg` or into reading the frame back, and which
/// container it went into.
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub duration_s: f64,
    pub dhash: u64,
    pub sharpness: f32,
    pub thumb: String,
    /// The container class: `mov/mp4`, `mpegts`, `avi`, …
    pub container: &'static str,
    /// Seconds in `ffprobe`.
    pub probe_s: f64,
    /// Seconds in `ffmpeg` for the cover frame (both attempts, if the seek gave nothing).
    pub frame_s: f64,
    /// Seconds spent decoding the written cover and computing its dHash and sharpness.
    pub hash_s: f64,
    /// This pass wrote the cover instead of finding one from an earlier run.
    pub fresh: bool,
    /// The fast seek gave no frame and the command was repeated from the start: the one case where
    /// a file is decoded twice.
    pub restarted: bool,
}

pub fn analyze_video(
    tools: &tools::Tools,
    src: &Path,
    thumbs_dir: &Path,
    key: &str,
    profile: Profile,
) -> Result<VideoInfo> {
    let probe_started = Instant::now();
    let meta = video_probe(tools, src)?;
    let probe_s = probe_started.elapsed().as_secs_f64();
    let rel = profile.rel(key);
    let path = thumbs_dir.join(&rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let empty = std::fs::metadata(&path).map(|m| m.len() == 0).unwrap_or(true);
    let mut frame_s = 0.0;
    let mut fresh = false;
    let mut restarted = false;
    if empty {
        let seek = if meta.duration_s > 1.0 { meta.duration_s * 0.1 } else { 0.0 };
        let frame_started = Instant::now();
        if let Err(e) = extract_frame(tools, src, &path, seek, profile) {
            // A short or broken file may have no frame at the seek point — try from the start.
            if seek > 0.0 {
                restarted = true;
                extract_frame(tools, src, &path, 0.0, profile)?;
            } else {
                return Err(e);
            }
        }
        frame_s = frame_started.elapsed().as_secs_f64();
        fresh = true;
    }
    let hash_started = Instant::now();
    let img = image::ImageReader::open(&path)?
        .with_guessed_format()?
        .decode()
        .with_context(|| format!("decoding the frame {}", path.display()))?;
    let gray = img.to_luma8();
    let dhash = dhash_of(&gray);
    let sharpness = sharpness(&gray);
    let hash_s = hash_started.elapsed().as_secs_f64();
    Ok(VideoInfo {
        width: meta.width,
        height: meta.height,
        duration_s: meta.duration_s,
        dhash,
        sharpness,
        thumb: rel,
        container: meta.container,
        probe_s,
        frame_s,
        hash_s,
        fresh,
        restarted,
    })
}

