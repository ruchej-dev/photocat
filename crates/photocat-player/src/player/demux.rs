//! The container: opening a file, its streams and the packets of one stream.

use anyhow::{Context, Result};
use super::audio_codec;
use rff_core::{CodecId, MediaType, Packet};
use rff_format::{Demuxer, FormatRegistry, Stream};
use std::path::Path;

/// An open container: the demuxer and the streams found.
pub(super) struct Media {
    pub(super) demuxer: Box<dyn Demuxer>,
    pub(super) video: Option<Stream>,
    pub(super) audio: Option<Stream>,
}

impl Media {
    pub(super) fn open(path: &Path) -> Result<Media> {
        let reg = format_registry();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let name = format_name(&reg, &ext)
            .or_else(|| {
                // An unfamiliar extension: try by the content.
                let mut head = [0u8; 64];
                let n = std::fs::File::open(path)
                    .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
                    .unwrap_or(0);
                reg.probe(&head[..n]).map(|f| f.name)
            })
            .with_context(|| format!("unknown video format: {}", path.display()))?;

        let file = std::fs::File::open(path)
            .with_context(|| format!("cannot open the video {}", path.display()))?;
        let mut demuxer = reg
            .open_demuxer_seekable(name, Box::new(file))
            .or_else(|_| {
                let f = std::fs::File::open(path)?;
                reg.open_demuxer(name, Box::new(f))
            })
            .with_context(|| format!("cannot parse the container {}", path.display()))?;
        let mut streams = demuxer
            .read_header()
            .with_context(|| format!("the container has no header: {}", path.display()))?;
        let (video, audio) = pick_streams(&mut streams, path, name);
        if video.is_none() && audio.is_none() {
            anyhow::bail!("the file has neither video nor sound: {}", path.display());
        }
        Ok(Media {
            demuxer,
            video,
            audio,
        })
    }

    pub(super) fn duration_s(&self) -> f64 {
        let of = |s: &Stream| {
            s.duration
                .map(|d| d as f64 * s.time_base.as_f64())
                .unwrap_or(0.0)
        };
        self.video
            .as_ref()
            .map(of)
            .filter(|d| *d > 0.0)
            .or_else(|| self.audio.as_ref().map(of).filter(|d| *d > 0.0))
            .unwrap_or(0.0)
    }
}

/// The streams the player will use, with the two facts an old container records and the `rff`
/// demuxers drop (M37.5): the audio format of AVI's 8-bit PCM and QuickTime's G.711, and the
/// length of an AVI, which reports neither a duration nor a frame count.
fn pick_streams(streams: &mut [Stream], path: &Path, format: &str) -> (Option<Stream>, Option<Stream>) {
    let avi = (format == "avi").then(|| audio_codec::avi_header(path)).flatten();
    let mut audio_seen = 0usize;
    for s in streams.iter_mut() {
        match s.media_type {
            MediaType::Video => {
                // `time_base` of an AVI is one frame, so the frame count is the duration in ticks.
                if let Some(h) = &avi
                    && s.duration.is_none()
                    && h.total_frames > 0
                {
                    s.duration = Some(h.total_frames as i64);
                }
            }
            MediaType::Audio => {
                let i = audio_seen;
                audio_seen += 1;
                if s.codec_id != CodecId::None {
                    continue;
                }
                let known = s
                    .codec_tag
                    .and_then(audio_codec::from_fourcc)
                    .or_else(|| {
                        let (tag, bits) = *avi.as_ref()?.audio.get(i)?;
                        audio_codec::from_wave_tag(tag, bits)
                    });
                if let Some((id, sample_format)) = known {
                    s.codec_id = id;
                    s.sample_format = s.sample_format.or(sample_format);
                }
            }
            _ => {}
        }
    }
    let video = streams.iter().find(|s| s.media_type == MediaType::Video).cloned();
    let audio = streams.iter().find(|s| s.media_type == MediaType::Audio).cloned();
    (video, audio)
}

pub(super) fn format_registry() -> FormatRegistry {
    let mut reg = FormatRegistry::new();
    // Every extension `derive::VID_EXT` accepts has a demuxer here: the index promises a video
    // and the player opens it (M37.1). AVI is what the cameras of 2009 wrote, `.ts` is the phone
    // recorder of 2015, and an unregistered container was an “unknown video format” refusal.
    rff_format_avi::register(&mut reg);
    rff_format_mp4::register(&mut reg);
    rff_format_mkv::register(&mut reg);
    rff_format_ts::register(&mut reg);
    reg
}

/// The extensions the container crates do not claim but the same demuxer reads. `3gp`/`3g2` are
/// ISO base media files like `mp4` — the format the phones of 2006–2012 wrote, and the indexer
/// accepts them (`derive::VID_EXT`), so the player opens them instead of refusing (M37.1).
const ALIASES: &[(&str, &str)] = &[("3gp", "mp4"), ("3g2", "mp4")];

/// The format that reads this extension: the crates' own tables first, then the aliases, so a
/// name is resolved in exactly one place for both the player and its test.
pub(super) fn format_name(reg: &FormatRegistry, ext: &str) -> Option<&'static str> {
    reg.by_extension(ext)
        .map(|f| f.name)
        .or_else(|| ALIASES.iter().find(|(e, _)| *e == ext).map(|(_, name)| *name))
}

/// Which stream is wanted: video or audio.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Video,
    Audio,
}

/// Where the packets come from: the sample index (MP4/MKV) or sequential reading.
pub(super) enum Source {
    Stream,
    Index { v: u64, a: u64 },
}

pub(super) fn new_source(media: &mut Media) -> Source {
    if media.demuxer.sample_index().is_some() {
        Source::Index { v: 0, a: 0 }
    } else {
        Source::Stream
    }
}

/// The next packet of the wanted stream. In index mode the video and the audio have
/// their own cursors, so a full frame queue does not stop the sound and vice versa.
pub(super) fn next_for(media: &mut Media, source: &mut Source, kind: Kind) -> Option<Packet> {
    match source {
        Source::Stream => loop {
            let pkt = media.demuxer.read_packet().ok()?;
            let want = match kind {
                Kind::Video => media.video.as_ref(),
                Kind::Audio => media.audio.as_ref(),
            };
            if want.is_some_and(|s| s.index == pkt.stream_index) {
                return Some(pkt);
            }
        },
        Source::Index { v, a } => {
            let idx = media.demuxer.sample_index()?;
            let (stream, cursor) = match kind {
                Kind::Video => (media.video.as_ref()?.index, v),
                Kind::Audio => (media.audio.as_ref()?.index, a),
            };
            if *cursor >= idx.sample_count(stream) {
                return None;
            }
            let pkt = idx.read_sample(stream, *cursor).ok()?;
            *cursor += 1;
            Some(pkt)
        }
    }
}
