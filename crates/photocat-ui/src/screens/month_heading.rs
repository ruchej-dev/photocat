//! The month heading of the grid (M22.4, the former M13e): the groups in the chosen order, their
//! words and facts, and the heading pinned at the top edge while the group is on screen. Moved out
//! of `app.rs` in M27.6 step 6g; `app.rs` re-exports it for the content and the tests.

use photocat_data::db;
use photocat_core::i18n::{self, t};
use crate::text::num;
use crate::theme::{dim, theme};

/// Months in the chosen sort order; "No date" is always the last group (M17).
/// Inside a group the order comes from `ordered`, there is no second sort key.
pub(crate) fn month_groups(
    ordered: &[usize],
    items: &[db::FileRow],
    ascend: bool,
) -> Vec<(String, Vec<usize>)> {
    let mut by_month: std::collections::BTreeMap<String, Vec<usize>> =
        std::collections::BTreeMap::new();
    for &i in ordered {
        let key = items[i]
            .taken_at
            .as_deref()
            .map(|d| d.chars().take(7).collect::<String>())
            .filter(|k| k.len() == 7)
            .unwrap_or_else(|| "no date".into());
        by_month.entry(key).or_default().push(i);
    }
    let undated = by_month.remove("no date");
    let mut groups: Vec<(String, Vec<usize>)> = if ascend {
        by_month.into_iter().collect()
    } else {
        by_month.into_iter().rev().collect()
    };
    if let Some(ids) = undated {
        groups.push(("no date".into(), ids));
    }
    groups
}

/// A grid group heading: the month at 14 px, the file count and the volume at 11 px (as in PhotoPrism).
/// A month without a date is a separate last group, not a junk key at the top of the list.
pub(crate) fn month_header(
    ui: &mut egui::Ui,
    key: &str,
    files: usize,
    bytes: i64,
    lang: i18n::Lang,
) {
    month_row(ui, key, files, bytes, lang);
    ui.add_space(4.0);
}

/// The month title and its facts, without the spacing around: the group heading and the pinned
/// heading (M22.4) draw the same words, so they cannot drift apart.
fn month_labels(key: &str, files: usize, bytes: i64, lang: i18n::Lang) -> (String, String) {
    let title = if key == "no date" {
        t(lang, "No date").to_string()
    } else {
        match (key.get(0..4), key.get(5..7)) {
            (Some(y), Some(m)) => match (y.parse::<i32>(), m.parse::<usize>()) {
                (Ok(y), Ok(m)) if (1..=12).contains(&m) => {
                    format!("{} {y}", i18n::month_name(lang, m))
                }
                _ => key.to_string(),
            },
            _ => key.to_string(),
        }
    };
    let summary = i18n::fill(
        lang,
        "· {}, {}",
        &[i18n::count(lang, files, "file"), db::human_in(lang, bytes)],
    );
    (title, summary)
}

/// One heading row: the month at 14 px strong, the facts at 11 px in the numeric family.
fn month_row(ui: &mut egui::Ui, key: &str, files: usize, bytes: i64, lang: i18n::Lang) {
    let (title, summary) = month_labels(key, files, bytes, lang);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(14.0).strong());
        ui.label(num(ui, summary, 11.0).color(dim(ui)));
    });
}

/// A group heading as it was drawn this frame: where it lies and what it says. The pinned heading
/// (M22.4) needs the places to know which group is under the top edge of the grid area.
pub(crate) struct MonthHead {
    /// The top of the heading in window coordinates (it moves up with the scroll).
    pub(crate) top: f32,
    /// The heading with its spacing: the height the pinned heading takes.
    pub(crate) height: f32,
    pub(crate) key: String,
    pub(crate) files: usize,
    pub(crate) bytes: i64,
}

/// The month heading pinned at the top of the grid area (M22.4, the former M13e): while a group is
/// on screen its heading stays at the top edge, and the next group's heading pushes it out. It is
/// drawn over the grid on the canvas tone — not in a nested `ScrollArea`, so the grid keeps one
/// scroll of its own.
pub(crate) fn draw_sticky_month(
    ui: &mut egui::Ui,
    viewport: egui::Rect,
    heads: &[MonthHead],
    lang: i18n::Lang,
) {
    if heads.is_empty() || viewport.height() <= 1.0 {
        return;
    }
    let top = viewport.top();
    // The group whose heading has already gone above the top edge; the next group's heading is the
    // one that will push it out.
    let mut current: Option<&MonthHead> = None;
    let mut next_top = None;
    for head in heads {
        if head.top <= top + 0.5 {
            current = Some(head);
        } else {
            next_top = Some(head.top);
            break;
        }
    }
    let Some(current) = current else {
        return;
    };
    // The heading is still drawn in its own place (the first line of the group): nothing to pin yet.
    if current.top >= top - 0.5 {
        return;
    }
    let mut y = top;
    if let Some(next_top) = next_top {
        y = y.min(next_top - current.height);
    }
    // The next group's heading has pushed this one out completely.
    if y + current.height <= top {
        return;
    }
    let rect = egui::Rect::from_min_size(
        egui::pos2(viewport.left(), y),
        egui::vec2(viewport.width(), current.height),
    );
    // The tiles scroll under the heading: the canvas tone is opaque, so nothing shows through it.
    ui.painter()
        .with_clip_rect(viewport.intersect(ui.clip_rect()))
        .rect_filled(rect, 0.0, theme(ui).canvas);
    // The same row as the group heading, in a child area that does not advance the grid's cursor.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    month_row(&mut child, &current.key, current.files, current.bytes, lang);
}
