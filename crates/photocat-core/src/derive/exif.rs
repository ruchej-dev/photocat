//! The EXIF facts: the date taken, the GPS point, the camera and the dates from a name or a file time.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// Metadata from EXIF.
#[derive(Default, Debug, Clone)]
pub struct Meta {
    pub taken_at: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub camera: Option<String>,
}

pub fn exif_meta(p: &Path) -> Meta {
    let Ok(f) = File::open(p) else { return Meta::default() };
    match exif::Reader::new().read_from_container(&mut BufReader::new(f)) {
        Ok(exif) => meta_from(&exif),
        Err(_) => Meta::default(),
    }
}

/// The same facts from bytes already in memory (M32.1): the index read the file once.
pub fn exif_meta_bytes(bytes: &[u8]) -> Meta {
    match exif::Reader::new().read_from_container(&mut std::io::Cursor::new(bytes)) {
        Ok(exif) => meta_from(&exif),
        Err(_) => Meta::default(),
    }
}

fn meta_from(exif: &exif::Exif) -> Meta {
    let mut out = Meta::default();
    if let Some(fld) = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY) {
        let s = fld.display_value().to_string();
        out.taken_at = parse_exif_dt(&s);
    }
    let lat = exif
        .get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY)
        .and_then(|f| to_deg(&f.value))
        .map(|v| {
            if gps_neg(exif, exif::Tag::GPSLatitudeRef, 'S') {
                -v
            } else {
                v
            }
        });
    let lon = exif
        .get_field(exif::Tag::GPSLongitude, exif::In::PRIMARY)
        .and_then(|f| to_deg(&f.value))
        .map(|v| {
            if gps_neg(exif, exif::Tag::GPSLongitudeRef, 'W') {
                -v
            } else {
                v
            }
        });
    if let (Some(a), Some(b)) = (lat, lon) {
        out.lat = Some(a);
        out.lon = Some(b);
    }
    let make = exif
        .get_field(exif::Tag::Make, exif::In::PRIMARY)
        .map(|f| f.display_value().to_string());
    let model = exif
        .get_field(exif::Tag::Model, exif::In::PRIMARY)
        .map(|f| f.display_value().to_string());
    out.camera = match (make, model) {
        (Some(a), Some(b)) => Some(if b.contains(a.trim()) { b.trim().to_string() } else { format!("{} {}", a.trim(), b.trim()) }),
        (Some(a), None) => Some(a.trim().to_string()),
        (None, Some(b)) => Some(b.trim().to_string()),
        _ => None,
    };
    out
}

fn gps_neg(exif: &exif::Exif, tag: exif::Tag, neg: char) -> bool {
    exif.get_field(tag, exif::In::PRIMARY)
        .map(|f| f.display_value().to_string().to_ascii_uppercase().starts_with(neg))
        .unwrap_or(false)
}

fn to_deg(v: &exif::Value) -> Option<f64> {
    match v {
        exif::Value::Rational(r) if r.len() == 3 => Some(
            r[0].to_f64() + r[1].to_f64() / 60.0 + r[2].to_f64() / 3600.0,
        ),
        _ => None,
    }
}

fn parse_exif_dt(s: &str) -> Option<String> {
    // kamadak yields "2022-09-01 08:47:14"
    let s = s.trim();
    let (d, t) = s.split_once(' ')?;
    let (y, m, day) = {
        let mut it = d.split('-');
        (it.next()?, it.next()?, it.next()?)
    };
    let (hh, mm, ss) = {
        let mut it = t.split(':');
        (it.next()?, it.next()?, it.next().unwrap_or("00"))
    };
    let ss = ss.split('.').next().unwrap_or("00");
    Some(format!("{y:0>4}-{m:0>2}-{day:0>2}T{hh:0>2}:{mm:0>2}:{ss:0>2}"))
}

/// The EXIF orientation from bytes already in memory (M32.5): the DCT-scaled decode of a photo
/// has no orientation of its own, so the index reads it from the buffer it already holds.
pub fn orientation_from_bytes(bytes: &[u8]) -> Option<u8> {
    let exif = exif::Reader::new()
        .read_from_container(&mut std::io::Cursor::new(bytes))
        .ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)
        .map(|v| v as u8)
}

/// A date from a name like IMG_20240517_144243 / P_20190410_102958 / VID_20230107_203018.
pub fn filename_date(p: &Path) -> Option<String> {
    let name = p.file_name()?.to_str()?;
    let b = name.as_bytes();
    let mut i = 0;
    while i + 15 <= b.len() {
        if b[i..i + 8].iter().all(u8::is_ascii_digit)
            && b.get(i + 8) == Some(&b'_')
            && b[i + 9..i + 15].iter().all(u8::is_ascii_digit)
        {
            let d = &name[i..i + 8];
            let t = &name[i + 9..i + 15];
            let (y, m, day) = (&d[0..4], &d[4..6], &d[6..8]);
            let (hh, mm, ss) = (&t[0..2], &t[2..4], &t[4..6]);
            let ok = plausible(y, m, day, hh, mm);
            if ok {
                return Some(format!("{y}-{m}-{day}T{hh}:{mm}:{ss}"));
            }
        }
        i += 1;
    }
    None
}

fn plausible(y: &str, m: &str, d: &str, hh: &str, mm: &str) -> bool {
    let (Ok(y), Ok(m), Ok(d), Ok(hh), Ok(mm)) = (
        y.parse::<i32>(),
        m.parse::<u32>(),
        d.parse::<u32>(),
        hh.parse::<u32>(),
        mm.parse::<u32>(),
    ) else {
        return false;
    };
    (1990..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) && hh < 24 && mm < 60
}

pub fn mtime_date(p: &Path) -> Option<String> {
    let md = std::fs::metadata(p).ok()?;
    let t = md.modified().ok()?;
    let secs = t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    let dt = chrono::DateTime::from_timestamp(secs, 0)?;
    Some(dt.format("%Y-%m-%dT%H:%M:%S").to_string())
}

