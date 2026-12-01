//! The small enums the settings hold: the grid, the theme, the cell view, the preview profile,
//! the album order and the passes of a catalog. Data, not labels — the words live in `i18n`.


/// How the grid shows files: grouped by months or one continuous ribbon (M17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridLayout {
    #[default]
    Months,
    Flat,
}

impl GridLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            GridLayout::Months => "months",
            GridLayout::Flat => "flat",
        }
    }

    /// An unknown value from an old DB means the default, never a panic.
    pub fn parse(value: &str) -> Self {
        match value {
            "flat" => GridLayout::Flat,
            _ => GridLayout::Months,
        }
    }
}

/// The interface theme (M22, ADR 0044): dark, light or follow the system.
/// The two palettes of the mock-up are `dark` and `light`; `system` takes the OS choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
            ThemeMode::System => "system",
        }
    }

    /// An unknown value from an old DB means the default, never a panic.
    pub fn parse(value: &str) -> Self {
        match value {
            "light" => ThemeMode::Light,
            "system" => ThemeMode::System,
            _ => ThemeMode::Dark,
        }
    }
}

/// How files are shown in the grid (M22): the mock-up tile, proportion rows or a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CellStyle {
    /// The mock-up tile: a 4:3 frame, the snapshot filling it (the sides are cut), the caption
    /// below.
    #[default]
    Tiles,
    /// Proportion rows: the row height comes from the slider, the tile width from the frame.
    Rows,
    /// A list: thumbnail, name, date, size.
    List,
}

impl CellStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            CellStyle::Tiles => "tiles",
            CellStyle::Rows => "rows",
            CellStyle::List => "list",
        }
    }

    /// An unknown value from an old DB means the default, never a panic.
    pub fn parse(value: &str) -> Self {
        match value {
            "rows" => CellStyle::Rows,
            "list" => CellStyle::List,
            _ => CellStyle::Tiles,
        }
    }
}

/// The size of a preview (M33.1): `Auto` is 320 × the screen scale, so a HiDPI window does not
/// upscale it; the other values are the long side in pixels. Together with `preview_quality` it
/// names a profile of the cache (`thumbs/320-q75/`), so a change never rewrites a preview in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewSize {
    #[default]
    Auto,
    Px256,
    Px320,
    Px480,
    Px640,
}

impl PreviewSize {
    pub const ALL: [PreviewSize; 5] = [
        PreviewSize::Auto,
        PreviewSize::Px256,
        PreviewSize::Px320,
        PreviewSize::Px480,
        PreviewSize::Px640,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            PreviewSize::Auto => "auto",
            PreviewSize::Px256 => "256",
            PreviewSize::Px320 => "320",
            PreviewSize::Px480 => "480",
            PreviewSize::Px640 => "640",
        }
    }

    /// An unknown value from an old DB means the default, never a panic.
    pub fn parse(value: &str) -> Self {
        match value {
            "256" => PreviewSize::Px256,
            "320" => PreviewSize::Px320,
            "480" => PreviewSize::Px480,
            "640" => PreviewSize::Px640,
            _ => PreviewSize::Auto,
        }
    }

    /// The long side for this size at a window scale of `scale`. `Auto` is 320 × the scale,
    /// rounded to 64 px, so the usual scales land on a whole number the settings can name.
    pub fn side(self, scale: f32) -> u32 {
        match self {
            PreviewSize::Auto => {
                let raw = 320.0 * scale.clamp(0.5, 4.0);
                (((raw / 64.0).round() * 64.0) as u32).clamp(256, 1280)
            }
            PreviewSize::Px256 => 256,
            PreviewSize::Px320 => 320,
            PreviewSize::Px480 => 480,
            PreviewSize::Px640 => 640,
        }
    }
}

/// The order of the album cards on the "Albums" screen (M22.20). It is a look, not data: the
/// album order (`position`) stays the order of the export whatever the cards show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlbumSort {
    /// The owner's own order — the order a sub-album takes on disk.
    #[default]
    Position,
    /// The album changed most recently first (a photo was added, the name changed).
    Updated,
    Name,
    Count,
    Size,
}

impl AlbumSort {
    pub const ALL: [AlbumSort; 5] = [
        AlbumSort::Position,
        AlbumSort::Updated,
        AlbumSort::Name,
        AlbumSort::Count,
        AlbumSort::Size,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AlbumSort::Position => "position",
            AlbumSort::Updated => "updated",
            AlbumSort::Name => "name",
            AlbumSort::Count => "count",
            AlbumSort::Size => "size",
        }
    }

    /// An unknown value from an old DB means the default, never a panic.
    pub fn parse(value: &str) -> Self {
        match value {
            "updated" => AlbumSort::Updated,
            "name" => AlbumSort::Name,
            "count" => AlbumSort::Count,
            "size" => AlbumSort::Size,
            _ => AlbumSort::Position,
        }
    }
}

/// The order of the tiles (M17). "Album order" (M19) works only inside the chosen
/// album; outside it reads as "date: newest first".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridSort {
    #[default]
    DateDesc,
    DateAsc,
    Name,
    SizeDesc,
    Album,
}

impl GridSort {
    pub fn as_str(self) -> &'static str {
        match self {
            GridSort::DateDesc => "date_desc",
            GridSort::DateAsc => "date_asc",
            GridSort::Name => "name",
            GridSort::SizeDesc => "size_desc",
            GridSort::Album => "album",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "date_asc" => GridSort::DateAsc,
            "name" => GridSort::Name,
            "size_desc" => GridSort::SizeDesc,
            "album" => GridSort::Album,
            _ => GridSort::DateDesc,
        }
    }
}

/// A pass an owner can switch off for one catalog (M26.9): the expensive analysis that says
/// something *about* a photo. Indexing itself is not a pass here — the grid, the duplicates and
/// the calendar need it for every catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pass {
    Faces,
    Tags,
    Text,
}

impl Pass {
    pub const ALL: [Pass; 3] = [Pass::Faces, Pass::Tags, Pass::Text];

    /// The key in the `root_passes` JSON: data, not a label.
    pub fn key(self) -> &'static str {
        match self {
            Pass::Faces => "faces",
            Pass::Tags => "tags",
            Pass::Text => "text",
        }
    }

    pub fn parse(s: &str) -> Option<Pass> {
        match s {
            "faces" => Some(Pass::Faces),
            "tags" => Some(Pass::Tags),
            "text" => Some(Pass::Text),
            _ => None,
        }
    }
}

