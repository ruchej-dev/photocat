//! One photo, read once (M32.1): the bytes that serve the hash, the frame and the EXIF facts, and
//! the row they make.

use anyhow::Result;
use photocat_core::derive;
use photocat_core::i18n;
use photocat_core::sysinfo::{self, Budget};
use photocat_core::tools;
use photocat_data::db::FileRow;
use std::path::Path;

/// The first bytes of a photo: enough for the header of every format the index accepts, so the
/// budget is asked for the frame before the rest of the file is read (M32.1).
const HEAD: usize = 64 * 1024;

/// One file, held inside its reservation (M30.2) and, for a photo, read once (M32.1).
///
/// The answer is the row, its size in bytes, whether the file is in the index with a soft error
/// (no preview or no metadata) and whether it was read twice because it is larger than one
/// What one file left behind (M40.1): the row and its size, and the two things only a diagnostic
/// needs — the soft error's text (it used to go to stderr and be lost) and the cost of the video
/// steps.
pub(super) struct Item {
    pub row: FileRow,
    pub size: i64,
    /// The file is in the index but without a preview or metadata, and this is what the step said.
    pub soft: Option<String>,
    pub read_twice: bool,
    pub video: Option<derive::VideoInfo>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn index_one(
    p: &Path,
    size: i64,
    kind: &str,
    budget: &Budget,
    thumbs_dir: &Path,
    profile: derive::Profile,
    tools: &tools::Tools,
    lang: i18n::Lang,
) -> Result<Item> {
    let own_bytes = size.max(0) as u64;
    let allowance = (budget.mem_limit() / budget.threads().max(1) as u64).max(1);
    let (bytes, _permit) = if kind == "image" && own_bytes <= allowance {
        let (bytes, permit) = read_photo(p, own_bytes, budget)?;
        (Some(bytes), permit)
    } else {
        // A video is decoded by `ffmpeg` in another process, so only its bytes are ours; a photo
        // larger than one worker's share keeps the streaming path of M30.2.
        let dims = if kind == "image" {
            derive::image_dimensions(p)
        } else {
            None
        };
        let reserve = if kind == "video" {
            own_bytes
        } else {
            sysinfo::photo_reserve(own_bytes, dims)
        };
        (None, budget.acquire(reserve))
    };
    let read_twice = kind == "image" && bytes.is_none();
    let (row, size, soft, video) = process(p, thumbs_dir, profile, tools, lang, bytes.as_deref())?;
    Ok(Item {
        row,
        size,
        soft,
        read_twice,
        video,
    })
}

/// A photo's bytes, from one open (M32.1): the head gives the size of the frame, the reservation
/// is taken with it, and the rest of the file is read into the buffer that is hashed, decoded and
/// read for the EXIF facts — three steps over one read instead of three reads of the same file.
pub(super) fn read_photo<'a>(p: &Path, size: u64, budget: &'a Budget) -> Result<(Vec<u8>, sysinfo::Guard<'a>)> {
    use std::io::Read;
    let mut file = std::fs::File::open(p)?;
    let mut head = vec![0u8; HEAD.min(size as usize)];
    let mut filled = 0usize;
    while filled < head.len() {
        let n = file.read(&mut head[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    head.truncate(filled);
    // The header of the frame, before the frame itself: the same reservation M30.2 made with a
    // header read of its own.
    let dims = derive::dimensions_from_head(&head);
    let permit = budget.acquire(sysinfo::photo_reserve(size, dims));
    let mut bytes = Vec::with_capacity(size as usize);
    bytes.extend_from_slice(&head);
    file.read_to_end(&mut bytes)?;
    Ok((bytes, permit))
}

/// One file's row.
///
/// `bytes` is what the pass read from the file once (M32.1): the hash, the frame and the EXIF
/// facts come from it. `None` — a video, a photo too big for one worker's share, or the tests —
/// means every step reads the file itself.
///
/// A step that could not do its work does not fail the file (M40.1): the row is written and the
/// text of the failure is answered to the caller, which counts it, prints it and keeps it in the
/// diagnostics. `video` is what a video cost, for the same report.
pub(super) fn process(
    p: &Path,
    thumbs_dir: &Path,
    profile: derive::Profile,
    tools: &tools::Tools,
    lang: i18n::Lang,
    bytes: Option<&[u8]>,
) -> Result<(FileRow, i64, Option<String>, Option<derive::VideoInfo>)> {
    let md = std::fs::metadata(p)?;
    let size = md.len() as i64;
    let mtime = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let kind = derive::kind_of(p).unwrap_or("other");
    let sha = match bytes {
        Some(b) => derive::sha256_bytes(b),
        None => derive::sha256_file(p)?,
    };
    let key = &sha[..24.min(sha.len())];

    let mut width = 0u32;
    let mut height = 0u32;
    let mut dhash: Option<u64> = None;
    let mut sharpness: Option<f64> = None;
    let mut duration: Option<f64> = None;
    let mut thumb: Option<String> = None;
    let mut soft: Option<String> = None;
    let mut video: Option<derive::VideoInfo> = None;

    if kind == "image" {
        let analysed = match bytes {
            Some(b) => derive::analyze_bytes(b, thumbs_dir, key, profile),
            None => derive::analyze_image(p, thumbs_dir, key, profile),
        };
        match analysed {
            Ok(info) => {
                width = info.width;
                height = info.height;
                dhash = Some(info.dhash);
                sharpness = Some(info.sharpness as f64);
                thumb = Some(info.thumb);
            }
            Err(e) => {
                // a broken or unreadable file: indexed without a hash or a preview
                soft = Some(i18n::fill(
                    lang,
                    "does not decode {}: {}",
                    &[p.display().to_string(), format!("{e:#}")],
                ));
            }
        }
    } else if kind == "video" {
        match derive::analyze_video(tools, p, thumbs_dir, key, profile) {
            Ok(info) => {
                width = info.width;
                height = info.height;
                dhash = Some(info.dhash);
                sharpness = Some(info.sharpness as f64);
                duration = Some(info.duration_s);
                thumb = Some(info.thumb.clone());
                video = Some(info);
            }
            Err(e) => {
                // No ffmpeg or a broken file: the video stays in the index without a preview or a hash.
                soft = Some(i18n::fill(
                    lang,
                    "a video without a preview {}: {}",
                    &[p.display().to_string(), format!("{e:#}")],
                ));
            }
        }
    }

    let meta = match bytes {
        Some(b) => derive::exif_meta_bytes(b),
        None => derive::exif_meta(p),
    };
    let (taken_at, taken_src) = match meta.taken_at {
        Some(d) => (Some(d), "exif"),
        None => match derive::filename_date(p) {
            Some(d) => (Some(d), "filename"),
            None => (derive::mtime_date(p), "mtime"),
        },
    };

    let row = FileRow {
        id: 0,
        path: photocat_core::path::display(&p.to_string_lossy()).into_owned(),
        size,
        mtime,
        sha256: sha,
        kind: kind.to_string(),
        width: width as i64,
        height: height as i64,
        taken_at,
        taken_src: taken_src.to_string(),
        lat: meta.lat,
        lon: meta.lon,
        camera: meta.camera,
        dhash: dhash.map(|v| v as i64),
        sharpness,
        duration_s: duration,
        thumb,
        decision: None,
        trashed_at: None,
    };
    Ok((row, size, soft, video))
}