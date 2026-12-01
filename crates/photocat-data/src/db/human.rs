//! Numbers for the interface: sizes and durations.

use photocat_core::i18n::{self, Lang};

pub fn human(bytes: i64) -> String {
    human_with(bytes, ["B", "KiB", "MiB", "GiB", "TiB"])
}

/// The same as `human`, but with the units of the interface language (M21).
/// The number format is one, only the unit labels change, so the function lives here,
/// next to `human`, and not in `i18n`.
pub fn human_in(lang: photocat_core::i18n::Lang, bytes: i64) -> String {
    human_with(bytes, photocat_core::i18n::units(lang))
}

fn human_with(bytes: i64, units: [&str; 5]) -> String {
    let b = bytes as f64;
    let mut v = b;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{v:.0} {}", units[i])
    } else {
        format!("{v:.1} {}", units[i])
    }
}

/// How long ago a moment was, in the words of the interface: “just now”, “2 min ago”, “3 h ago”,
/// “2 d ago” (M35.2). `seconds` is the moment subtracted from `db::now()`; a negative value — the
/// clock was turned back — reads “just now” rather than a moment in the future.
pub fn ago_in(lang: Lang, seconds: i64) -> String {
    let s = seconds.max(0);
    if s < 60 {
        i18n::t(lang, "just now").to_string()
    } else if s < 3_600 {
        i18n::fill(lang, "{} min ago", &[(s / 60).to_string()])
    } else if s < 86_400 {
        i18n::fill(lang, "{} h ago", &[(s / 3_600).to_string()])
    } else {
        i18n::fill(lang, "{} d ago", &[(s / 86_400).to_string()])
    }
}

/// The video duration: `M:SS`, from an hour `H:MM:SS`. Rounded to the second.
pub fn duration(secs: f64) -> String {
    let total = secs.round().max(0.0) as u64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
