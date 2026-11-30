//! The painter a glyph is drawn with: the centre, the half-size, the stroke and the
//! primitives every icon of the window is built from.

use super::Icon;
use super::ICON_W;

pub(super) struct Brush<'a> {
    p: &'a egui::Painter,
    c: egui::Pos2,
    s: f32,
    color: egui::Color32,
    st: egui::Stroke,
}

impl<'a> Brush<'a> {
    pub(super) fn new(p: &'a egui::Painter, c: egui::Pos2, s: f32, color: egui::Color32) -> Self {
        Self { p, c, s, color, st: egui::Stroke::new(ICON_W, color) }
    }

    pub(super) fn pt(&self, x: f32, y: f32) -> egui::Pos2 {
        egui::pos2(self.c.x + x * self.s, self.c.y + y * self.s)
    }

    pub(super) fn line(&self, a: egui::Pos2, b: egui::Pos2) {
        self.p.line_segment([a, b], self.st);
    }

    pub(super) fn seg(&self, pts: Vec<egui::Pos2>) {
        self.p.add(egui::Shape::line(pts, self.st));
    }

    pub(super) fn frame(&self, pts: Vec<egui::Pos2>) {
        self.p.add(egui::Shape::closed_line(pts, self.st));
    }

    pub(super) fn fill(&self, pts: Vec<egui::Pos2>) {
        self.p
            .add(egui::Shape::convex_polygon(pts, self.color, egui::Stroke::NONE));
    }

    pub(super) fn boxed(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.p.rect_stroke(
            egui::Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1)),
            1.0,
            self.st,
            egui::StrokeKind::Inside,
        );
    }

    pub(super) fn block(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.p.rect_filled(
            egui::Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1)),
            1.0,
            self.color,
        );
    }

    pub(super) fn disc(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.pt(x, y), r * self.s, self.color);
    }

    pub(super) fn ring(&self, x: f32, y: f32, r: f32) {
        self.p.circle_stroke(self.pt(x, y), r * self.s, self.st);
    }

    pub(super) fn arc(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
        let pts: Vec<egui::Pos2> = (0..=20)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / 20.0;
                self.pt(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.seg(pts);
    }

    // An arrowhead whose tip is `a` and which points along `d` (in icon units).
    pub(super) fn head(&self, a: egui::Pos2, d: egui::Vec2) {
        let len = d.length().max(0.001);
        let d = d / len;
        let n = egui::vec2(-d.y, d.x);
        self.fill(vec![
            a,
            a - d * self.s * 0.62 + n * self.s * 0.42,
            a - d * self.s * 0.62 - n * self.s * 0.42,
        ]);
    }

    pub(super) fn head_at(&self, radius: f32, angle: f32, dir: f32) {
        let a = self.pt(radius * angle.cos(), radius * angle.sin());
        self.head(a, egui::vec2(-angle.sin() * dir, angle.cos() * dir));
    }

    pub(super) fn folder(&self, plus: bool, sparkle: bool) {
        self.frame(vec![
            self.pt(-0.95, -0.5),
            self.pt(-0.3, -0.5),
            self.pt(-0.12, -0.25),
            self.pt(0.95, -0.25),
            self.pt(0.95, 0.75),
            self.pt(-0.95, 0.75),
        ]);
        if plus {
            self.line(self.pt(0.0, -0.02), self.pt(0.0, 0.52));
            self.line(self.pt(-0.28, 0.25), self.pt(0.28, 0.25));
        }
        if sparkle {
            self.fill(vec![
                self.pt(0.0, -0.02),
                self.pt(0.16, 0.25),
                self.pt(0.0, 0.52),
                self.pt(-0.16, 0.25),
            ]);
        }
    }

    /// The geometry of an icon, dispatched over the icon's groups.
    pub(super) fn paint(&self, icon: Icon) {
        match icon {
            Icon::Search => self.icon_search(),
            Icon::ZoomIn | Icon::ZoomOut => self.icon_zoom_in(icon),
            Icon::Close => self.icon_close(),
            Icon::Add => self.icon_add(),
            Icon::Remove => self.icon_remove(),
            Icon::Check => self.icon_check(),
            Icon::Sort => self.icon_sort(),
            Icon::CheckCircle => self.icon_check_circle(),
            Icon::Pick => self.icon_pick(),
            Icon::NotHim => self.icon_not_him(),
            Icon::Settings => self.icon_settings(),
            Icon::DockToRight => self.icon_dock_to_right(),
            Icon::Folder => self.icon_folder(),
            Icon::FolderSpecial => self.icon_folder_special(),
            Icon::CreateNewFolder => self.icon_create_new_folder(),
            Icon::Sync => self.icon_sync(),
            Icon::Refresh | Icon::Rotate => self.icon_refresh(),
            Icon::Restore => self.icon_restore(),
            Icon::PhotoLibrary => self.icon_photo_library(),
            Icon::Photo => self.icon_photo(),
            Icon::Videocam => self.icon_videocam(),
            Icon::CollectionsBookmark => self.icon_collections_bookmark(),
            Icon::CalendarMonth | Icon::CalendarToday => self.icon_calendar_month(icon),
            Icon::Face => self.icon_face(),
            Icon::BurstMode => self.icon_burst_mode(),
            Icon::Verified => self.icon_verified(),
            Icon::Delete => self.icon_delete(),
            Icon::Apps => self.icon_apps(),
            Icon::GridView => self.icon_grid_view(),
            Icon::ViewAgenda => self.icon_view_agenda(),
            Icon::ViewList => self.icon_view_list(),
            Icon::Edit => self.icon_edit(),
            Icon::MoveTo => self.icon_move_to(),
            Icon::ContentCopy => self.icon_content_copy(),
            Icon::Download => self.icon_download(),
            Icon::Upload => self.icon_upload(),
            Icon::Stop => self.icon_stop(),
            Icon::ArrowUp | Icon::ArrowDown => self.icon_arrow_up(icon),
            Icon::ArrowBack => self.icon_arrow_back(),
            Icon::ChevronLeft => self.icon_chevron_left(),
            Icon::ChevronRight => self.icon_chevron_right(),
            Icon::FitScreen => self.icon_fit_screen(),
            Icon::OneToOne => self.icon_one_to_one(),
            Icon::Location => self.icon_location(),
            Icon::OpenInNew => self.icon_open_in_new(),
            Icon::Info => self.icon_info(),
            Icon::Warning => self.icon_warning(),
            Icon::Slideshow => self.icon_slideshow(),
            Icon::TextFields => self.icon_text_fields(),
            Icon::Preview => self.icon_preview(),
            Icon::CompareArrows => self.icon_compare_arrows(),
            Icon::Description => self.icon_description(),
            Icon::Psychology => self.icon_psychology(),
            Icon::Label => self.icon_label(),
            Icon::Inventory => self.icon_inventory(),
            Icon::Terminal => self.icon_terminal(),
            Icon::AutoAwesome => self.icon_auto_awesome(),
            Icon::Calculate => self.icon_calculate(),
            Icon::Cleaning => self.icon_cleaning(),
            Icon::Play => self.icon_play(),
            Icon::Pause => self.icon_pause(),
            Icon::Prev | Icon::Next => self.icon_prev(icon),
            Icon::Volume => self.icon_volume(),
        }
    }
}
