//! Text through the external `tesseract`: the language packs, the input PNG and the recognized text.

use crate::tools::{self, Tool};
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use super::preview::load_oriented;

/// The tesseract language packs installed. `None` — the program is absent.
pub fn tesseract_langs(tools: &tools::Tools) -> Option<Vec<String>> {
    let out = tools
        .command(Tool::Tesseract)
        .arg("--list-langs")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Some(parse_langs(&text))
}

/// Parsing `tesseract --list-langs`: the first line is a header, then one code per line.
pub(crate) fn parse_langs(out: &str) -> Vec<String> {
    out.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .filter(|l| *l != "osd")
        .map(str::to_string)
        .collect()
}


/// The OCR input: an EXIF-rotated frame no larger than `max_side`, a PNG in memory.
/// We decode it ourselves: `tesseract` ignores the EXIF rotation, and a phone photo would lie on its side.
fn ocr_input_png(src: &Path, max_side: u32) -> Result<Vec<u8>> {
    let mut img = load_oriented(src)?;
    if img.width() > max_side || img.height() > max_side {
        img = img.resize(max_side, max_side, image::imageops::FilterType::Triangle);
    }
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .with_context(|| format!("preparing the OCR PNG {}", src.display()))?;
    Ok(png)
}

fn tesseract_text(tools: &tools::Tools, png: &[u8], lang: &str) -> Result<String> {
    let mut child = tools
        .command(Tool::Tesseract)
        .args(["stdin", "stdout", "-l", lang, "--psm", "3"])
        // One tesseract process must not take every core: our scheduler sets the thread count.
        .env("OMP_THREAD_LIMIT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("running tesseract (tesseract and the languages {lang} are needed)"))?;
    let mut stdin = child.stdin.take().context("tesseract: stdin is unavailable")?;
    let data = png.to_vec();
    // Write to stdin while reading stdout: otherwise a large text hits the pipe buffer.
    let writer = std::thread::spawn(move || stdin.write_all(&data));
    let out = child.wait_with_output()?;
    writer
        .join()
        .map_err(|_| anyhow::anyhow!("tesseract: the writing thread died"))??;
    if !out.status.success() {
        anyhow::bail!("tesseract: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Text from an image through the external `tesseract` (ADR 0018).
/// The original is only read: the PNG goes to the process on stdin, no temporary files appear.
pub fn ocr_image(
    tools: &tools::Tools,
    src: &Path,
    lang: &str,
    max_side: u32,
) -> Result<String> {
    let png = ocr_input_png(src, max_side)?;
    tesseract_text(tools, &png, lang)
}

