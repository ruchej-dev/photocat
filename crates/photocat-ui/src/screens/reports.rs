//! The “Pass reports” window (M31.2): the last runs of every pass in one table, the whole line of
//! one run under it with its phases, and the table copied as text or as CSV.
//!
//! The row is written by the pass itself (M31.1) and moved while it runs (M31.2), so a pass that
//! was killed is in the table with the point it reached — the files done, the total it was
//! walking and the files it left. Nothing here writes a file: the two buttons put the table on the
//! clipboard and nothing else.

use photocat_core::i18n::{self, t, Lang};
use photocat_data::db::{self, runs::{Outcome, RunRow, KEEP}};
use crate::app::{dialog_height, dialog_width, App};
use crate::buttons::{icon_mark_color, word_button};
use crate::icon::Icon;
use crate::text::{caps_label, mono_width, num};
use crate::theme::{dim, theme, RADIUS_CTRL};
use crate::widgets::{dialog_frame, meta_row};

/// How many runs the window reads: a screenful of history, while the table keeps [`KEEP`].
pub(crate) const LISTED: usize = 50;

/// The height of one row of the table and the size of its numbers.
const ROW_H: f32 = 20.0;
const ROW_FONT: f32 = 10.0;
/// The air between two columns.
const COL_GAP: f32 = 12.0;

impl App {
    /// Read the last runs and open the window. It is the one moment the database is touched: the
    /// rows are held while the window is open, so a frame costs no query.
    pub(crate) fn open_reports(&mut self) {
        let lang = self.settings.lang;
        let read = db::open(&self.db_path).and_then(|c| db::runs::recent(&c, LISTED));
        match read {
            Ok(rows) => {
                self.reports_runs = rows;
                self.reports_selected = None;
                self.reports_open = true;
            }
            Err(e) => self.fail(format!(
                "{}: {e:#}",
                t(lang, "the reports could not be read")
            )),
        }
    }

    /// The window: a card (M22.10), the table of the last runs, the opened row under it and the
    /// three ways out — the two copies and “Close”.
    pub(crate) fn reports_modal(&mut self, ctx: &egui::Context) {
        if !self.reports_open {
            return;
        }
        let lang = self.settings.lang;
        let rows = &self.reports_runs;
        let mut selected = self.reports_selected;
        let mut close = false;
        let mut copy = None;
        let width = dialog_width(ctx, 860.0);
        let height = dialog_height(ctx, 620.0);
        let modal = egui::Modal::new(egui::Id::unique("photocat-reports"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_size(egui::vec2(width, height));
                    // The footer first: the two copies on the left, “Close” on the right, so a
                    // narrow window keeps the words of the card intact. Nothing is written to a
                    // file — the table goes to the clipboard and nowhere else.
                    egui::Panel::bottom("reports-footer").show(ui, |ui| {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            if word_button(ui, Icon::ContentCopy, t(lang, "Copy as text"))
                                .clicked()
                            {
                                copy = Some(CopyKind::Text);
                            }
                            if word_button(ui, Icon::ContentCopy, t(lang, "Copy as CSV"))
                                .clicked()
                            {
                                copy = Some(CopyKind::Csv);
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(12.0);
                                    if word_button(ui, Icon::Close, t(lang, "Close")).clicked()
                                    {
                                        close = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        icon_mark_color(ui, Icon::Description, 18.0, theme(ui).text_med);
                        ui.label(
                            egui::RichText::new(t(lang, "Pass reports"))
                                .size(14.0)
                                .strong(),
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        // A vertical of its own with a known width: in a horizontal row a label
                        // gets an unbounded width and would not wrap (it widens the whole card).
                        ui.allocate_ui_with_layout(
                            egui::vec2(width - 32.0, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(t(
                                            lang,
                                            "The last runs of every pass: what it read, how long it took and how many files it left. A pass writes its row when it starts, so a killed run is still here.",
                                        ))
                                        .size(11.0)
                                        .color(dim(ui)),
                                    )
                                    .wrap(),
                                );
                            },
                        );
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        caps_label(
                            ui,
                            &i18n::fill(
                                lang,
                                "the last {} runs of the {} kept",
                                &[rows.len().to_string(), KEEP.to_string()],
                            ),
                        );
                    });
                    ui.add_space(4.0);
                    // The table and the opened line of a run are one scroll: the report of a row
                    // stands directly under the row, so the numbers above it stay in sight, and
                    // the whole body takes what the footer, the title and the hints leave.
                    let inner = width - 24.0;
                    let body_h = (ui.available_height() - 8.0).max(80.0);
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(inner, body_h),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(inner);
                                egui::ScrollArea::vertical()
                                    .id_salt("reports-table")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.set_width(inner);
                                        if rows.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(t(
                                                        lang,
                                                        "Nothing has run yet: a pass writes its row when it starts — index a folder or run any pass, and it is here.",
                                                    ))
                                                    .size(11.0)
                                                    .color(dim(ui)),
                                                )
                                                .wrap(),
                                            );
                                            return;
                                        }
                                        let columns = columns(ui, rows, lang);
                                        columns.header(ui, lang);
                                        for row in rows {
                                            let picked = selected == Some(row.id);
                                            if columns.row(ui, row, picked, lang).clicked() {
                                                selected =
                                                    if picked { None } else { Some(row.id) };
                                            }
                                            if picked {
                                                ui.horizontal(|ui| {
                                                    ui.add_space(12.0);
                                                    ui.allocate_ui_with_layout(
                                                        egui::vec2(inner - 24.0, 0.0),
                                                        egui::Layout::top_down(egui::Align::Min),
                                                        |ui| {
                                                            ui.set_width(inner - 24.0);
                                                            run_detail(ui, row, lang);
                                                        },
                                                    );
                                                });
                                                ui.add_space(4.0);
                                            }
                                        }
                                    });
                            },
                        );
                    });
                },
            );
        });
        // The footer's presses: the two copies and the way out.
        self.reports_selected = selected;
        if resp.backdrop_response.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if let Some(kind) = copy {
            let text = match kind {
                CopyKind::Text => as_text(rows, lang),
                CopyKind::Csv => as_csv(rows),
            };
            ctx.copy_text(text);
            self.status = t(lang, "the pass reports are copied to the clipboard").into();
        }
        if close {
            self.reports_open = false;
            self.reports_runs.clear();
            self.reports_selected = None;
        }
    }
}

/// What a copy button puts on the clipboard.
#[derive(Clone, Copy)]
enum CopyKind {
    Text,
    Csv,
}

/// Where every column of the table ends, measured once per frame over the rows that are shown: a
/// header and its rows therefore share the same edges, and a narrow window keeps every column
/// instead of dropping one.
struct Columns {
    date_x: f32,
    kind_x: f32,
    files: f32,
    size: f32,
    time: f32,
    result: f32,
}

impl Columns {
    fn header(&self, ui: &mut egui::Ui, lang: Lang) {
        let th = theme(ui);
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(240.0), ROW_H),
            egui::Sense::hover(),
        );
        let p = ui.painter().with_clip_rect(rect);
        let y = rect.center().y;
        let font = egui::FontId::proportional(10.0);
        let color = th.text_dim;
        p.text(
            egui::pos2(rect.left() + self.date_x, y),
            egui::Align2::LEFT_CENTER,
            t(lang, "Date").to_uppercase(),
            font.clone(),
            color,
        );
        p.text(
            egui::pos2(rect.left() + self.kind_x, y),
            egui::Align2::LEFT_CENTER,
            t(lang, "Pass").to_uppercase(),
            font.clone(),
            color,
        );
        for (x, word) in [
            (self.files, "Files"),
            (self.size, "Size"),
            (self.time, "Time"),
            (self.result, "Result"),
        ] {
            p.text(
                egui::pos2(rect.left() + x, y),
                egui::Align2::RIGHT_CENTER,
                t(lang, word).to_uppercase(),
                font.clone(),
                color,
            );
        }
    }

    /// One run: the date, the pass, the files, the size, the time and the result, the whole row one
    /// click target. An interrupted or a stopped run says how many files it left, in the accent.
    fn row(&self, ui: &mut egui::Ui, r: &RunRow, picked: bool, lang: Lang) -> egui::Response {
        let th = theme(ui);
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(240.0), ROW_H),
            egui::Sense::click(),
        );
        let resp = resp.on_hover_text(t(
            lang,
            "Open the whole line and its phases: the folder, the media, the threads and where the time went",
        ));
        #[cfg(test)]
        crate::app::note_target(
            &format!("run {}", r.id),
            rect.intersect(ui.clip_rect()),
            resp.enabled(),
        );
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        if picked {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(RADIUS_CTRL as u8),
                th.accent_soft,
            );
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
                0.0,
                th.accent,
            );
        } else if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(RADIUS_CTRL as u8),
                th.field,
            );
        }
        let p = ui.painter().with_clip_rect(rect);
        let y = rect.center().y;
        let font = egui::FontId::monospace(ROW_FONT);
        let quiet = if picked { th.text } else { th.text_med };
        let at = |x: f32| egui::pos2(rect.left() + x, y);
        p.text(
            at(self.date_x),
            egui::Align2::LEFT_CENTER,
            run_date(&r.started_at),
            font.clone(),
            quiet,
        );
        p.text(
            at(self.kind_x),
            egui::Align2::LEFT_CENTER,
            &r.kind,
            font.clone(),
            quiet,
        );
        p.text(
            at(self.files),
            egui::Align2::RIGHT_CENTER,
            files_column(r),
            font.clone(),
            quiet,
        );
        p.text(
            at(self.size),
            egui::Align2::RIGHT_CENTER,
            if r.bytes > 0 {
                db::human_in(lang, r.bytes)
            } else {
                "—".to_string()
            },
            font.clone(),
            quiet,
        );
        p.text(
            at(self.time),
            egui::Align2::RIGHT_CENTER,
            seconds_text(r.seconds),
            font.clone(),
            quiet,
        );
        p.text(
            at(self.result),
            egui::Align2::RIGHT_CENTER,
            result_text(r, lang),
            font,
            outcome_color(r.outcome, ui),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp
    }
}

/// The edges of the table for these rows: the four right-aligned columns are as wide as their
/// widest value, so no row can push another one's numbers out of line.
fn columns(ui: &egui::Ui, rows: &[RunRow], lang: Lang) -> Columns {
    let width = ui.available_width().max(240.0);
    let widest = |f: &dyn Fn(&RunRow) -> String, caption: &str| {
        rows.iter()
            .map(|r| mono_width(ui, &f(r), ROW_FONT))
            .fold(mono_width(ui, caption, 10.0), f32::max)
    };
    let size_w = widest(
        &|r: &RunRow| {
            if r.bytes > 0 {
                db::human_in(lang, r.bytes)
            } else {
                "—".to_string()
            }
        },
        t(lang, "Size"),
    );
    let time_w = widest(&|r: &RunRow| seconds_text(r.seconds), t(lang, "Time"));
    let result_w = widest(&|r: &RunRow| result_text(r, lang), t(lang, "Result"));
    let result = width - 4.0;
    let time = result - result_w - COL_GAP;
    let size = time - time_w - COL_GAP;
    let files = size - size_w - COL_GAP;
    Columns {
        date_x: 8.0,
        kind_x: 118.0,
        files,
        size,
        time,
        result,
    }
}

/// The outcome of a run as the window says it: the word is the table's, the same in the copied
/// text. An interrupted or a stopped run carries the number of files it left, so a killed pass is
/// not a row of zeros.
pub(crate) fn result_text(r: &RunRow, lang: Lang) -> String {
    let word = outcome_word(r.outcome, lang);
    let left = r.left();
    if r.outcome != Outcome::Done && left > 0 {
        format!("{word} · {}", i18n::fill(lang, "{} left", &[left.to_string()]))
    } else {
        word.to_string()
    }
}

pub(crate) fn outcome_word(outcome: Outcome, lang: Lang) -> &'static str {
    t(
        lang,
        match outcome {
            Outcome::Done => "done",
            Outcome::Stopped => "stopped",
            Outcome::Interrupted => "interrupted",
            Outcome::Failed => "failed",
        },
    )
}

/// The tone of the result: a run that ended well is quiet, one that was interrupted or stopped is
/// in the accent — it is the row the owner has to look at — and a failure is in `danger`.
fn outcome_color(outcome: Outcome, ui: &egui::Ui) -> egui::Color32 {
    let th = theme(ui);
    match outcome {
        Outcome::Done => th.text_dim,
        Outcome::Stopped | Outcome::Interrupted => th.accent,
        Outcome::Failed => th.danger,
    }
}

/// The files of a row: what was done out of what the pass was walking. A row whose pass never
/// wrote a total (an older row, or a pass that died before the first batch) says so with a dash
/// instead of inventing "0/0".
pub(crate) fn files_column(r: &RunRow) -> String {
    if r.total <= 0 {
        "—".to_string()
    } else {
        format!("{}/{}", r.done, r.total)
    }
}

/// The start of a run in the window's clock: `2026-11-30 14:03`. A value that is not a timestamp
/// is shown as stored — a row written by hand stays readable.
pub(crate) fn run_date(text: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(text)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| text.chars().take(16).collect())
}

/// A duration as a table shows it: a tenth of a second under a minute, `M:SS` above it, so a
/// pass of 63 s is not "0:00" and a pass of 24 min is not "1 452.0 s".
pub(crate) fn seconds_text(secs: f64) -> String {
    if secs >= 60.0 {
        db::duration(secs)
    } else {
        format!("{secs:.1} s")
    }
}

/// The opened run: the pass and its outcome, the folder it read, both timestamps, the media and
/// the threads, the counters, the report line the CLI printed and the phases.
fn run_detail(ui: &mut egui::Ui, r: &RunRow, lang: Lang) {
    ui.horizontal(|ui| {
        ui.label(
            num(ui, format!("{} · {}", r.kind, outcome_word(r.outcome, lang)), 12.0)
                .color(outcome_color(r.outcome, ui)),
        );
        if r.outcome != Outcome::Done {
            let left = r.left();
            if left > 0 {
                ui.label(
                    egui::RichText::new(i18n::fill(lang, "{} left", &[left.to_string()]))
                        .size(11.0)
                        .color(theme(ui).accent),
                );
            } else if r.total <= 0 {
                ui.label(
                    egui::RichText::new(t(lang, "the pass reported no count"))
                        .size(11.0)
                        .color(dim(ui)),
                );
            }
        }
    });
    ui.add_space(4.0);
    if let Some(root) = r.root.as_deref().filter(|s| !s.is_empty()) {
        meta_row(ui, t(lang, "Folder"), root);
    }
    meta_row(ui, t(lang, "Started"), &run_date(&r.started_at));
    if let Some(done) = r.finished_at.as_deref() {
        meta_row(ui, t(lang, "Finished"), &run_date(done));
    }
    let mut media = Vec::new();
    if let Some(m) = r.media.as_deref().filter(|s| !s.is_empty()) {
        media.push(m.to_string());
    }
    media.push(i18n::count(lang, r.threads.max(0) as usize, "thread"));
    meta_row(ui, t(lang, "Media"), &media.join(" · "));
    let mut files = vec![i18n::position(lang, r.done.max(0) as usize, r.total.max(0) as usize)];
    if r.skipped > 0 {
        files.push(i18n::fill(lang, "skipped: {}", &[r.skipped.to_string()]));
    }
    if r.errors > 0 {
        files.push(i18n::fill(lang, "errors: {}", &[r.errors.to_string()]));
    }
    meta_row(ui, t(lang, "Files"), &files.join(" · "));
    ui.add_space(4.0);
    if !r.detail.is_empty() {
        caps_label(ui, t(lang, "Report"));
        ui.add(egui::Label::new(num(ui, &r.detail, 11.0)).wrap());
        ui.add_space(4.0);
    }
    let phases = r.phases();
    if !phases.is_empty() {
        caps_label(ui, t(lang, "Phases"));
        let line = phases
            .iter()
            .map(|(name, secs)| format!("{name} {}", seconds_text(*secs)))
            .collect::<Vec<_>>()
            .join(" · ");
        ui.add(egui::Label::new(num(ui, line, 11.0)).wrap());
    }
}

/// The table as text for a message: one header line and one line per run, the report line of the
/// run after it. The words are the window's own, so the copy is in the interface language.
pub(crate) fn as_text(rows: &[RunRow], lang: Lang) -> String {
    let mut out = format!(
        "{:<16}  {:<10}  {:>13}  {:>10}  {:>7}  {}\n",
        t(lang, "Date"),
        t(lang, "Pass"),
        t(lang, "Files"),
        t(lang, "Size"),
        t(lang, "Time"),
        t(lang, "Result"),
    );
    for r in rows {
        let size = if r.bytes > 0 {
            db::human_in(lang, r.bytes)
        } else {
            "—".to_string()
        };
        let mut line = format!(
            "{:<16}  {:<10}  {:>13}  {:>10}  {:>7}  {}",
            run_date(&r.started_at),
            r.kind,
            files_column(r),
            size,
            seconds_text(r.seconds),
            result_text(r, lang),
        );
        line.truncate(line.trim_end().len());
        out.push_str(&line);
        if !r.detail.is_empty() {
            out.push_str("  — ");
            out.push_str(&r.detail);
        }
        out.push('\n');
    }
    out
}

/// The table as CSV: one header line with English field names and one line per run, the numbers
/// as they are stored. The fields that can hold a comma, a quote or a newline — the folder and the
/// report line — are quoted the way RFC 4180 says.
pub(crate) fn as_csv(rows: &[RunRow]) -> String {
    let mut out = String::from(
        "id,started_at,finished_at,kind,root,media,threads,total,done,skipped,left,bytes,seconds,errors,outcome,detail\n",
    );
    for r in rows {
        let fields = [
            r.id.to_string(),
            csv_field(&r.started_at),
            csv_field(r.finished_at.as_deref().unwrap_or("")),
            csv_field(&r.kind),
            csv_field(r.root.as_deref().unwrap_or("")),
            csv_field(r.media.as_deref().unwrap_or("")),
            r.threads.to_string(),
            r.total.to_string(),
            r.done.to_string(),
            r.skipped.to_string(),
            r.left().to_string(),
            r.bytes.to_string(),
            format!("{:.3}", r.seconds),
            r.errors.to_string(),
            r.outcome.as_str().to_string(),
            csv_field(&r.detail),
        ];
        out.push_str(&fields.join(","));
        out.push('\n');
    }
    out
}

fn csv_field(text: &str) -> String {
    if text.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}
