//! The vocabulary of the help card and the tour (M41): nine topics of the reference, eleven steps
//! with their anchors and views, and the running tour. `model.rs` re-exports it, so the screens
//! name one vocabulary and the file budget keeps one file for one thing.

use photocat_core::i18n::{self, t};
use crate::icon::Icon;
use super::model::View;

/// A section of the help card (M41): the reference a person opens when the window is new. The
/// topics follow the order a person meets the functions.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum HelpTopic {
    #[default]
    Start,
    Views,
    Search,
    Tags,
    People,
    Albums,
    Integrity,
    Keys,
    Privacy,
}

impl HelpTopic {
    pub(crate) const ALL: [HelpTopic; 9] = [
        HelpTopic::Start,
        HelpTopic::Views,
        HelpTopic::Search,
        HelpTopic::Tags,
        HelpTopic::People,
        HelpTopic::Albums,
        HelpTopic::Integrity,
        HelpTopic::Keys,
        HelpTopic::Privacy,
    ];

    pub(crate) fn icon(self) -> Icon {
        match self {
            HelpTopic::Start => Icon::Help,
            HelpTopic::Views => Icon::PhotoLibrary,
            HelpTopic::Search => Icon::Search,
            HelpTopic::Tags => Icon::Label,
            HelpTopic::People => Icon::Face,
            HelpTopic::Albums => Icon::CollectionsBookmark,
            HelpTopic::Integrity => Icon::Verified,
            HelpTopic::Keys => Icon::Terminal,
            HelpTopic::Privacy => Icon::Info,
        }
    }

    pub(crate) fn label(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                HelpTopic::Start => "Getting started",
                HelpTopic::Views => "The views",
                HelpTopic::Search => "Search and filters",
                HelpTopic::Tags => "Tags and the AI model",
                HelpTopic::People => "People and faces",
                HelpTopic::Albums => "Albums and export",
                HelpTopic::Integrity => "Integrity and the archive",
                HelpTopic::Keys => "Keyboard and pointer",
                HelpTopic::Privacy => "Privacy and the network",
            },
        )
    }

    /// The paragraphs of the topic, English keys for `t()`: one line of the card is one idea.
    pub(crate) fn body(self) -> &'static [&'static str] {
        match self {
            HelpTopic::Start => &[
                "Connect a folder with the “+” of the working catalog, then press “Re-index” in its menu. The pass reads only new and changed files.",
                "The left panel is the map: the seven views, the path/date field and the filters. The right panel is the card of the selected file.",
                "Double-click a tile to open the full screen; the wheel zooms the frame, Esc returns to the grid.",
                "The originals are never modified. The app writes to its cache only; the one action that touches a file is “Empty the trash”, and it moves the file to the OS trash after a confirmation.",
            ],
            HelpTopic::Views => &[
                "“All files” shows the whole index by months. A click on a month heading, a year chip or a tag narrows it; the chips above the grid name every active filter.",
                "“Albums” is a tree of names and an order of files. “Calendar” walks the archive by year, month, week and day. “People” groups the faces the model found.",
                "“Duplicates & series” finds look-alike shots and marks the spare copy. “Integrity” compares two copies or a sha256 manifest. “Trash” keeps the files you set aside.",
                "A click holds one file, Ctrl-click adds another, Shift-click takes a range, Ctrl+A takes everything found. The selection bar above the status line says what can be done with it.",
            ],
            HelpTopic::Search => &[
                "The field in the top bar searches by the content of the photos (“Semantic”) or by the text recognized on them (“By text”).",
                "The “Search by path or date” field of the left panel is literal: “2024-05” finds May 2024, “vacation” finds a folder or a file with that word.",
                "“No date” and “No preview” are filters too: they count the files that need attention and show exactly those. A tag chip keeps the files where that tag is above its threshold.",
            ],
            HelpTopic::Tags => &[
                "CLIP tags are hints, not facts. A label is confident only when it leads the second label by the margin from “Settings → Tags”.",
                "The dictionary of labels and prompts lives in “Settings → Tags”; “Recompute the tags” applies an edit from the stored vectors, without reading the photos again.",
                "The model is downloaded only after consent in “Settings → AI model”. Weights are checked by sha256 and stored on disk; without the model the rest of the window works.",
            ],
            HelpTopic::People => &[
                "“Find faces” builds the groups. A name saves the group and matches it to the free faces at the end of every pass.",
                "An automatic match waits in “Quarantine” until you confirm it. “Not him” takes a face out of a group; a name pins a group and a split repairs a false merge.",
                "The closeness threshold and the lead over the next person are under “Tuning”. A false merge is fixed by a split; no file and no face row is ever deleted by it.",
            ],
            HelpTopic::Albums => &[
                "“+ New album” creates a node of the album tree; “Add to an album…” adds the picked files to it. The tree and the order are rows in the database.",
                "Renaming, moving and clearing an album change rows only. “Export to disk…” copies the files in album order after a plan is shown.",
            ],
            HelpTopic::Integrity => &[
                "“Compare the copies” reads two folders and answers what is missing, what differs and what is the same. “Write the manifest” writes a sha256 snapshot for a later check.",
                "The reminder to check counts from the settings and starts nothing by itself: “Check now” is a press. The report can be copied as text.",
            ],
            HelpTopic::Keys => &[
                "The mouse is enough for every action; the keys only make the frequent ones faster.",
                "Enter in the search field starts the search, Esc clears the selection or closes the full screen, Ctrl+A picks everything found.",
                "In the full screen: ← and → change the file, Space plays or pauses a video, I opens the card, F11 switches the system full screen, Esc leaves.",
                "A right click on a tile or a row opens the file menu: copy the path, copy the name, show the file in the file manager.",
            ],
            HelpTopic::Privacy => &[
                "The app has two network uses and no others: downloading model weights after a press, and one check of the releases page at GitHub, asked once.",
                "Nothing about the archive leaves the machine: no photo, path, name, date, tag, query or statistic is sent. Everything else works offline.",
            ],
        }
    }
}

/// A control the tour points at (M41). The rects are recorded while the frame draws, so the tour
/// never guesses where a widget landed in a narrow window or in another language.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TourAnchor {
    Brand,
    Catalog,
    Nav,
    Search,
    Filter,
    Details,
    Settings,
    NavGrid,
    NavAlbums,
    NavCalendar,
    NavPeople,
    NavDupes,
    NavIntegrity,
    NavTrash,
}

/// One step of the tour (M41): the control it points at, the view it shows and the two sentences
/// that explain it. The order is the order a person learns the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TourStep {
    Welcome,
    Catalog,
    Views,
    Search,
    Dupes,
    People,
    Albums,
    Calendar,
    Integrity,
    Trash,
    Settings,
}

impl TourStep {
    pub(crate) const ALL: [TourStep; 11] = [
        TourStep::Welcome,
        TourStep::Catalog,
        TourStep::Views,
        TourStep::Search,
        TourStep::Dupes,
        TourStep::People,
        TourStep::Albums,
        TourStep::Calendar,
        TourStep::Integrity,
        TourStep::Trash,
        TourStep::Settings,
    ];

    pub(crate) fn anchor(self) -> TourAnchor {
        match self {
            TourStep::Welcome => TourAnchor::Brand,
            TourStep::Catalog => TourAnchor::Catalog,
            TourStep::Views => TourAnchor::Nav,
            TourStep::Search => TourAnchor::Search,
            TourStep::Dupes => TourAnchor::NavDupes,
            TourStep::People => TourAnchor::NavPeople,
            TourStep::Albums => TourAnchor::NavAlbums,
            TourStep::Calendar => TourAnchor::NavCalendar,
            TourStep::Integrity => TourAnchor::NavIntegrity,
            TourStep::Trash => TourAnchor::NavTrash,
            TourStep::Settings => TourAnchor::Settings,
        }
    }

    /// The view the step shows behind the card: the control is always drawn in it.
    pub(crate) fn view(self) -> View {
        match self {
            TourStep::Dupes => View::Dupes,
            TourStep::People => View::Faces,
            TourStep::Albums => View::Albums,
            TourStep::Calendar => View::Calendar,
            TourStep::Integrity => View::Integrity,
            TourStep::Trash => View::Trash,
            _ => View::Grid,
        }
    }

    pub(crate) fn title(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                TourStep::Welcome => "Welcome to photocat",
                TourStep::Catalog => "The working catalog",
                TourStep::Views => "The seven views",
                TourStep::Search => "Search by meaning",
                TourStep::Dupes => "Duplicates and series",
                TourStep::People => "People",
                TourStep::Albums => "Albums",
                TourStep::Calendar => "The calendar",
                TourStep::Integrity => "Integrity",
                TourStep::Trash => "The trash",
                TourStep::Settings => "Settings",
            },
        )
    }

    pub(crate) fn body(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                TourStep::Welcome => "Everything for the family archive is in one window: the folder list on the left, the photos in the middle, the card on the right. The tour takes eleven short steps.",
                TourStep::Catalog => "The catalog block names the folder the views show. Its menu switches the scope, connects a new folder and starts the pass that reads only new and changed files.",
                TourStep::Views => "Library and tools, one click each. The number at the right explains the price before a click: groups, faces, files in the trash.",
                TourStep::Search => "“Semantic” finds a cake, the sea or a document; “By text” finds a word recognized on a photo. The path/date field and the chips below the navigation stay literal filters.",
                TourStep::Dupes => "The threshold decides what counts as the same shot. A group offers a “keep” and marks the spare copy; “Export the plan” writes a CSV into the cache — a report, not a deletion.",
                TourStep::People => "Faces are detected and grouped by the model. A name pins a group; an automatic match waits in the quarantine until you confirm it.",
                TourStep::Albums => "An album is a name and an order, never a copy. The same photos may lie in many albums; “Export to disk…” makes the copies the one explicit way.",
                TourStep::Calendar => "Year, month, week and day: the archive by time, with the size and the count of every period. A click walks deeper; the photos of the period stand below.",
                TourStep::Integrity => "Two copies or a manifest: the pass reads, compares and reports. It repairs nothing by itself and writes only its report.",
                TourStep::Trash => "The trash is a mark in the database: the file stays where it is. “Empty the trash” moves it to the OS trash only after a confirmation.",
                TourStep::Settings => "The language, the theme, the model, the tag dictionary, the preview profile and the external programs live here. Every change is saved at once.",
            },
        )
    }
}

/// The running tour (M41): the step and the view it should give back when it ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Tour {
    pub(crate) step: usize,
    pub(crate) return_view: View,
}

