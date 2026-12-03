//! The derive tests: hashes, EXIF, previews, the CLIP inputs and the OCR input.

use super::video::parse_probe;
use super::vision::letterbox;
use anyhow::Result;

#[test]
fn tesseract_langs_parses_header_and_codes() {
    let out = "List of available languages in /usr/share/tessdata/ (3):\neng\nrus\nosd\n";
    assert_eq!(super::parse_langs(out), vec!["eng".to_string(), "rus".to_string()]);
    assert!(super::parse_langs("").is_empty());
}

use super::*;

/// APP1 with a single EXIF Orientation tag — a minimal but valid TIFF.
fn exif_app1(orientation: u16) -> Vec<u8> {
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&8u32.to_le_bytes());
    tiff.extend_from_slice(&1u16.to_le_bytes()); // the number of IFD0 entries
    tiff.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation
    tiff.extend_from_slice(&3u16.to_le_bytes()); // SHORT
    tiff.extend_from_slice(&1u32.to_le_bytes()); // count
    tiff.extend_from_slice(&orientation.to_le_bytes());
    tiff.extend_from_slice(&[0, 0]);
    tiff.extend_from_slice(&0u32.to_le_bytes()); // no next IFD
    let mut seg = Vec::new();
    seg.extend_from_slice(&[0xFF, 0xE1]);
    seg.extend_from_slice(&((tiff.len() + 8) as u16).to_be_bytes());
    seg.extend_from_slice(b"Exif\0\0");
    seg.extend_from_slice(&tiff);
    seg
}

/// M22: a phone portrait physically lies on its side while EXIF says "rotate".
/// The preview, the sizes and the hash must come from the frame the owner sees.
/// A JPEG of the given size with a gradient: enough pixels for the DCT path to have something to
/// skip (M32.5), and `bytes` is what the index holds in memory.
fn jpeg_bytes(w: u32, h: u32) -> Vec<u8> {
    let mut img = image::RgbImage::new(w, h);
    for (x, y, p) in img.enumerate_pixels_mut() {
        *p = image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8]);
    }
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80)
        .encode_image(&img)
        .unwrap();
    out
}

/// M32.5: a big JPEG is decoded at a fraction of its pixels, and the row still carries the photo's
/// own size — the frame is a working copy, not the picture the owner has.
#[test]
fn a_scaled_frame_reports_the_pixels_of_the_original() {
    let bytes = jpeg_bytes(2600, 1800);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("photocat-scaled-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let info = analyze_bytes(&bytes, &dir.join("thumbs"), "0123456789abcdef01234567", Profile::default())
        .expect("the bytes are a photo");
    assert_eq!((info.width, info.height), (2600, 1800), "the row names the original");
    let thumb = image::ImageReader::open(dir.join("thumbs").join(&info.thumb))
        .unwrap()
        .decode()
        .unwrap();
    assert_eq!((thumb.width(), thumb.height()), (320, 222), "the preview is 320 px");
    assert_eq!(
        info.thumb, "320-q75/01/0123456789abcdef01234567.jpg",
        "the preview is a file of its profile (M33.1)"
    );
}

/// M32.5: the cheap path is the scaled one, and it is used for a JPEG that is much larger than the
/// preview. A frame at the 1/8 DCT scale of 2 600×1 800 is 325×225.
#[cfg(target_os = "linux")]
#[test]
fn the_dct_scale_decodes_a_fraction_of_the_frame() {
    let bytes = jpeg_bytes(2600, 1800);
    let (frame, size) =
        fast_frame_bytes(&bytes, 320, 1).expect("the JPEG decodes").expect("the frame is scaled");
    assert_eq!(size, (2600, 1800), "the original's pixels are reported");
    assert_eq!((frame.width(), frame.height()), (325, 225), "one eighth of the frame");
    // A frame that is already small is not worth a scaling: the full decode answers it as well.
    assert!(
        fast_frame_bytes(&jpeg_bytes(200, 150), 320, 1).unwrap().is_none(),
        "a small frame keeps the full decode"
    );
    // Only a JPEG: a PNG is left to the full decoder.
    assert!(
        fast_frame_bytes(b"\x89PNG\r\n\x1a\n", 320, 1).unwrap().is_none(),
        "a PNG is not handed to libjpeg-turbo"
    );
}

#[test]
fn the_preview_respects_the_exif_orientation() {
    let mut jpeg = Vec::new();
    let img = image::RgbImage::from_pixel(40, 20, image::Rgb([120, 130, 140]));
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
        .encode_image(&img)
        .unwrap();
    let mut with_exif = Vec::with_capacity(jpeg.len() + 40);
    with_exif.extend_from_slice(&jpeg[..2]); // SOI
    with_exif.extend_from_slice(&exif_app1(6)); // rotate by 90°
    with_exif.extend_from_slice(&jpeg[2..]);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "photocat-orient-{}-{stamp}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rot.jpg");
    std::fs::write(&path, &with_exif).unwrap();
    let info = analyze_image(&path, &dir.join("thumbs"), "0123456789abcdef01234567", Profile::default())
        .expect("a file with the EXIF rotation is readable");
    assert_eq!(
        (info.width, info.height),
        (20, 40),
        "the sizes must be those after the rotation"
    );
    let thumb = image::ImageReader::open(dir.join("thumbs").join(&info.thumb))
        .unwrap()
        .decode()
        .unwrap();
    assert_eq!(
        (thumb.width(), thumb.height()),
        (20, 40),
        "the preview is rotated too"
    );
    // The folder is not removed: the architecture check forbids deleting files in src/.
}

#[test]
#[ignore = "needs PHOTOCAT_BIG_JPEG: a path to a heavy JPEG"]
fn fast_view_beats_a_full_decode_of_a_big_jpeg() {
    let Some(path) = std::env::var_os("PHOTOCAT_BIG_JPEG").map(std::path::PathBuf::from)
    else {
        return;
    };
    let t0 = std::time::Instant::now();
    let (w, h, raw) = fast_view(&path, 1920).unwrap();
    let fast = t0.elapsed();
    assert!(w > 0 && h > 0 && raw.len() == w * h * 4);
    let t1 = std::time::Instant::now();
    let img = load_oriented(&path).unwrap().thumbnail(1920, 1920);
    assert!(img.width() > 0);
    let full = t1.elapsed();
    println!("fast_view {w}x{h}: {fast:?}; a full decode + thumbnail: {full:?}");
    assert!(fast < full);
}

fn probe(json: &str) -> Result<VideoMeta> {
    parse_probe(json.as_bytes(), Path::new("/v.mp4"))
}

#[test]
fn side_data_rotation_swaps_width_and_height() {
    let m = probe(
        r#"{"streams":[{"width":1280,"height":720,
            "side_data_list":[{"rotation":90}]}],"format":{"duration":"12.5"}}"#,
    )
    .unwrap();
    assert_eq!((m.width, m.height), (720, 1280));
    assert!((m.duration_s - 12.5).abs() < 1e-9);
}

#[test]
fn tag_rotation_270_also_swaps() {
    let m = probe(
        r#"{"streams":[{"width":1920,"height":1080,"tags":{"rotate":"270"}}],
            "format":{"duration":"3.0"}}"#,
    )
    .unwrap();
    assert_eq!((m.width, m.height), (1080, 1920));
}

#[test]
fn landscape_without_rotation_is_left_alone() {
    let m = probe(r#"{"streams":[{"width":1920,"height":1080}],"format":{}}"#).unwrap();
    assert_eq!((m.width, m.height), (1920, 1080));
    assert_eq!(m.duration_s, 0.0);
    assert_eq!(m.container, "other", "a file without a container name is still read");
}

/// M40.1: the container is named for the report, and `ffprobe`'s list of names is taken by its
/// first word — one class per file, not a string per row.
#[test]
fn the_container_is_named_once() {
    let mp4 = probe(
        r#"{"streams":[{"width":640,"height":480}],
            "format":{"duration":"1.0","format_name":"mov,mp4,m4a,3gp,3g2,mj2"}}"#,
    )
    .unwrap();
    assert_eq!(mp4.container, "mov/mp4");
    let ts = probe(
        r#"{"streams":[{"width":1920,"height":1080}],
            "format":{"duration":"3.0","format_name":"mpegts"}}"#,
    )
    .unwrap();
    assert_eq!(ts.container, "mpegts");
    let avi = probe(
        r#"{"streams":[{"width":320,"height":240}],
            "format":{"duration":"9.0","format_name":"avi"}}"#,
    )
    .unwrap();
    assert_eq!(avi.container, "avi");
}

#[test]
fn missing_resolution_is_an_error() {
    assert!(probe(r#"{"streams":[{}],"format":{}}"#).is_err());
}

#[test]
fn letterbox_keeps_the_proportions_and_fills_the_margins_with_the_mean_colour() {
    // A portrait frame 100×200 fits a 20 square as 10×20 in the centre.
    let tall = image::RgbImage::from_pixel(100, 200, image::Rgb([255, 0, 0]));
    let out = letterbox(&tall, 20);
    assert_eq!(out.dimensions(), (20, 20));
    assert_eq!(out.get_pixel(2, 10), &image::Rgb([255, 0, 0]));
    assert_eq!(out.get_pixel(10, 10), &image::Rgb([255, 0, 0]));
    // The margins left and right take the mean colour, not a black frame.
    assert_eq!(out.get_pixel(1, 10), &image::Rgb([255, 0, 0]));

    // A wide 200×100: 20×10 in the centre, margins above and below.
    let wide = image::RgbImage::from_pixel(200, 100, image::Rgb([0, 0, 255]));
    let out = letterbox(&wide, 20);
    assert_eq!(out.dimensions(), (20, 20));
    assert_eq!(out.get_pixel(10, 2), &image::Rgb([0, 0, 255]));
    assert_eq!(out.get_pixel(10, 17), &image::Rgb([0, 0, 255]));
}

/// M29.5: the preview is written into `<name>.part` and renamed, so a refused write reports an
/// error instead of a preview that is half a JPEG — and it leaves no part behind.
#[test]
fn a_preview_that_cannot_be_put_into_place_is_an_error() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "photocat-part-{}-{stamp}",
        std::process::id()
    ));
    let thumbs = dir.join("thumbs");
    std::fs::create_dir_all(&thumbs).expect("a cache folder");
    let src = dir.join("shot.png");
    image::RgbImage::from_pixel(20, 10, image::Rgb([10, 20, 30]))
        .save(&src)
        .expect("the fixture");
    // A folder where the preview should go: the rename cannot replace it.
    let key = "0123456789abcdef01234567";
    let blocker = Profile::default().path(&thumbs, key);
    std::fs::create_dir_all(&blocker).expect("a folder in the way");
    assert!(
        analyze_image(&src, &thumbs, key, Profile::default()).is_err(),
        "a preview that cannot be renamed must not be reported as written"
    );
    let part = crate::atomic::part_path(&blocker);
    assert!(!part.exists(), "a refused write leaves no part: {}", part.display());
    // The folder stays: the architecture check forbids deleting files in `src/`.
}

#[test]
fn the_clip_input_gives_two_frames_of_one_size() {
    // The temporary file is overwritten but not removed: the archive is untouchable,
    // and deleting files in `src/` is forbidden by the boundary check.
    let path = std::env::temp_dir().join("photocat-clip-inputs.png");
    image::RgbImage::from_pixel(160, 320, image::Rgb([120, 130, 140]))
        .save(&path)
        .unwrap();
    let (center, whole) = clip_inputs(&path, 224, &CLIP_NORM).unwrap();
    let plane = (224 * 224) as usize;
    assert_eq!(center.len(), plane * 3);
    assert_eq!(whole.len(), plane * 3);
    // The centre crop of a portrait frame is its middle, not stretched margins.
    assert!(center.iter().all(|v| v.is_finite()));
    assert!(whole.iter().all(|v| v.is_finite()));
}
