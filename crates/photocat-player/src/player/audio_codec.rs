//! The audio format and the frame count an old container records and the demuxer crate drops.
//!
//! `rff-format-avi` reads a stream's `wFormatTag`/`wBitsPerSample` but keeps only 16-bit PCM and
//! 32-bit float (`pcm_format`), and `rff-format-mp4` maps the QuickTime PCM entries but not
//! G.711 — both leave `CodecId::None`, the payer finds no decoder, and a 2008 phone clip or a
//! 2009 camera plays without its sound. The fact is in the file's own header, so this module
//! reads exactly that field, and only when the demuxer left the codec unknown (M37.5).
//!
//! It also reads an AVI's frame count: `rff-format-avi` reports neither `duration` nor
//! `nb_frames`, and without them the seek bar and the length are dead.

use rff_core::{CodecId, SampleFormat};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The WAVE `wFormatTag` values of the 2000s, and the codec each one names.
pub(super) fn from_wave_tag(tag: u16, bits: u16) -> Option<(CodecId, Option<SampleFormat>)> {
    let pcm = |format| Some((CodecId::Pcm, Some(format)));
    match tag {
        1 => match bits {
            8 => pcm(SampleFormat::U8),
            16 => pcm(SampleFormat::S16),
            24 => pcm(SampleFormat::S24),
            32 => pcm(SampleFormat::S32),
            _ => None,
        },
        6 => Some((CodecId::PcmAlaw, None)),
        7 => Some((CodecId::PcmMulaw, None)),
        2 => Some((CodecId::AdpcmMs, None)),
        0x11 => Some((CodecId::AdpcmImaWav, None)),
        _ => None,
    }
}

/// The QuickTime sample-entry fourccs the mp4 demuxer does not map. The PCM ones are here too:
/// a future version of the crate may report fewer of them, and the table costs nothing.
pub(super) fn from_fourcc(tag: [u8; 4]) -> Option<(CodecId, Option<SampleFormat>)> {
    match &tag {
        b"ulaw" => Some((CodecId::PcmMulaw, None)),
        b"alaw" => Some((CodecId::PcmAlaw, None)),
        b"ima4" => Some((CodecId::AdpcmImaQt, None)),
        b"sowt" => Some((CodecId::Pcm, Some(SampleFormat::S16))),
        b"twos" => Some((CodecId::Pcm, Some(SampleFormat::S16))),
        b"raw " => Some((CodecId::Pcm, Some(SampleFormat::U8))),
        b"in24" => Some((CodecId::Pcm, Some(SampleFormat::S24))),
        b"in32" => Some((CodecId::Pcm, Some(SampleFormat::S32))),
        b"fl32" => Some((CodecId::Pcm, Some(SampleFormat::F32))),
        b"fl64" => Some((CodecId::Pcm, Some(SampleFormat::F64))),
        _ => None,
    }
}

/// What an AVI header says that the demuxer does not pass on: the audio streams' `strf` format
/// and the main header's frame count and frame duration.
#[derive(Default, Debug, PartialEq)]
pub(super) struct AviHeader {
    /// `wFormatTag`, `wBitsPerSample` of every `auds` stream, in file order.
    pub(super) audio: Vec<(u16, u16)>,
    /// `avih.dwTotalFrames`, zero when the file does not say.
    pub(super) total_frames: u64,
    /// `avih.dwMicroSecPerFrame`, zero when the file does not say.
    pub(super) micros_per_frame: u32,
}

/// Read the parts of an AVI header a demuxer of the `rff` family drops. `None` when the file is
/// not an AVI or its header is unreadable — the caller keeps whatever it had.
pub(super) fn avi_header(path: &Path) -> Option<AviHeader> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 12];
    f.read_exact(&mut head).ok()?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"AVI " {
        return None;
    }
    let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as u64;
    let mut out = AviHeader::default();
    walk(&mut f, 12, 8 + size, &mut out, 0)?;
    Some(out)
}

/// The RIFF walk: `hdrl` holds `avih` and one `strl` per stream, and a `strl` holds `strh` (the
/// stream type) followed by `strf` (the format). Every chunk is `[id][u32 size][data]` with a pad
/// byte after an odd size; the walk never reads more than the header it asked for.
fn walk<R: Read + Seek>(
    f: &mut R,
    start: u64,
    end: u64,
    out: &mut AviHeader,
    depth: u32,
) -> Option<()> {
    if depth > 4 {
        return Some(());
    }
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut pos = start;
    let mut audio_stream = false;
    while pos + 8 <= end {
        let mut h = [0u8; 8];
        f.read_exact(&mut h).ok()?;
        let id = [h[0], h[1], h[2], h[3]];
        let size = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64;
        let body = pos + 8;
        match &id {
            b"LIST" => {
                let mut kind = [0u8; 4];
                f.read_exact(&mut kind).ok()?;
                if size >= 4 {
                    walk(f, body + 4, body + size, out, depth + 1)?;
                    f.seek(SeekFrom::Start(body + size)).ok()?;
                }
            }
            b"strh" => {
                let mut stream_type = [0u8; 4];
                f.read_exact(&mut stream_type).ok()?;
                audio_stream = &stream_type == b"auds";
            }
            b"strf" if audio_stream => {
                let mut fmt = [0u8; 16];
                let n = size.min(16) as usize;
                f.read_exact(&mut fmt[..n]).ok()?;
                let tag = u16::from_le_bytes([fmt[0], fmt[1]]);
                let bits = u16::from_le_bytes([fmt[14], fmt[15]]);
                out.audio.push((tag, bits));
            }
            b"avih" => {
                let mut avih = [0u8; 24];
                f.read_exact(&mut avih).ok()?;
                out.micros_per_frame = u32::from_le_bytes([avih[0], avih[1], avih[2], avih[3]]);
                out.total_frames = u32::from_le_bytes([avih[16], avih[17], avih[18], avih[19]]) as u64;
            }
            _ => {}
        }
        pos = body + size + (size & 1);
        // The walk goes forward by seek, so a large `JUNK` costs nothing to skip.
        f.seek(SeekFrom::Start(pos.min(end))).ok()?;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An AVI header built byte by byte: `avih` + one video `strl` + one audio `strl`, which is
    /// the shape a camera of 2009 writes.
    fn an_avi() -> Vec<u8> {
        fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
            let mut v = id.to_vec();
            v.extend((body.len() as u32).to_le_bytes());
            v.extend(body);
            if body.len() % 2 == 1 {
                v.push(0);
            }
            v
        }
        fn list(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
            let mut v = b"LIST".to_vec();
            // A LIST's size counts its fourcc too, which is the mistake this fixture used to make.
            v.extend(((body.len() + 4) as u32).to_le_bytes());
            v.extend(kind);
            v.extend(body);
            if body.len() % 2 == 1 {
                v.push(0);
            }
            v
        }
        let mut avih = vec![0u8; 56];
        avih[0..4].copy_from_slice(&33_333u32.to_le_bytes()); // dwMicroSecPerFrame
        avih[16..20].copy_from_slice(&300u32.to_le_bytes()); // dwTotalFrames
        let mut strh_v = vec![0u8; 56];
        strh_v[0..4].copy_from_slice(b"vids");
        let mut strf_v = vec![0u8; 40];
        strf_v[16..20].copy_from_slice(b"MJPG");
        let mut strh_a = vec![0u8; 56];
        strh_a[0..4].copy_from_slice(b"auds");
        let mut strf_a = vec![0u8; 18];
        strf_a[0..2].copy_from_slice(&1u16.to_le_bytes()); // wFormatTag = PCM
        strf_a[2..4].copy_from_slice(&1u16.to_le_bytes()); // channels
        strf_a[4..8].copy_from_slice(&8_000u32.to_le_bytes()); // sample rate
        strf_a[14..16].copy_from_slice(&8u16.to_le_bytes()); // wBitsPerSample
        let video = list(b"strl", &[chunk(b"strh", &strh_v), chunk(b"strf", &strf_v)].concat());
        let audio = list(b"strl", &[chunk(b"strh", &strh_a), chunk(b"strf", &strf_a)].concat());
        let hdrl = list(b"hdrl", &[chunk(b"avih", &avih), video, audio].concat());
        let mut riff = b"RIFF".to_vec();
        riff.extend(((hdrl.len() + 4) as u32).to_le_bytes());
        riff.extend(b"AVI ");
        riff.extend(hdrl);
        riff.extend(chunk(b"JUNK", &vec![0u8; 40_000])); // a header longer than one read
        riff
    }

    #[test]
    fn an_avi_header_names_its_audio_stream_and_its_frames() {
        let dir = std::env::temp_dir().join("photocat-test-avi-header");
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        let path = dir.join("camera.avi");
        std::fs::write(&path, an_avi()).expect("write the header");
        let h = avi_header(&path).expect("the header is read");
        assert_eq!(h.audio, vec![(1, 8)], "one PCM stream, 8 bits");
        assert_eq!(h.total_frames, 300);
        assert_eq!(h.micros_per_frame, 33_333);
    }

    #[test]
    fn a_file_that_is_not_an_avi_says_so() {
        let dir = std::env::temp_dir().join("photocat-test-avi-header");
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        let path = dir.join("not-an-avi.mp4");
        std::fs::write(&path, b"\0\0\0\x20ftypisom").expect("write the bytes");
        assert!(avi_header(&path).is_none());
    }

    #[test]
    fn the_wave_tags_of_the_two_thousandths_are_named() {
        assert_eq!(from_wave_tag(1, 8), Some((CodecId::Pcm, Some(SampleFormat::U8))));
        assert_eq!(from_wave_tag(1, 16), Some((CodecId::Pcm, Some(SampleFormat::S16))));
        assert_eq!(from_wave_tag(7, 0), Some((CodecId::PcmMulaw, None)));
        assert_eq!(from_wave_tag(6, 0), Some((CodecId::PcmAlaw, None)));
        assert_eq!(from_wave_tag(0x2000, 0), None, "an unknown tag is not a guess");
    }

    #[test]
    fn the_quicktime_entries_the_mp4_demuxer_drops_are_named() {
        assert_eq!(from_fourcc(*b"ulaw"), Some((CodecId::PcmMulaw, None)));
        assert_eq!(from_fourcc(*b"alaw"), Some((CodecId::PcmAlaw, None)));
        assert_eq!(from_fourcc(*b"sowt"), Some((CodecId::Pcm, Some(SampleFormat::S16))));
        assert_eq!(from_fourcc(*b"zzzz"), None);
    }
}
