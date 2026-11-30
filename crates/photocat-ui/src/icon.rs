//! The drawn geometry of the interface (M22.8): the icons and the marks that paint them.
//!
//! photocat bundles no icon font and no image: a glyph is a few lines and circles of the painter,
//! so the binary does not grow and an icon always stands next to its word (docs/UI.md § Icons).

use photocat_data::db::FileRow;
use photocat_core::i18n::{self, t};
use crate::theme::theme;

/// A geometric icon of the window (M22.8). The names are the mock-up's Material Symbols, the
/// shapes are drawn by the painter: photocat bundles no icon font and no image, the binary does
/// not grow, and an icon always stands next to its word (docs/UI.md § Icons). The playback signs
/// (`Play`, `Pause`, `Prev`, `Next`, `Volume`) were the first of them and keep their geometry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    // Actions of the shell.
    Search,
    Close,
    Settings,
    DockToRight,
    Folder,
    FolderSpecial,
    CreateNewFolder,
    Sync,
    Refresh,
    // The map of the application.
    PhotoLibrary,
    Photo,
    Videocam,
    CollectionsBookmark,
    CalendarMonth,
    CalendarToday,
    Face,
    BurstMode,
    Verified,
    // Views and lists.
    Apps,
    GridView,
    ViewAgenda,
    ViewList,
    Sort,
    // Words that repeat everywhere.
    Add,
    Remove,
    Edit,
    MoveTo,
    ContentCopy,
    Download,
    Upload,
    Check,
    CheckCircle,
    // The face tile: an empty tick circle and a head with a slash (M22.26).
    Pick,
    NotHim,
    Delete,
    Restore,
    Stop,
    ArrowUp,
    ArrowDown,
    ArrowBack,
    ChevronLeft,
    ChevronRight,
    // The full screen and the files.
    ZoomIn,
    ZoomOut,
    FitScreen,
    OneToOne,
    Rotate,
    OpenInNew,
    Info,
    Warning,
    Location,
    Slideshow,
    TextFields,
    Preview,
    CompareArrows,
    Description,
    // Sections of the settings and the model.
    Psychology,
    Label,
    Inventory,
    Terminal,
    AutoAwesome,
    Calculate,
    Cleaning,
    // The player.
    Prev,
    Next,
    Play,
    Pause,
    Volume,
}


/// The stroke of a drawn icon. Not 1 px: a 1 px line of accent would be read as a selection
/// frame by the calendar check, and it is too thin to see at 14 px.
pub(crate) const ICON_W: f32 = 1.5;

/// An icon button of the playback bar: 32 px, the tooltip is mandatory.
pub(crate) fn icon_button(ui: &mut egui::Ui, icon: Icon, size: f32, hint: &str) -> egui::Response {
    icon_button_tone(ui, icon, size, None, hint)
}


/// The geometry of an icon: `s` is half the height of the shape, `c` its centre.
pub(crate) fn paint_icon(p: &egui::Painter, c: egui::Pos2, s: f32, icon: Icon, color: egui::Color32) {
    let pt = |x: f32, y: f32| egui::pos2(c.x + x * s, c.y + y * s);
    let st = egui::Stroke::new(ICON_W, color);
    let line = |a: egui::Pos2, b: egui::Pos2| {
        p.line_segment([a, b], st);
    };
    let seg = |pts: Vec<egui::Pos2>| {
        p.add(egui::Shape::line(pts, st));
    };
    let frame = |pts: Vec<egui::Pos2>| {
        p.add(egui::Shape::closed_line(pts, st));
    };
    let fill = |pts: Vec<egui::Pos2>| {
        p.add(egui::Shape::convex_polygon(
            pts,
            color,
            egui::Stroke::NONE,
        ));
    };
    let boxed = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_stroke(
            egui::Rect::from_min_max(pt(x0, y0), pt(x1, y1)),
            1.0,
            st,
            egui::StrokeKind::Inside,
        );
    };
    let block = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_filled(egui::Rect::from_min_max(pt(x0, y0), pt(x1, y1)), 1.0, color);
    };
    let disc = |x: f32, y: f32, r: f32| {
        p.circle_filled(pt(x, y), r * s, color);
    };
    let ring = |x: f32, y: f32, r: f32| {
        p.circle_stroke(pt(x, y), r * s, st);
    };
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| {
        let pts: Vec<egui::Pos2> = (0..=20)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / 20.0;
                pt(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        seg(pts)
    };
    // An arrowhead whose tip is `a` and which points along `d` (in icon units).
    let head = |a: egui::Pos2, d: egui::Vec2| {
        let len = d.length().max(0.001);
        let d = d / len;
        let n = egui::vec2(-d.y, d.x);
        fill(vec![
            a,
            a - d * s * 0.62 + n * s * 0.42,
            a - d * s * 0.62 - n * s * 0.42,
        ]);
    };
    let head_at = |radius: f32, angle: f32, dir: f32| {
        let a = pt(radius * angle.cos(), radius * angle.sin());
        head(a, egui::vec2(-angle.sin() * dir, angle.cos() * dir));
    };
    let folder = |plus: bool, sparkle: bool| {
        frame(vec![
            pt(-0.95, -0.5),
            pt(-0.3, -0.5),
            pt(-0.12, -0.25),
            pt(0.95, -0.25),
            pt(0.95, 0.75),
            pt(-0.95, 0.75),
        ]);
        if plus {
            line(pt(0.0, -0.02), pt(0.0, 0.52));
            line(pt(-0.28, 0.25), pt(0.28, 0.25));
        }
        if sparkle {
            fill(vec![
                pt(0.0, -0.02),
                pt(0.16, 0.25),
                pt(0.0, 0.52),
                pt(-0.16, 0.25),
            ]);
        }
    };
    match icon {
        Icon::Search => {
            ring(-0.15, -0.15, 0.62);
            line(pt(0.32, 0.32), pt(0.95, 0.95));
        }
        Icon::ZoomIn | Icon::ZoomOut => {
            ring(-0.1, -0.1, 0.6);
            line(pt(0.36, 0.36), pt(0.95, 0.95));
            line(pt(-0.42, -0.1), pt(0.22, -0.1));
            if matches!(icon, Icon::ZoomIn) {
                line(pt(-0.1, -0.42), pt(-0.1, 0.22));
            }
        }
        Icon::Close => {
            line(pt(-0.7, -0.7), pt(0.7, 0.7));
            line(pt(-0.7, 0.7), pt(0.7, -0.7));
        }
        Icon::Add => {
            line(pt(0.0, -0.85), pt(0.0, 0.85));
            line(pt(-0.85, 0.0), pt(0.85, 0.0));
        }
        Icon::Remove => {
            line(pt(-0.85, 0.0), pt(0.85, 0.0));
        }
        Icon::Check => seg(vec![pt(-0.85, 0.05), pt(-0.25, 0.65), pt(0.9, -0.7)]),
        // The mock-up's `sort`: three rails, the shortest at the bottom.
        Icon::Sort => {
            line(pt(-0.9, -0.55), pt(0.9, -0.55));
            line(pt(-0.9, 0.0), pt(0.45, 0.0));
            line(pt(-0.9, 0.55), pt(0.0, 0.55));
        }
        Icon::CheckCircle => {
            ring(0.0, 0.0, 0.92);
            seg(vec![pt(-0.45, 0.02), pt(-0.12, 0.38), pt(0.5, -0.38)]);
        }
        // The tick of a face tile before it is picked (M22.26).
        Icon::Pick => ring(0.0, 0.0, 0.9),
        // "Not him": a head and shoulders with a slash across them (M22.26).
        Icon::NotHim => {
            ring(0.0, -0.32, 0.38);
            arc(
                0.0,
                0.88,
                0.62,
                std::f32::consts::PI,
                2.0 * std::f32::consts::PI,
            );
            line(pt(-0.82, -0.82), pt(0.82, 0.82));
        }
        // The mock-up's `tune` (the icon of the settings dialog there): three rails with a knob
        // each. A 14 px gear reads as a sun, a rail reads at once.
        Icon::Settings => {
            for (y, x) in [(-0.6, -0.3), (0.0, 0.25), (0.6, -0.1)] {
                line(pt(-0.95, y), pt(x - 0.26, y));
                line(pt(x + 0.26, y), pt(0.95, y));
                disc(x, y, 0.22);
            }
        }
        Icon::DockToRight => {
            boxed(-0.95, -0.8, 0.95, 0.8);
            block(0.3, -0.8, 0.95, 0.8);
        }
        Icon::Folder => folder(false, false),
        Icon::FolderSpecial => folder(false, true),
        Icon::CreateNewFolder => folder(true, false),
        Icon::Sync => {
            arc(0.0, 0.0, 0.8, 0.15 * std::f32::consts::PI, 0.85 * std::f32::consts::PI);
            head_at(0.8, 0.85 * std::f32::consts::PI, 1.0);
            arc(0.0, 0.0, 0.8, 1.15 * std::f32::consts::PI, 1.85 * std::f32::consts::PI);
            head_at(0.8, 1.85 * std::f32::consts::PI, 1.0);
        }
        Icon::Refresh | Icon::Rotate => {
            arc(0.0, 0.0, 0.8, 0.2 * std::f32::consts::PI, 1.9 * std::f32::consts::PI);
            head_at(0.8, 1.9 * std::f32::consts::PI, 1.0);
        }
        Icon::Restore => {
            arc(0.0, 0.0, 0.8, 0.1 * std::f32::consts::PI, 1.8 * std::f32::consts::PI);
            head_at(0.8, 0.1 * std::f32::consts::PI, -1.0);
        }
        Icon::PhotoLibrary => {
            boxed(-0.95, -0.85, 0.45, 0.35);
            boxed(-0.45, -0.35, 0.95, 0.85);
            disc(-0.15, -0.05, 0.13);
            seg(vec![pt(-0.35, 0.72), pt(0.05, 0.32), pt(0.4, 0.6), pt(0.85, 0.15)]);
        }
        Icon::Photo => {
            boxed(-0.95, -0.75, 0.95, 0.75);
            disc(-0.42, -0.28, 0.16);
            seg(vec![
                pt(-0.9, 0.55),
                pt(-0.25, -0.1),
                pt(0.15, 0.3),
                pt(0.45, 0.0),
                pt(0.9, 0.45),
            ]);
        }
        Icon::Videocam => {
            boxed(-0.95, -0.55, 0.3, 0.55);
            fill(vec![pt(0.35, -0.15), pt(0.95, -0.6), pt(0.95, 0.6), pt(0.35, 0.15)]);
        }
        Icon::CollectionsBookmark => {
            block(-0.85, -0.8, -0.45, 0.85);
            block(-0.2, -0.8, 0.2, 0.85);
            block(0.45, -0.8, 0.85, 0.4);
        }
        Icon::CalendarMonth | Icon::CalendarToday => {
            boxed(-0.95, -0.75, 0.95, 0.9);
            block(-0.95, -0.75, 0.95, -0.4);
            if matches!(icon, Icon::CalendarToday) {
                disc(0.0, 0.25, 0.24);
            } else {
                for x in [-0.5, 0.0, 0.5] {
                    disc(x, 0.1, 0.15);
                    disc(x, 0.55, 0.15);
                }
            }
        }
        Icon::Face => {
            ring(0.0, 0.0, 0.92);
            disc(-0.33, -0.25, 0.16);
            disc(0.33, -0.25, 0.16);
            arc(0.0, -0.05, 0.48, 0.6, std::f32::consts::PI - 0.6);
        }
        Icon::BurstMode => {
            boxed(-0.95, -0.95, 0.25, 0.25);
            boxed(-0.55, -0.55, 0.65, 0.65);
            boxed(-0.15, -0.15, 0.95, 0.95);
        }
        Icon::Verified => {
            frame(vec![
                pt(0.0, -0.95),
                pt(0.85, -0.6),
                pt(0.75, 0.3),
                pt(0.0, 0.95),
                pt(-0.75, 0.3),
                pt(-0.85, -0.6),
            ]);
            seg(vec![pt(-0.4, 0.0), pt(-0.1, 0.32), pt(0.45, -0.35)]);
        }
        Icon::Delete => {
            line(pt(-0.85, -0.55), pt(0.85, -0.55));
            line(pt(-0.3, -0.55), pt(-0.3, -0.85));
            line(pt(0.3, -0.55), pt(0.3, -0.85));
            frame(vec![
                pt(-0.65, -0.55),
                pt(-0.5, 0.9),
                pt(0.5, 0.9),
                pt(0.65, -0.55),
            ]);
            line(pt(-0.2, -0.25), pt(-0.2, 0.6));
            line(pt(0.2, -0.25), pt(0.2, 0.6));
        }
        Icon::Apps => {
            block(-0.85, -0.85, -0.15, -0.15);
            block(0.15, -0.85, 0.85, -0.15);
            block(-0.85, 0.15, -0.15, 0.85);
            block(0.15, 0.15, 0.85, 0.85);
        }
        Icon::GridView => {
            boxed(-0.85, -0.85, -0.15, -0.15);
            boxed(0.15, -0.85, 0.85, -0.15);
            boxed(-0.85, 0.15, -0.15, 0.85);
            boxed(0.15, 0.15, 0.85, 0.85);
        }
        Icon::ViewAgenda => {
            block(-0.9, -0.9, 0.9, -0.38);
            block(-0.9, -0.26, 0.9, 0.26);
            block(-0.9, 0.38, 0.9, 0.9);
        }
        Icon::ViewList => {
            for y in [-0.6, 0.0, 0.6] {
                disc(-0.75, y, 0.15);
                line(pt(-0.4, y), pt(0.9, y));
            }
        }
        Icon::Edit => {
            fill(vec![
                pt(-0.9, 0.45),
                pt(0.45, -0.9),
                pt(0.9, -0.45),
                pt(-0.45, 0.9),
            ]);
            fill(vec![pt(-0.9, 0.45), pt(-0.45, 0.9), pt(-0.95, 0.95)]);
            line(pt(-0.55, 0.7), pt(0.75, -0.6));
        }
        Icon::MoveTo => {
            line(pt(-0.9, 0.0), pt(0.45, 0.0));
            head(pt(0.9, 0.0), egui::vec2(1.0, 0.0));
            line(pt(0.85, -0.8), pt(0.85, 0.8));
        }
        Icon::ContentCopy => {
            boxed(-0.9, -0.9, 0.35, 0.35);
            boxed(-0.35, -0.35, 0.9, 0.9);
        }
        Icon::Download => {
            line(pt(0.0, -0.9), pt(0.0, 0.3));
            head(pt(0.0, 0.7), egui::vec2(0.0, 1.0));
            seg(vec![
                pt(-0.9, 0.25),
                pt(-0.9, 0.9),
                pt(0.9, 0.9),
                pt(0.9, 0.25),
            ]);
        }
        Icon::Upload => {
            line(pt(0.0, 0.85), pt(0.0, -0.3));
            head(pt(0.0, -0.75), egui::vec2(0.0, -1.0));
            seg(vec![
                pt(-0.9, 0.25),
                pt(-0.9, 0.9),
                pt(0.9, 0.9),
                pt(0.9, 0.25),
            ]);
        }
        Icon::Stop => block(-0.72, -0.72, 0.72, 0.72),
        Icon::ArrowUp | Icon::ArrowDown => {
            let dir = if matches!(icon, Icon::ArrowUp) { -1.0 } else { 1.0 };
            line(pt(0.0, -dir * 0.85), pt(0.0, dir * 0.85));
            head(pt(0.0, dir * 0.95), egui::vec2(0.0, dir));
        }
        Icon::ArrowBack => {
            line(pt(0.85, 0.0), pt(-0.5, 0.0));
            head(pt(-0.9, 0.0), egui::vec2(-1.0, 0.0));
        }
        Icon::ChevronLeft => seg(vec![pt(0.4, -0.8), pt(-0.5, 0.0), pt(0.4, 0.8)]),
        Icon::ChevronRight => seg(vec![pt(-0.4, -0.8), pt(0.5, 0.0), pt(-0.4, 0.8)]),
        Icon::FitScreen => {
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                line(pt(sx * 0.9, sy * 0.4), pt(sx * 0.9, sy * 0.9));
                line(pt(sx * 0.4, sy * 0.9), pt(sx * 0.9, sy * 0.9));
            }
        }
        Icon::OneToOne => {
            boxed(-0.9, -0.8, 0.9, 0.8);
            line(pt(0.0, -0.8), pt(0.0, 0.8));
        }
        Icon::Location => {
            // The mock-up's `location_on`: a round head over a point.
            ring(0.0, -0.22, 0.52);
            line(pt(-0.37, 0.15), pt(0.0, 0.92));
            line(pt(0.37, 0.15), pt(0.0, 0.92));
        }
        Icon::OpenInNew => {
            seg(vec![
                pt(-0.9, -0.3),
                pt(-0.9, 0.9),
                pt(0.3, 0.9),
                pt(0.3, 0.4),
            ]);
            line(pt(-0.15, 0.15), pt(0.75, -0.75));
            seg(vec![pt(0.25, -0.9), pt(0.9, -0.9), pt(0.9, -0.25)]);
        }
        Icon::Info => {
            ring(0.0, 0.0, 0.92);
            disc(0.0, -0.42, 0.15);
            line(pt(0.0, -0.05), pt(0.0, 0.55));
        }
        Icon::Warning => {
            frame(vec![pt(0.0, -0.9), pt(0.92, 0.78), pt(-0.92, 0.78)]);
            line(pt(0.0, -0.32), pt(0.0, 0.28));
            line(pt(0.0, 0.5), pt(0.0, 0.62));
        }
        Icon::Slideshow => {
            boxed(-0.95, -0.75, 0.95, 0.75);
            fill(vec![pt(-0.2, -0.35), pt(-0.2, 0.35), pt(0.4, 0.0)]);
        }
        Icon::TextFields => {
            line(pt(-0.7, -0.8), pt(0.7, -0.8));
            line(pt(0.0, -0.8), pt(0.0, 0.85));
            line(pt(-0.35, 0.85), pt(0.35, 0.85));
        }
        Icon::Preview => {
            let eye = |up: f32| {
                let pts: Vec<egui::Pos2> = (0..=20)
                    .map(|i| {
                        let u = i as f32 / 20.0;
                        let x = -0.95 + 1.9 * u;
                        // A quadratic curve through the tips: 0 at the ends, `up` in the middle.
                        let y = up * 4.0 * u * (1.0 - u);
                        pt(x, y)
                    })
                    .collect();
                seg(pts)
            };
            eye(-0.75);
            eye(0.75);
            disc(0.0, 0.0, 0.24);
        }
        Icon::CompareArrows => {
            line(pt(-0.9, -0.38), pt(0.55, -0.38));
            head(pt(0.92, -0.38), egui::vec2(1.0, 0.0));
            line(pt(0.9, 0.38), pt(-0.55, 0.38));
            head(pt(-0.92, 0.38), egui::vec2(-1.0, 0.0));
        }
        Icon::Description => {
            frame(vec![
                pt(-0.7, -0.95),
                pt(0.35, -0.95),
                pt(0.7, -0.55),
                pt(0.7, 0.95),
                pt(-0.7, 0.95),
            ]);
            line(pt(0.35, -0.95), pt(0.35, -0.55));
            line(pt(0.35, -0.55), pt(0.7, -0.55));
            line(pt(-0.4, -0.1), pt(0.4, -0.1));
            line(pt(-0.4, 0.3), pt(0.4, 0.3));
            line(pt(-0.4, 0.7), pt(0.1, 0.7));
        }
        Icon::Psychology => {
            ring(0.0, -0.2, 0.62);
            line(pt(-0.5, 0.15), pt(-0.22, 0.45));
            line(pt(0.5, 0.15), pt(0.22, 0.45));
            line(pt(-0.25, 0.55), pt(0.25, 0.55));
            line(pt(-0.2, 0.8), pt(0.2, 0.8));
        }
        Icon::Label => {
            frame(vec![
                pt(-0.9, -0.7),
                pt(0.1, -0.7),
                pt(0.9, 0.0),
                pt(0.1, 0.7),
                pt(-0.9, 0.7),
            ]);
            disc(-0.45, 0.0, 0.16);
        }
        Icon::Inventory => {
            boxed(-0.9, -0.75, 0.9, 0.9);
            line(pt(-0.9, -0.3), pt(0.9, -0.3));
            line(pt(-0.25, -0.75), pt(-0.25, -0.3));
            line(pt(0.25, -0.75), pt(0.25, -0.3));
        }
        Icon::Terminal => {
            boxed(-0.95, -0.8, 0.95, 0.8);
            seg(vec![pt(-0.55, -0.35), pt(-0.2, 0.0), pt(-0.55, 0.35)]);
            line(pt(0.05, 0.35), pt(0.55, 0.35));
        }
        Icon::AutoAwesome => {
            fill(vec![pt(0.0, -0.95), pt(0.26, 0.0), pt(0.0, 0.95), pt(-0.26, 0.0)]);
            fill(vec![pt(-0.95, 0.0), pt(0.0, 0.26), pt(0.95, 0.0), pt(0.0, -0.26)]);
            disc(0.7, -0.7, 0.16);
        }
        Icon::Calculate => {
            boxed(-0.7, -0.95, 0.7, 0.95);
            line(pt(-0.7, -0.4), pt(0.7, -0.4));
            for y in [0.0, 0.45] {
                for x in [-0.35, 0.0, 0.35] {
                    disc(x, y, 0.13);
                }
            }
        }
        Icon::Cleaning => {
            line(pt(0.9, -0.9), pt(0.15, -0.15));
            fill(vec![
                pt(-0.05, 0.05),
                pt(0.3, 0.4),
                pt(-0.4, 0.95),
                pt(-0.85, 0.5),
            ]);
        }
        Icon::Play => {
            fill(vec![pt(-0.7, -1.0), pt(-0.7, 1.0), pt(1.0, 0.0)]);
        }
        Icon::Pause => {
            block(-0.64, -1.0, -0.2, 1.0);
            block(0.2, -1.0, 0.64, 1.0);
        }
        Icon::Prev | Icon::Next => {
            let dir = if matches!(icon, Icon::Next) { 1.0 } else { -1.0 };
            fill(vec![
                pt(-dir * 0.9, -1.0),
                pt(-dir * 0.9, 1.0),
                pt(dir * 0.4, 0.0),
            ]);
            block(
                if dir > 0.0 { 0.62 } else { -0.98 },
                -1.0,
                if dir > 0.0 { 0.98 } else { -0.62 },
                1.0,
            );
        }
        Icon::Volume => {
            fill(vec![
                pt(-1.0, -0.35),
                pt(-0.5, -0.35),
                pt(-0.05, -1.0),
                pt(-0.05, 1.0),
                pt(-0.5, 0.35),
                pt(-1.0, 0.35),
            ]);
            seg(vec![pt(0.2, -0.5), pt(0.6, 0.0), pt(0.2, 0.5)]);
        }
    }
}


/// The big play button in the centre of a video frame: before the start it is visible that
/// this is a video and not a photo, and one click starts it.
pub(crate) fn paint_play_overlay(ui: &egui::Ui, area: egui::Rect, lang: i18n::Lang) {
    let center = area.center();
    let p = ui.painter();
    let plate = egui::Rect::from_center_size(center, egui::vec2(76.0, 76.0));
    p.rect_filled(plate, 4.0, egui::Color32::from_black_alpha(150));
    p.rect_stroke(
        plate,
        4.0,
        egui::Stroke::new(2.0, egui::Color32::from_gray(235)),
        egui::StrokeKind::Inside,
    );
    paint_icon(
        p,
        center + egui::vec2(2.0, 0.0),
        20.0,
        Icon::Play,
        egui::Color32::from_gray(235),
    );
    // A caption on a backing plate: over a light frame the text is unreadable otherwise.
    let galley = p.layout_no_wrap(
        t(lang, "video · press ▶ to play").into(),
        egui::FontId::proportional(12.0),
        egui::Color32::from_gray(235),
    );
    let pos = egui::pos2(area.left() + 8.0, area.bottom() - 8.0 - galley.size().y);
    let bg = egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(4.0, 2.0));
    p.rect_filled(bg, 4.0, egui::Color32::from_black_alpha(130));
    p.galley(pos, galley, egui::Color32::from_gray(235));
}


/// The restore target of the trash: a round 24 px icon target on a tile or a row. The owner
/// asked for an icon instead of the word (M22.27, after the face targets of M22.26); the word
/// lives in the hint, so the action stays findable without a legend.
pub(crate) fn restore_icon(
    ui: &mut egui::Ui,
    f: &FileRow,
    rect: egui::Rect,
    lang: i18n::Lang,
) -> egui::Response {
    tile_icon_target(
        ui,
        egui::Id::unique(("restore", f.id)),
        rect,
        Icon::Restore,
        false,
        t(lang, "Restore: back into the usual views — the file was untouched on disk"),
    )
}

pub(crate) fn icon_button_tone(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    tone: Option<egui::Color32>,
    hint: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    #[cfg(test)]
    crate::app::note_target(hint, rect.intersect(ui.clip_rect()));
    let resp = resp
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let visuals = ui.style().interact(&resp);
    ui.painter().rect_filled(rect, 4.0, visuals.bg_fill);
    paint_icon(
        ui.painter(),
        rect.center(),
        size * 0.30,
        icon,
        tone.unwrap_or(visuals.fg_stroke.color),
    );
    resp
}

/// A round icon target over a tile: the tick circle, the "not him" slash and the trash's restore
/// glyph. The scrim keeps the glyph readable on any crop; the picked state takes the accent fill
/// (M22.26).
pub(crate) fn tile_icon_target(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    icon: Icon,
    active: bool,
    hint: &str,
) -> egui::Response {
    let resp = ui
        .interact(rect, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint);
    if ui.is_rect_visible(rect) {
        let th = theme(ui);
        let bg = if active {
            th.accent
        } else if resp.hovered() {
            egui::Color32::from_black_alpha(200)
        } else {
            egui::Color32::from_black_alpha(150)
        };
        ui.painter()
            .circle_filled(rect.center(), rect.width() * 0.5, bg);
        let color = if active {
            th.on_accent
        } else {
            egui::Color32::WHITE
        };
        paint_icon(ui.painter(), rect.center(), rect.width() * 0.30, icon, color);
    }
    resp
}
