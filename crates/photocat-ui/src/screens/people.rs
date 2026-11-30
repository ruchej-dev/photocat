//! The body of the People screen (M27.6, step 5): the quarantine, the "all together" search
//! and the tiles of the faces. The settings block lives in `faces.rs`.

use photocat_data::db::{self, FileRow, Progress};
use photocat_ml::faces;
use photocat_core::i18n::{self, t, Lang};
use crate::buttons::WordButton;
use crate::frame::Cells;
use crate::icon::Icon;
use crate::screens::cards::{draw_face_cell, FaceCells, FaceTile};
use crate::screens::faces::FaceSettings;
pub(crate) use crate::screens::faces::FaceSettingsPress;
use crate::screens::grid::draw_files;
use crate::text::num;
use crate::theme::dim;
use std::collections::{HashMap, HashSet};

/// Everything the People screen draws from: the state taken out of `App` for the frame.
pub(crate) struct FacesCtx<'a> {
    pub lang: Lang,
    pub items: &'a [FileRow],
    pub clusters: &'a [db::FaceCluster],
    pub views: &'a [db::FaceView],
    pub proposals: &'a [db::FaceProposal],
    pub settings: &'a mut db::Settings,
    pub consent: &'a mut bool,
    pub plan: Option<&'a faces::MatchReport>,
    pub plan_at: Option<(f32, f32)>,
    pub plan_counting: bool,
    pub tuning_open: bool,
    pub quarantine_open: bool,
    pub pass_running: bool,
    pub pass_progress: Option<&'a Progress>,
    pub download_running: bool,
    pub download_progress: Option<&'a Progress>,
    pub todo: i64,
    pub images: i64,
    pub skipped: i64,
    pub faces_total: i64,
    pub photos: i64,
    pub selected: Option<i64>,
    pub picked: &'a mut HashSet<i64>,
    pub group_input: &'a mut String,
    pub picked_clusters: &'a HashSet<i64>,
    pub together: bool,
    pub label_input: &'a mut String,
    /// The name of this group is being saved (M29.3): the button spins and takes no second press.
    pub name_pending: bool,
    /// Why "Rebuild groups" cannot start now (M29.4): a pass is writing the faces it reads.
    pub recluster_reason: Option<String>,
}

/// What the People screen reported this frame: the settings press and the actions on the faces.
#[derive(Default)]
pub(crate) struct FacePress {
    pub settings: FaceSettingsPress,
    pub plan_request: bool,
    pub save_label: Option<String>,
    pub assign: Option<String>,
    pub split_picked: bool,
    pub unpicked: bool,
    pub confirm: Vec<i64>,
    pub reject: Vec<i64>,
    pub confirm_all: bool,
    pub together_toggle: bool,
}

/// The body of the People screen: the settings block, the quarantine, the "all together" search
/// and the tiles of the faces.
pub(crate) fn faces_body(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    face_cells: &mut FaceCells,
    app: &mut FacesCtx<'_>,
) -> FacePress {
    let lang = app.lang;
    let mut press = FacePress::default();
                // The settings of the screen open its page (M26.14): the model, its licence, its
                // download, the three thresholds and the two passes stand above the groups they
                // act on, not in the panel that is the map of the application. The block reports
                // the press, and the frame applies it once the tiles release their borrows.
                let model_here = faces::model_present(app.settings);
                let model_bytes = faces::model_bytes(app.settings);
                // The count of what the matching sliders would do starts off the UI thread once
                // the tiles release their borrow, whenever the thresholds are open and the count
                // is stale (M26.16).
                if app.tuning_open
                    && !app.plan_counting
                    && app.plan_at
                        != Some((app.settings.face_match, app.settings.face_match_margin))
                {
                    press.plan_request = true;
                }
                press.settings = FaceSettings {
                    lang,
                    threshold: &mut app.settings.face_threshold,
                    match_at: &mut app.settings.face_match,
                    match_margin: &mut app.settings.face_match_margin,
                    consent: app.consent,
                    model_here,
                    model_bytes,
                    downloading: app.download_running,
                    download_progress: app.download_progress,
                    pass_running: app.pass_running,
                    pass_progress: app.pass_progress,
                    clusters: app.clusters.len(),
                    faces: app.faces_total,
                    photos: app.photos,
                    todo: app.todo,
                    images: app.images,
                    skipped: app.skipped,
                    quarantine: app.proposals.len(),
                    open: app.tuning_open,
                    plan: app.plan,
                    plan_at: app.plan_at,
                    plan_counting: app.plan_counting,
                    recluster_reason: app.recluster_reason.clone(),
                }
                .draw(ui);
    if app.quarantine_open {
        quarantine_screen(ui, ctx, face_cells, app, &mut press);
    } else {
        together_switch(ui, app, &mut press);
        if app.together && app.picked_clusters.len() >= 2 {
            together_screen(ui, ctx, cells, app);
        } else {
            group_screen(ui, ctx, face_cells, app, &mut press);
        }
    }
    press
}

/// The quarantine of the automatic matches: one tile per proposal, answered one by one or all
/// at once. Nothing has joined a group until the tick.
fn quarantine_screen(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    face_cells: &mut FaceCells,
    app: &mut FacesCtx<'_>,
    press: &mut FacePress,
) {
    let lang = app.lang;
                // The quarantine (M26.17): the faces the matching step offers for the named
                // people. Nothing has joined a group — each tile waits for a confirmation, and a
                // turned-down face stays where it is and is not offered again.
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(t(lang, "Quarantine"))
                                .size(14.0)
                                .strong(),
                        );
                        let people = app.proposals
                            .iter()
                            .map(|p| p.target_id)
                            .collect::<HashSet<i64>>()
                            .len();
                        let facts = format!(
                            "{} · {}",
                            i18n::count(lang, app.proposals.len(), "proposal"),
                            i18n::count(lang, people, "person")
                        );
                        ui.label(num(ui, facts, 11.0).color(dim(ui)));
                    });
                    ui.label(t(
                        lang,
                        "Each face resembles a person you named. Nothing has joined a group: the tick confirms it, the crossed head turns it down and the face stays where it is.",
                    ));
                    if app.proposals.is_empty() {
                        ui.add_space(12.0);
                        ui.label(t(
                            lang,
                            "Nothing waits for confirmation. Name a group, then open “Tuning” and press “Look for the named people”: the close faces will be offered here.",
                        ));
                    } else {
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(WordButton::primary(
                                    Icon::CheckCircle,
                                    format!("{} ({})", t(lang, "Confirm all"), app.proposals.len()),
                                ))
                                .on_hover_text(t(
                                    lang,
                                    "every face below joins the person it resembles; a wrong one is split off on its tile afterwards",
                                ))
                                .clicked()
                            {
                                press.confirm_all = true;
                            }
                        });
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for p in app.proposals {
                                        draw_face_cell(
                                            ui,
                                            ctx,
                                            face_cells,
                                            &p.face,
                                            lang,
                                            FaceTile::Quarantine {
                                                target: &p.target_label,
                                                similarity: p.similarity,
                                            },
                                        );
                                    }
                                });
                            });
                        if let Some(id) = face_cells.confirmed.take() {
                            press.confirm.push(id);
                        }
                        if let Some(id) = face_cells.rejected.take() {
                            press.reject.push(id);
                        }
                    }
}

/// The "all together" switch: the photos that hold at least one face from each marked group.
fn together_switch(ui: &mut egui::Ui, app: &mut FacesCtx<'_>, press: &mut FacePress) {
    let lang = app.lang;
                // "All together": the photos that hold at least one face from each marked group.
                // The switch stands with the tiles it changes (M26.14) and counts them here, where
                // the faces of the frame are at hand.
                if app.picked_clusters.len() >= 2 {
                    let mut per_file: HashMap<i64, HashSet<i64>> = HashMap::new();
                    for f in app.views {
                        if let Some(cid) = f.cluster_id
                            && app.picked_clusters.contains(&cid)
                        {
                            per_file.entry(f.file_id).or_default().insert(cid);
                        }
                    }
                    let n = per_file
                        .values()
                        .filter(|set| app.picked_clusters.iter().all(|c| set.contains(c)))
                        .count();
                    if ui
                        .add_enabled(
                            n > 0,
                            WordButton::new(
                                Icon::Face,
                                if app.together {
                                    format!("{} ({n})", t(lang, "Show the photos (together)"))
                                } else {
                                    format!("{} ({n})", t(lang, "Photos with everyone together"))
                                },
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "show only photos that have a face from every marked group",
                        ))
                        .clicked()
                    {
                        press.together_toggle = true;
                    }
                }
}

/// The photos of the marked groups together, in the grid.
fn together_screen(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    app: &FacesCtx<'_>,
) {
    let lang = app.lang;
                    let mut per_file: HashMap<i64, HashSet<i64>> = HashMap::new();
                    for f in app.views {
                        if let Some(cid) = f.cluster_id
                            && app.picked_clusters.contains(&cid)
                        {
                            per_file.entry(f.file_id).or_default().insert(cid);
                        }
                    }
                    let ids: HashSet<i64> = per_file
                        .into_iter()
                        .filter(|(_, set)| app.picked_clusters.iter().all(|c| set.contains(c)))
                        .map(|(id, _)| id)
                        .collect();
                    let names: Vec<String> = app.clusters
                        .iter()
                        .filter(|c| app.picked_clusters.contains(&c.id))
                        .map(|c| {
                            if c.label.is_empty() {
                                t(lang, "no name").to_string()
                            } else {
                                c.label.clone()
                            }
                        })
                        .collect();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(t(lang, "Photos with everyone together"))
                                .size(14.0)
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new(names.join(" + "))
                                .size(12.0)
                                .color(dim(ui)),
                        );
                    });
                    let found = i18n::fill(lang, "photos: {}", &[ids.len().to_string()]);
                    ui.label(num(ui, found, 11.0).color(dim(ui)));
                    if ids.is_empty() {
                        ui.label(t(
                            lang,
                            "No photo has faces from all the marked groups.",
                        ));
                    }
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let row: Vec<&FileRow> =
                                app.items.iter().filter(|f| ids.contains(&f.id)).collect();
                            draw_files(ui, ctx, cells, &row);
                        });
}

/// The open group: its name, the naming row, the batch actions and the tiles.
fn group_screen(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    face_cells: &mut FaceCells,
    app: &mut FacesCtx<'_>,
    press: &mut FacePress,
) {
    let lang = app.lang;
                let faces_n = |n: usize| {
                    i18n::count(lang, n,"person")
                };
                let photos_n = |n: usize| {
                    i18n::count(lang, n,"photo")
                };

                let current = app.clusters
                    .iter()
                    .find(|c| Some(c.id) == app.selected)
                    .cloned();
                if let Some(c) = &current {
                    // The name of the group is a subheading of the view: 14 px, the facts in mono 11
                    // (M22.9) — the same rhythm as the album's own card header.
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if c.label.is_empty() {
                                t(lang, "no name").to_string()
                            } else {
                                c.label.clone()
                            })
                            .size(14.0)
                            .strong(),
                        );
                        let facts = format!(
                            "{} · {}",
                            faces_n(c.faces as usize),
                            photos_n(c.photos as usize)
                        );
                        ui.label(num(ui, facts, 11.0).color(dim(ui)));
                    });
                    ui.horizontal(|ui| {
                        ui.label(t(lang, "Person's name:"));
                        ui.add(
                            egui::TextEdit::singleline(app.label_input)
                                .hint_text(t(lang, "e.g. Lisa"))
                                .desired_width(220.0),
                        );
                        // M29.3: the write and the matching step run in a thread, so the button
                        // spins and is not clickable until the answer is on the bar.
                        let button = WordButton::new(Icon::Check, t(lang, "Save the name"));
                        let button = if app.name_pending {
                            button.pending()
                        } else {
                            button
                        };
                        let resp = ui.add(button);
                        let resp = if app.name_pending {
                            resp.on_hover_text(t(lang, "saving the name…"))
                        } else {
                            resp
                        };
                        if resp.clicked() {
                            press.save_label = Some(app.label_input.trim().to_string());
                        }
                    });
                    ui.label(t(
                        lang,
                        "A name pins the group: rebuilding by threshold will not shuffle it, and the closeness in “Tuning” adds faces only through the quarantine. A wrong merge is split by the crossed-head button on the tile and the view stays where it was; tick several strangers and “Split the picked” takes them all out at once.",
                    ));
                } else {
                    ui.label(
                        egui::RichText::new(t(
                            lang,
                            "Pick a group in the list to name it, or split the tiles.",
                        ))
                        .size(12.0)
                        .color(dim(ui)),
                    );
                }
                let shown: Vec<&db::FaceView> = app.views
                    .iter()
                    .filter(|f| app.selected.is_none() || f.cluster_id == app.selected)
                    .collect();
                // A batch naming: mark faces with the tick circle and give them one name.
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{}: {}",
                        t(lang, "People picked"),
                        app.picked.len()
                    ));
                    ui.add(
                        egui::TextEdit::singleline(app.group_input)
                            .hint_text(t(lang, "name for the picked people"))
                            .desired_width(220.0),
                    );
                    if ui
                        .add_enabled(
                            !app.picked.is_empty(),
                            WordButton::new(Icon::Label, t(lang, "Name the picked people")),
                        )
                        .on_hover_text(t(
                            lang,
                            "the picked faces move into one group; an empty name creates an unnamed group",
                        ))
                        .clicked()
                    {
                        press.assign = Some(app.group_input.trim().to_string());
                    }
                    // The inverse of naming (M26.10): the ticked strangers are different people,
                    // so each leaves the open group into its own new one.
                    if ui
                        .add_enabled(
                            app.selected.is_some() && !app.picked.is_empty(),
                            WordButton::new(
                                Icon::NotHim,
                                format!(
                                    "{} ({})",
                                    t(lang, "Split the picked"),
                                    app.picked.len()
                                ),
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "each picked face leaves this group into its own new one; the rest stay",
                        ))
                        .clicked()
                    {
                        press.split_picked = true;
                    }
                    if ui
                        .add_enabled(
                            !app.picked.is_empty(),
                            WordButton::new(Icon::Remove, t(lang, "Unpick")),
                        )
                        .clicked()
                    {
                        app.picked.clear();
                        press.unpicked = true;
                    }
                });
                if app.faces_total == 0 {
                    ui.add_space(12.0);
                    ui.label(t(
                        lang,
                        "No faces yet: press “Find faces” above (the face model is required).",
                    ));
                } else if shown.is_empty() {
                    ui.label(t(lang, "No faces in this group."));
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for f in &shown {
                                draw_face_cell(
                                    ui,
                                    ctx,
                                    face_cells,
                                    f,
                                    lang,
                                    FaceTile::Group {
                                        can_split: app.selected.is_some(),
                                    },
                                );
                            }
                        });
                    });
}
