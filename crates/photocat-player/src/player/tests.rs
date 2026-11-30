//! The tests of the frame conversion, the sound formats, the resampler and the clock.

use super::audio::{audio_to_f32, map_channels, AudioClock, Resampler, Ring};
use super::decode::{codec_registry, coefficients, frame_error, map_rot, to_rgba, FrameQueue};
use super::demux::{format_name, format_registry, Media};
use super::present::{present_loop, Control, Shared, WallClock};
use rff_core::{CodecId, ColorInfo, ColorRange, MediaType, PixelFormat, Rational,
    VideoFrame as RawFrame};
use rff_format::Stream;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;


/// The codecs the owner's archive actually holds: H.264/HEVC/AAC and, from a Panasonic
/// Lumix, MJPEG video in a `.MOV` with PCM sound. The registry is the only place that
/// decides; a missing entry is an honest "no decoder" in the viewer.
#[test]
fn the_registry_holds_the_codecs_of_the_archive() {
    let reg = codec_registry();
    for id in [
        CodecId::H264,
        CodecId::Hevc,
        CodecId::Aac,
        CodecId::Jpeg,
        CodecId::Pcm,
    ] {
        assert!(
            reg.find_decoder(id).is_ok(),
            "no decoder registered for {id:?}"
        );
    }
}

fn stream(w: u32, h: u32, matrix: u16, range: ColorRange) -> Stream {
    let mut s = Stream::new(0, CodecId::H264);
    s.media_type = MediaType::Video;
    s.time_base = Rational::new(1, 30);
    s.width = w;
    s.height = h;
    s.color = ColorInfo {
        primaries: 1,
        transfer: 1,
        matrix,
    };
    s.color_range = range;
    s
}

fn yuv420(w: usize, h: usize, y: u8, u: u8, v: u8) -> RawFrame {
    RawFrame {
        width: w as u32,
        height: h as u32,
        format: PixelFormat::Yuv420p,
        planes: vec![
            vec![y; w * h],
            vec![u; (w / 2) * (h / 2)],
            vec![v; (w / 2) * (h / 2)],
        ],
        strides: vec![w, w / 2, w / 2],
        pts: Some(0),
    }
}

#[test]
fn a_black_frame_stays_black() {
    // The limited range: Y=16, Cb=Cr=128 is black.
    let f = yuv420(4, 2, 16, 128, 128);
    let out = to_rgba(&f, &stream(4, 2, 1, ColorRange::Limited), 0).unwrap();
    assert_eq!((out.width, out.height), (4, 2));
    for px in out.rgba.chunks(4) {
        assert!(px[0] <= 1 && px[1] <= 1 && px[2] <= 1, "not black: {px:?}");
    }
}

#[test]
fn a_white_frame_stays_white() {
    let f = yuv420(4, 2, 235, 128, 128);
    let out = to_rgba(&f, &stream(4, 2, 1, ColorRange::Limited), 0).unwrap();
    for px in out.rgba.chunks(4) {
        assert!(px[0] >= 254 && px[1] >= 254 && px[2] >= 254, "not white: {px:?}");
    }
}

#[test]
fn the_full_range_reads_differently() {
    let f = yuv420(2, 2, 16, 128, 128);
    let limited = to_rgba(&f, &stream(2, 2, 1, ColorRange::Limited), 0).unwrap();
    let full = to_rgba(&f, &stream(2, 2, 1, ColorRange::Full), 0).unwrap();
    assert!(limited.rgba[0] <= 1, "limited Y=16 must be black");
    assert!(full.rgba[0] >= 14, "in the full range Y=16 is dark grey");
}

#[test]
fn a_90_degree_rotation_swaps_the_sides() {
    let f = yuv420(4, 2, 128, 128, 128);
    let mut s = stream(4, 2, 1, ColorRange::Limited);
    s.display_matrix = Some([0, 1 << 16, 0, -(1 << 16), 0, 0, 0, 0, 1 << 30]);
    let out = to_rgba(&f, &s, 0).unwrap();
    assert_eq!((out.width, out.height), (2, 4));
}

#[test]
fn the_rotation_map_agrees_with_the_sizes() {
    // 90°: the bottom-left corner of the source becomes the top-left one.
    assert_eq!(map_rot(90, 4, 2, 0, 0), (0, 1));
    assert_eq!(map_rot(90, 4, 2, 1, 3), (3, 0));
    assert_eq!(map_rot(180, 4, 2, 0, 0), (3, 1));
    assert_eq!(map_rot(270, 4, 2, 0, 0), (3, 0));
    assert_eq!(map_rot(0, 4, 2, 2, 1), (2, 1));
}

#[test]
fn an_unknown_frame_format_is_not_promised() {
    let mut f = yuv420(2, 2, 128, 128, 128);
    // 4:2:0, 4:2:2 and 4:4:4 are promised since M37.2; 12-bit and the packed layouts are not.
    f.format = PixelFormat::Yuv420p12;
    assert!(to_rgba(&f, &stream(2, 2, 1, ColorRange::Limited), 0).is_none());
}

/// A 4:2:2 frame: the chroma is half as wide as the picture but exactly as tall.
fn yuv422(w: usize, h: usize, y: u8, u_rows: &[u8], v: u8) -> RawFrame {
    let cw = w.div_ceil(2);
    RawFrame {
        width: w as u32,
        height: h as u32,
        format: PixelFormat::Yuv422p,
        planes: vec![vec![y; w * h], u_rows.to_vec(), vec![v; cw * h]],
        strides: vec![w, cw, cw],
        pts: Some(0),
    }
}

#[test]
fn a_422_frame_reads_its_own_chroma_row() {
    // The first chroma row is negative, the second one positive: a converter that halves the
    // row index (the 4:2:0 arithmetic) would give both picture rows the first one's colour.
    let f = yuv422(4, 2, 128, &[90, 90, 200, 200], 128);
    let out = to_rgba(&f, &stream(4, 2, 6, ColorRange::Limited), 0).unwrap();
    assert_eq!((out.width, out.height), (4, 2));
    let px = |x: usize, y: usize| {
        let at = (y * 4 + x) * 4;
        (out.rgba[at], out.rgba[at + 1], out.rgba[at + 2])
    };
    assert!(px(0, 0).2 < 60, "row 0 must keep the first chroma row: {:?}", px(0, 0));
    assert_eq!(px(0, 1).2, 255, "row 1 must keep the second chroma row");
    assert_eq!(px(3, 1).2, 255, "the whole row, not only its first pixel");
}

#[test]
fn a_444_frame_has_chroma_per_pixel() {
    let f = RawFrame {
        width: 2,
        height: 1,
        format: PixelFormat::Yuv444p,
        planes: vec![vec![128, 128], vec![90, 200], vec![128, 128]],
        strides: vec![2, 2, 2],
        pts: Some(0),
    };
    let out = to_rgba(&f, &stream(2, 1, 6, ColorRange::Limited), 0).unwrap();
    assert!(out.rgba[2] < 60, "the first pixel keeps U=90: {:?}", out.rgba);
    assert_eq!(out.rgba[6], 255, "the second pixel keeps U=200");
}

#[test]
fn an_rgb24_frame_keeps_its_channels() {
    // A JPEG decoder that cannot go planar hands over packed RGB (M37.2).
    let f = RawFrame {
        width: 2,
        height: 1,
        format: PixelFormat::Rgb24,
        planes: vec![vec![10, 20, 30, 40, 50, 60]],
        strides: vec![6],
        pts: Some(0),
    };
    let out = to_rgba(&f, &stream(2, 1, 6, ColorRange::Full), 0).unwrap();
    assert_eq!(out.rgba, vec![10, 20, 30, 255, 40, 50, 60, 255]);
}

#[test]
fn a_jpeg_is_full_range_and_bt601_without_a_tag() {
    // The container of a 2009 camera carries no colour tag at all; a JPEG is full range and
    // BT.601 by definition, whatever the frame size (M37.2).
    let mut s = stream(1920, 1080, 0, ColorRange::Unspecified);
    s.codec_id = CodecId::Jpeg;
    let c = coefficients(&s);
    assert_eq!((c.ys, c.yoff), (256, 0), "a JPEG is full range");
    // BT.601's 409 scaled by 224/255 for the full range: BT.709 would be 403.
    assert_eq!(c.rv, 409 * 224 / 255, "a JPEG is BT.601 even at 1920 px");
    // The same stream as H.264 keeps the size rule and the limited default.
    let mut h = s.clone();
    h.codec_id = CodecId::H264;
    let c = coefficients(&h);
    assert_eq!((c.ys, c.yoff), (298, 16));
    assert_eq!(c.rv, 459, "HD without a tag is BT.709");
}

#[test]
fn the_matrix_from_the_container_beats_the_size() {
    let hd = stream(1920, 1080, 2, ColorRange::Limited);
    let sd = stream(640, 480, 2, ColorRange::Limited);
    assert_eq!(coefficients(&hd).rv, 459, "HD without a tag is BT.709");
    assert_eq!(coefficients(&sd).rv, 409, "SD without a tag is BT.601");
    let tagged = stream(640, 480, 1, ColorRange::Limited);
    assert_eq!(coefficients(&tagged).rv, 459, "the 709 tag beats the size");
}

#[test]
fn a_resampler_without_changes_copies() {
    let mut r = Resampler::new(48_000, 2, 48_000, 2);
    let mut out = Vec::new();
    r.push(&[0.1, 0.2, 0.3, 0.4], &mut out);
    assert_eq!(out, vec![0.1, 0.2, 0.3, 0.4]);
}

#[test]
fn the_resampler_doubles_the_rate() {
    let mut r = Resampler::new(24_000, 1, 48_000, 1);
    let mut out = Vec::new();
    r.push(&[0.0, 1.0, 0.0, 1.0], &mut out);
    // Roughly two output samples per input sample.
    assert!((out.len() as i64 - 8).abs() <= 1, "got {}", out.len());
}

#[test]
fn channels_are_laid_out_by_the_device() {
    let mut mono = [0.0];
    map_channels(&[0.5], &mut mono);
    assert_eq!(mono[0], 0.5);
    let mut stereo = [0.0, 0.0];
    map_channels(&[0.5], &mut stereo);
    assert_eq!(stereo, [0.5, 0.5]);
    let mut one = [0.0];
    map_channels(&[0.2, 0.4], &mut one);
    assert!((one[0] - 0.3).abs() < 1e-6);
}

#[test]
fn an_f32_audio_packet_reads_as_is() {
    let f = rff_core::AudioFrame {
        sample_rate: 48_000,
        channels: 1,
        format: rff_core::SampleFormat::F32,
        planes: vec![0.25f32.to_le_bytes().to_vec()],
        samples: 1,
        pts: Some(0),
    };
    let out = audio_to_f32(&f);
    assert_eq!(out.len(), 1);
    assert!((out[0] - 0.25).abs() < 1e-6);
}

#[test]
fn s16_audio_is_converted_to_f32() {
    let f = rff_core::AudioFrame {
        sample_rate: 44_100,
        channels: 1,
        format: rff_core::SampleFormat::S16,
        planes: vec![i16::MAX.to_le_bytes().to_vec()],
        samples: 1,
        pts: None,
    };
    let out = audio_to_f32(&f);
    assert!((out[0] - 1.0).abs() < 0.001);
}

#[test]
fn the_clock_counts_the_position_and_the_pause() {
    let mut w = WallClock::new();
    w.set(10.0);
    assert!((w.position() - 10.0).abs() < 1e-6);
    w.play();
    std::thread::sleep(Duration::from_millis(20));
    assert!(w.position() > 10.0);
    w.pause();
    let p = w.position();
    std::thread::sleep(Duration::from_millis(20));
    assert!((w.position() - p).abs() < 1e-6, "the position does not grow on pause");
}

#[test]
fn the_registry_knows_the_corpus_codecs() {
    let reg = codec_registry();
    for id in [CodecId::H264, CodecId::Hevc, CodecId::Aac] {
        assert!(reg.find_decoder(id).is_ok(), "no decoder for {id:?}");
    }
}

#[test]
fn the_duration_comes_from_the_container() {
    let mut s = stream(1920, 1080, 1, ColorRange::Limited);
    s.duration = Some(90); // 90 ticks of 1/30 s = 3 s
    let media = Media {
        demuxer: format_registry().open_demuxer("mp4", Box::new(std::io::empty())).unwrap(),
        video: Some(s),
        audio: None,
    };
    assert!((media.duration_s() - 3.0).abs() < 1e-9);
}

/// The indexer accepts `.avi`, `.ts` and `.webm` as video (`derive::VID_EXT`); the player has to
/// open each of them, or the file is promised and refused (M37.1). The list of extensions has
/// one owner — the indexer's — so this test reads it instead of copying it.
#[test]
fn every_video_extension_of_the_indexer_opens() {
    let reg = format_registry();
    for ext in photocat_core::derive::VID_EXT {
        let name = format_name(&reg, ext).unwrap_or_else(|| panic!("no demuxer for .{ext}"));
        assert!(
            reg.open_demuxer(name, Box::new(std::io::empty())).is_ok(),
            ".{ext} ({name}) has no working demuxer"
        );
    }
}

/// A format the converter cannot draw stops the player with the name of that format (M37.3):
/// before this, every frame of the file was dropped and the window stayed empty.
#[test]
fn a_frame_the_converter_cannot_draw_is_a_refusal() {
    let frames = Arc::new(FrameQueue::new(4));
    let shared = Arc::new(Shared::new());
    let clock = Arc::new(AudioClock::new());
    let ring = Arc::new(Ring::new());
    let control = Arc::new(Control::new());
    // No sound: the presentation follows the decoder.
    clock.state.store(2, Ordering::Relaxed);
    let mut f = yuv420(4, 2, 128, 128, 128);
    f.format = PixelFormat::Yuv420p12;
    frames.push(0.0, f);
    let (fr, sh, cl, ri, co) = (
        frames.clone(),
        shared.clone(),
        clock.clone(),
        ring.clone(),
        control.clone(),
    );
    std::thread::spawn(move || present_loop(fr, sh, cl, ri, co, stream(4, 2, 1, ColorRange::Limited), 0));
    let mut error = None;
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(10));
        if let Some(e) = shared.error.lock().ok().and_then(|e| e.clone()) {
            error = Some(e);
            break;
        }
    }
    let error = error.expect("the player must refuse a frame it cannot draw");
    assert!(error.contains("yuv420p12le"), "the reason names the format: {error}");
    assert!(!shared.playing.load(Ordering::Relaxed), "a refusal is not playback");
}

#[test]
fn the_reason_names_the_frame_format() {
    let mut f = yuv420(2, 2, 128, 128, 128);
    f.format = PixelFormat::Yuv422p10;
    assert_eq!(frame_error(&f), "the frame format yuv422p10le is not supported");
}

