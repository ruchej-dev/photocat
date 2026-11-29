//! The Albums screen (M27.6, step 5): the control row, the breadcrumb, the cards of the root,
//! the tree inside an album and the photos in their album order.

use crate::db::{self, FileRow};
use crate::i18n::{self, t, Lang};
use crate::ui::buttons::{word_button, WordButton};
use crate::ui::frame::{Cells, TILE_GAP};
use crate::ui::icon::Icon;
use crate::ui::screens::album_tree::{album_header, draw_album_tree};
use crate::ui::screens::album_cards::{
    album_card_size, album_cards_of, album_row_height, album_sort_label, draw_album_cards,
};
use crate::ui::screens::grid::draw_files;
use crate::ui::theme::dim;
use std::collections::{BTreeSet, HashSet};

/// What the album dialog does (M19): create, rename, move or delete.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AlbumDialog {
    New,
    Sub,
    Rename,
    Move,
    Delete,
}

impl AlbumDialog {
    pub(crate) fn title(self, lang: Lang) -> &'static str {
        match self {
            AlbumDialog::New => t(lang, "New album"),
            AlbumDialog::Sub => t(lang, "New sub-album"),
            AlbumDialog::Rename => t(lang, "Rename the album"),
            AlbumDialog::Move => t(lang, "Move the album"),
            AlbumDialog::Delete => t(lang, "Delete the album?"),
        }
    }
}

/// An action of the "Albums" panel: applied after the frame, when the texture borrows are
/// released (`M19`). The dialogs open separately.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AlbumAction {
    Select(i64),
    /// Back to the root: the cards of the top level albums (M22.20).
    Root,
    Up,
    Down,
    AddPicked,
    RemovePicked,
    FileUp,
    FileDown,
}

/// What the album actions of the frame need: the taken lists, the open album and the settings of
/// the screen. The presses come back in `AlbumsPress`.
pub(crate) struct AlbumsCtx<'a> {
    pub lang: Lang,
    pub items: &'a [db::FileRow],
    pub albums: &'a [db::AlbumNode],
    pub visible: &'a [usize],
    pub ordered: &'a [usize],
    pub selected: Option<i64>,
    pub expanded: &'a mut BTreeSet<i64>,
    pub browse: &'a mut bool,
    pub filter: &'a mut String,
    pub list: &'a mut bool,
    pub sort: &'a mut db::AlbumSort,
    pub picked: &'a BTreeSet<i64>,
    pub album_set: &'a HashSet<i64>,
    pub selected_file: Option<i64>,
    pub tile: f32,
}

/// What the Albums screen asked for this frame: applied once the rows are back in `App`.
#[derive(Default)]
pub(crate) struct AlbumsPress {
    pub action: Option<AlbumAction>,
    pub dialog: Option<AlbumDialog>,
    pub export: Option<i64>,
    pub save: bool,
    pub empty_click: bool,
}

/// The body of the Albums screen.
pub(crate) fn albums_body(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    app: &mut AlbumsCtx<'_>,
) -> AlbumsPress {
    let lang = app.lang;
    let mut press = AlbumsPress::default();
                // The control row of the screen (M22.20, the mock-up's `photocat_3`): the filter of
                // the album names, their order, the cards-or-list look, and the one main action of
                // the view with the accent. All of it is a look: the album order stays the data of
                // the export.
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if ui
                            .add(WordButton::primary(
                                Icon::CreateNewFolder,
                                t(lang, "+ New album"),
                            ))
                            .on_hover_text(t(
                                lang,
                                "an album is data only: the files on disk do not change",
                            ))
                            .clicked()
                        {
                            press.dialog = Some(AlbumDialog::New);
                        }
                        let mut list = *app.list;
                        for (value, icon, label) in [
                            (false, Icon::GridView, t(lang, "Cards")),
                            (true, Icon::ViewList, t(lang, "List")),
                        ] {
                            if ui
                                .add(WordButton::picked(icon, label, list == value).compact())
                                .on_hover_text(t(
                                    lang,
                                    "the album cards or rows, and its photos as tiles or a list",
                                ))
                                .clicked()
                            {
                                list = value;
                            }
                        }
                        if list != *app.list {
                            *app.list = list;
                            press.save = true;
                        }
                        let mut sort = *app.sort;
                        let resp = ui.add(WordButton::new(Icon::Sort, t(lang, "Sort")));
                        egui::Popup::menu(&resp).show(|ui| {
                            for value in db::AlbumSort::ALL {
                                ui.selectable_value(&mut sort, value, album_sort_label(value, lang));
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {}",
                                    t(lang, "now:"),
                                    album_sort_label(sort, lang)
                                ))
                                .size(11.0)
                                .color(dim(ui)),
                            );
                        });
                        if sort != *app.sort {
                            *app.sort = sort;
                            press.save = true;
                        }
                        ui.add(
                            egui::TextEdit::singleline(app.filter)
                                .hint_text(t(lang, "Filter the albums"))
                                .desired_width(150.0),
                        )
                        .on_hover_text(t(lang, "a part of the album name"));
                    });
                });
                ui.add_space(4.0);
                let chosen: Option<db::AlbumNode> = app.selected
                    .and_then(|id| app.albums.iter().find(|n| n.id == id).cloned());
                // The breadcrumb: the way up from the open album, one press per level (M22.20).
                if let Some(node) = &chosen {
                    let mut crumbs: Vec<(i64, String)> = Vec::new();
                    let mut at = node.parent_id;
                    for _ in 0..256 {
                        if at == 0 {
                            break;
                        }
                        let Some(up) = app.albums.iter().find(|n| n.id == at) else {
                            break;
                        };
                        crumbs.push((up.id, up.name.clone()));
                        at = up.parent_id;
                    }
                    crumbs.reverse();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui
                            .add(WordButton::small(
                                Icon::CollectionsBookmark,
                                t(lang, "All albums"),
                            ))
                            .on_hover_text(t(lang, "the cards of the top level albums"))
                            .clicked()
                        {
                            press.action = Some(AlbumAction::Root);
                        }
                        for (id, name) in &crumbs {
                            ui.label(egui::RichText::new("›").size(11.0).color(dim(ui)));
                            if ui
                                .add(WordButton::small(Icon::Folder, name))
                                .on_hover_text(t(lang, "open the album"))
                                .clicked()
                            {
                                press.action = Some(AlbumAction::Select(*id));
                            }
                        }
                    });
                    ui.add_space(2.0);
                    ui.separator();
                }
                let Some(node) = chosen.clone() else {
                    // The root of the albums: the cards of the top level, as in the mock-up. An
                    // album without parents is what the owner sees first.
                    if app.albums.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            t(
                                lang,
                                "Create the first album with “+ New album”: inside are the sub-albums and the photos in the order they will lie on disk.",
                            ),
                        );
                        ui.label(
                            egui::RichText::new(t(
                                lang,
                                "An album is a set of photos with an order and sub-albums. Data only: the files on disk do not change.",
                            ))
                            .size(11.0)
                            .color(dim(ui)),
                        );
                        return press;
                    }
                    let cards = album_cards_of(
                        app.albums,
                        0,
                        app.filter,
                        *app.sort,
                    );
                    if cards.is_empty() {
                        ui.add_space(8.0);
                        ui.label(i18n::fill(
                            lang,
                            "no album with the name “{}”",
                            &[app.filter.trim().to_string()],
                        ));
                        if word_button(ui, Icon::Close, t(lang, "Reset the filter")).clicked() {
                            app.filter.clear();
                        }
                        return press;
                    }
                    let list = *app.list;
                    egui::ScrollArea::vertical()
                        .id_salt("album-root-cards")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(id) = draw_album_cards(
                                ui,
                                ctx,
                                cells,
                                &cards,
                                app.items,
                                app.tile,
                                None,
                                list,
                                lang,
                            ) {
                                press.action = Some(AlbumAction::Select(id));
                            }
                        });
                    return press;
                };
                // The tree (M19) stays inside an album: there it is the nesting and the order the
                // cards cannot show. The root of the albums is the card grid alone (M22.20).
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .id_salt("album-tree")
                    .max_height(190.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if let Some(id) =
                            draw_album_tree(ui, app.albums, app.selected, app.expanded, lang)
                        {
                            press.action = Some(AlbumAction::Select(id));
                        }
                    });
                ui.separator();
                // M22.6: the open album is a card header — the name at 14 px and the facts of the
                // card in mono 11 — over the action row of the album itself.
                ui.add_space(4.0);
                album_header(ui, &node, lang);
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    if word_button(ui, Icon::Add, t(lang, "+ Sub-album")).clicked() {
                        press.dialog = Some(AlbumDialog::Sub);
                    }
                    if word_button(ui, Icon::Edit, t(lang, "Rename")).clicked() {
                        press.dialog = Some(AlbumDialog::Rename);
                    }
                    if word_button(ui, Icon::MoveTo, t(lang, "Move to…")).clicked() {
                        press.dialog = Some(AlbumDialog::Move);
                    }
                    if ui
                        .add_enabled(
                            node.position > 0,
                            WordButton::new(Icon::ArrowUp, t(lang, "Up")),
                        )
                        .on_hover_text(t(lang, "move the album up among its siblings"))
                        .clicked()
                    {
                        press.action = Some(AlbumAction::Up);
                    }
                    if ui
                        .add_enabled(
                            node.position + 1
                                < app.albums
                                    .iter()
                                    .filter(|n| n.parent_id == node.parent_id)
                                    .count() as i64,
                            WordButton::new(Icon::ArrowDown, t(lang, "Down")),
                        )
                        .on_hover_text(t(lang, "move the album down among its siblings"))
                        .clicked()
                    {
                        press.action = Some(AlbumAction::Down);
                    }
                    if ui
                        .add(WordButton::new(Icon::Delete, t(lang, "Delete the album")))
                        .on_hover_text(t(
                            lang,
                            "delete the rows of the album and its sub-albums; the files on disk stay",
                        ))
                        .clicked()
                    {
                        press.dialog = Some(AlbumDialog::Delete);
                    }
                });
                let children =
                    album_cards_of(app.albums, node.id, app.filter, *app.sort);
                if !children.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(t(lang, "Sub-albums"))
                            .size(11.0)
                            .color(dim(ui)),
                    );
                    // The cards scale with the "Tiles" slider, so a row of them can outgrow the
                    // window: one row is always whole, two rows at most, the rest scrolls, and the
                    // grid below keeps 220 px — many sub-albums must not hide the album's files.
                    let card_h = if *app.list {
                        album_row_height(app.tile)
                    } else {
                        album_card_size(app.tile).y
                    };
                    let room = (ui.available_height() - 220.0).clamp(card_h, card_h * 2.0 + TILE_GAP);
                    let list = *app.list;
                    egui::ScrollArea::vertical()
                        .id_salt("album-cards")
                        .max_height(room)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if let Some(id) = draw_album_cards(
                                ui,
                                ctx,
                                cells,
                                &children,
                                app.items,
                                app.tile,
                                app.selected,
                                list,
                                lang,
                            ) {
                                press.action = Some(AlbumAction::Select(id));
                            }
                        });
                }
                ui.add_space(6.0);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    // "All files" inside an album — a temporary look to gather photos into an album:
                    // otherwise the selection lives only in that grid (M18).
                    if ui
                        .add(WordButton::picked(
                            Icon::CollectionsBookmark,
                            t(lang, "In the album"),
                            !*app.browse,
                        ))
                        .on_hover_text(t(lang, "the photos of this album in its order"))
                        .clicked()
                    {
                        *app.browse = false;
                    }
                    if ui
                        .add(WordButton::picked(
                            Icon::PhotoLibrary,
                            t(lang, "All files"),
                            *app.browse,
                        ))
                        .on_hover_text(
                            t(
                                lang,
                                "a temporary look at the whole archive: pick photos and press “Add the picked ones”",
                            ),
                        )
                        .clicked()
                    {
                        *app.browse = true;
                    }
                    ui.separator();
                    let picked_now = app.picked.len();
                    if ui
                        .add_enabled(
                            picked_now > 0,
                            WordButton::new(
                                Icon::Add,
                                i18n::fill(
                                    lang,
                                    "Add the picked ones ({})",
                                    &[picked_now.to_string()],
                                ),
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "add the marked photos to the end of the album; a repeat does not duplicate rows",
                        ))
                        .clicked()
                    {
                        press.action = Some(AlbumAction::AddPicked);
                    }
                    let in_album = app
                        .picked
                        .iter()
                        .filter(|id| app.album_set.contains(id))
                        .count();
                    if ui
                        .add_enabled(
                            in_album > 0,
                            WordButton::new(
                                Icon::Remove,
                                i18n::fill(
                                    lang,
                                    "Remove from the album ({})",
                                    &[in_album.to_string()],
                                ),
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "the album rows go away; the files on disk do not change",
                        ))
                        .clicked()
                    {
                        press.action = Some(AlbumAction::RemovePicked);
                    }
                    let file_in_album =
                        app.selected_file.is_some_and(|id| app.album_set.contains(&id));
                    if ui
                        .add_enabled(
                            file_in_album,
                            WordButton::new(Icon::ArrowUp, t(lang, "File up")),
                        )
                        .on_hover_text(t(lang, "move the selected photo up in the album order"))
                        .clicked()
                    {
                        press.action = Some(AlbumAction::FileUp);
                    }
                    if ui
                        .add_enabled(
                            file_in_album,
                            WordButton::new(Icon::ArrowDown, t(lang, "File down")),
                        )
                        .on_hover_text(t(lang, "move the selected photo down in the album order"))
                        .clicked()
                    {
                        press.action = Some(AlbumAction::FileDown);
                    }
                    if ui
                        .add(WordButton::new(Icon::Download, t(lang, "Export to disk…")))
                        .on_hover_text(
                            t(
                                lang,
                                "file copies into a folder: the structure and order as in the album; nothing in the target is overwritten",
                            ),
                        )
                        .clicked()
                    {
                        press.export = Some(node.id);
                    }
                });
                if *app.browse {
                    ui.label(
                        egui::RichText::new(
                            t(
                                lang,
                                "A temporary look: the grid shows the whole archive. Pick photos and press “Add the picked ones”.",
                            ),
                        )
                        .size(11.0)
                        .color(dim(ui)),
                    );
                }
                ui.add_space(4.0);
                if app.visible.is_empty() {
                    ui.add_space(8.0);
                    ui.label(if *app.browse {
                        t(lang, "The archive has no photos under the current filter.")
                    } else if node.files == 0 {
                        t(
                            lang,
                            "The album has no files yet — switch to “All files”, pick photos and press “Add the picked ones”.",
                        )
                    } else {
                        t(lang, "Every file of the album is in the app trash — restore them or remove the rows.")
                    });
                    return press;
                }
                let bg = ui.interact(
                    ui.available_rect_before_wrap(),
                    egui::Id::unique("album-grid-empty"),
                    egui::Sense::click(),
                );
                egui::ScrollArea::vertical()
                    .id_salt("album-grid")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let row: Vec<&FileRow> = app.ordered.iter().map(|&i| &app.items[i]).collect();
                        draw_files(ui, ctx, cells, &row);
                    });
                if bg.clicked() && cells.clicked.is_none() {
                    press.empty_click = true;
                }
    press
}
