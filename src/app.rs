//! Drag-y UI: pick a PDF/EPUB, check the chapters, download one PDF per chapter.
//! Shared by the desktop binary (`main.rs`) and the Android library (`android_main` in `lib.rs`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "android"))]
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::engine::{self, Book, Chapter, Method};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontFamily, FontId, Id, Key, LayerId, Layout, Margin, Modifiers,
    Order, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, pos2, vec2,
};

// --------------------------------------------------------------------------- look

/// Colours for one theme: deep navy paper, one blue accent, pale blue-white ink.
#[derive(Clone, Copy)]
struct Pal {
    bg: Color32,
    card: Color32,
    card_hi: Color32,
    line: Color32,
    ink: Color32,
    muted: Color32,
    accent: Color32,
    /// Accent for text and thin icons on the card colour (the fill accent is too dark for that on dark blue).
    accent_text: Color32,
    on_accent: Color32,
    accent_2: Color32,
    ring: Color32,
    warn: Color32,
    danger: Color32,
}

const DARK: Pal = Pal {
    bg: Color32::from_rgb(0x0A, 0x12, 0x24),
    card: Color32::from_rgb(0x11, 0x1C, 0x33),
    card_hi: Color32::from_rgb(0x18, 0x27, 0x44),
    line: Color32::from_rgb(0x23, 0x35, 0x56),
    ink: Color32::from_rgb(0xE8, 0xEE, 0xF9),
    muted: Color32::from_rgb(0x8F, 0xA1, 0xC2),
    accent: Color32::from_rgb(0x3B, 0x6F, 0xE0),
    accent_text: Color32::from_rgb(0x84, 0xAC, 0xFF),
    on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    accent_2: Color32::from_rgb(0x1F, 0x41, 0x92),
    ring: Color32::from_rgb(0xE8, 0xEE, 0xF9),
    warn: Color32::from_rgb(0xE9, 0xB4, 0x4C),
    danger: Color32::from_rgb(0xFF, 0x7A, 0x7A),
};

const LIGHT: Pal = Pal {
    bg: Color32::from_rgb(0xEE, 0xF2, 0xF9),
    card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    card_hi: Color32::from_rgb(0xE4, 0xEB, 0xF6),
    line: Color32::from_rgb(0xD3, 0xDD, 0xEC),
    ink: Color32::from_rgb(0x0F, 0x1B, 0x33),
    muted: Color32::from_rgb(0x5C, 0x6B, 0x88),
    accent: Color32::from_rgb(0x2A, 0x5B, 0xD7),
    accent_text: Color32::from_rgb(0x2A, 0x5B, 0xD7),
    on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    accent_2: Color32::from_rgb(0x8F, 0xAE, 0xE8),
    ring: Color32::from_rgb(0x0F, 0x1B, 0x33),
    warn: Color32::from_rgb(0xA8, 0x6A, 0x00),
    danger: Color32::from_rgb(0xB3, 0x26, 0x1E),
};

/// True on a phone or tablet: fingers instead of a mouse, no file dialogs, no "open in the file manager".
const fn mobile() -> bool {
    cfg!(target_os = "android")
}

/// A narrow window (a phone held upright): the layout switches to one column.
fn compact(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < 640.0
}

fn pal(ui: &egui::Ui) -> Pal {
    if ui.visuals().dark_mode { DARK } else { LIGHT }
}

/// Instrument Serif, regular: chapter titles.
fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("serif".into()))
}
/// Instrument Serif, italic: headlines and numbers.
fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}
/// Caveat: the small handwritten tags.
fn hand(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("hand".into()))
}
/// Inter semibold: buttons.
fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ui_strong".into()))
}

fn apply_theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let files: [(&str, &'static [u8]); 6] = [
        ("inter", include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        ("inter-strong", include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        ("instrument", include_bytes!("../assets/fonts/InstrumentSerif-Regular.ttf")),
        ("instrument-italic", include_bytes!("../assets/fonts/InstrumentSerif-Italic.ttf")),
        ("caveat", include_bytes!("../assets/fonts/Caveat-Medium.ttf")),
        ("inter-regular", include_bytes!("../assets/fonts/Inter-Regular.ttf")),
    ];
    for (name, bytes) in files {
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
    }
    // each family: its own font first, egui's default stack behind it for any glyph it lacks
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let stack = |first: &str| {
        let mut v = vec![first.to_string()];
        v.extend(fallback.clone());
        v
    };
    fonts.families.insert(FontFamily::Proportional, stack("inter"));
    fonts.families.insert(FontFamily::Name("ui_strong".into()), stack("inter-strong"));
    fonts.families.insert(FontFamily::Name("serif".into()), stack("instrument"));
    fonts.families.insert(FontFamily::Name("display".into()), stack("instrument-italic"));
    fonts.families.insert(FontFamily::Name("hand".into()), stack("caveat"));
    ctx.set_fonts(fonts);

    for (theme, p) in [(egui::Theme::Light, LIGHT), (egui::Theme::Dark, DARK)] {
        let mut v = if theme == egui::Theme::Light { egui::Visuals::light() } else { egui::Visuals::dark() };
        v.panel_fill = p.bg;
        v.window_fill = p.card;
        v.window_stroke = Stroke::new(1.0, p.line);
        v.extreme_bg_color = p.card_hi;
        v.faint_bg_color = p.card;
        v.hyperlink_color = p.accent;
        v.error_fg_color = p.danger;
        v.selection.bg_fill = p.accent.gamma_multiply(0.55);
        v.selection.stroke = Stroke::new(1.0, p.accent);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.corner_radius = 12.0.into();
        }
        v.widgets.inactive.weak_bg_fill = p.card_hi;
        v.widgets.inactive.bg_fill = p.card_hi;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.hovered.weak_bg_fill = p.line;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
        v.widgets.active.bg_stroke = Stroke::new(1.5, p.accent);
        v.text_edit_bg_color = Some(p.card_hi);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.ink);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.ink);
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, p.ink);
        v.widgets.active.fg_stroke = Stroke::new(2.0, p.ink);
        ctx.set_visuals_of(theme, v);
    }

    // spacing and text sizes have to be set per theme, or the other one keeps egui's defaults
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |s| {
            s.spacing.item_spacing = vec2(10.0, 8.0);
            s.spacing.button_padding = vec2(14.0, 7.0);
            s.spacing.interact_size.y = if mobile() { 44.0 } else { 30.0 };
            s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
            s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.0));
            s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(12.5));
            s.text_styles.insert(egui::TextStyle::Heading, display(32.0));
        });
    }
}

// --------------------------------------------------------------------------- drawn icons and pills

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Download,
    External,
    Check,
    Cross,
    Plus,
    Pdf,
    Book,
    Folder,
    Theme,
    Help,
    Split,
}

/// Line icons are drawn, not typed: the fonts have no glyphs for them. `r` is the half-size.
fn paint_icon(painter: &egui::Painter, c: Pos2, r: f32, icon: Icon, color: Color32) {
    let stroke = Stroke::new((r * 0.12).max(1.6), color);
    let at = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
    let seg = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([at(a.0, a.1), at(b.0, b.1)], stroke);
    };
    let poly = |pts: &[(f32, f32)]| {
        for w in pts.windows(2) {
            seg(w[0], w[1]);
        }
    };
    match icon {
        Icon::Download => {
            seg((0.0, -0.65), (0.0, 0.2));
            poly(&[(-0.42, -0.2), (0.0, 0.25), (0.42, -0.2)]);
            poly(&[(-0.7, 0.25), (-0.7, 0.7), (0.7, 0.7), (0.7, 0.25)]);
        }
        Icon::External => {
            poly(&[(-0.15, -0.65), (-0.7, -0.65), (-0.7, 0.65), (0.5, 0.65), (0.5, 0.15)]);
            seg((0.0, 0.0), (0.7, -0.7));
            poly(&[(0.1, -0.7), (0.7, -0.7), (0.7, -0.1)]);
        }
        Icon::Check => poly(&[(-0.6, 0.0), (-0.18, 0.45), (0.62, -0.45)]),
        Icon::Cross => {
            seg((-0.5, -0.5), (0.5, 0.5));
            seg((-0.5, 0.5), (0.5, -0.5));
        }
        Icon::Plus => {
            seg((0.0, -0.6), (0.0, 0.6));
            seg((-0.6, 0.0), (0.6, 0.0));
        }
        Icon::Pdf => {
            poly(&[(-0.5, -0.8), (0.15, -0.8), (0.55, -0.4), (0.55, 0.8), (-0.5, 0.8), (-0.5, -0.8)]);
            poly(&[(0.15, -0.8), (0.15, -0.4), (0.55, -0.4)]);
            seg((-0.22, 0.05), (0.27, 0.05));
            seg((-0.22, 0.4), (0.27, 0.4));
        }
        Icon::Book => {
            poly(&[(0.0, -0.5), (-0.78, -0.68), (-0.78, 0.55), (0.0, 0.72), (0.78, 0.55), (0.78, -0.68), (0.0, -0.5)]);
            seg((0.0, -0.5), (0.0, 0.72));
        }
        Icon::Folder => {
            poly(&[(-0.75, -0.5), (-0.25, -0.5), (-0.02, -0.28), (0.75, -0.28), (0.75, 0.6), (-0.75, 0.6), (-0.75, -0.5)]);
        }
        Icon::Split => {
            poly(&[(-0.7, -0.68), (0.7, -0.68), (0.7, -0.12), (-0.7, -0.12), (-0.7, -0.68)]);
            poly(&[(-0.7, 0.12), (0.7, 0.12), (0.7, 0.68), (-0.7, 0.68), (-0.7, 0.12)]);
        }
        Icon::Help => {
            painter.circle_stroke(c, 0.8 * r, stroke);
            painter.text(c + vec2(0.0, -0.04 * r), Align2::CENTER_CENTER, "?", display(r * 1.45), color);
        }
        Icon::Theme => {
            painter.circle_stroke(c, 0.75 * r, stroke);
            let half: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 16.0;
                    pos2(c.x + 0.75 * r * a.cos(), c.y + 0.75 * r * a.sin())
                })
                .collect();
            painter.add(Shape::convex_polygon(half, color, Stroke::NONE));
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Primary,
    Ghost,
}

/// A pill-shaped button, optionally with a drawn icon. Wrap in `add_enabled_ui` to disable it.
fn pill_button(ui: &mut egui::Ui, p: Pal, icon: Option<Icon>, label: &str, look: Look) -> Response {
    let on = ui.is_enabled();
    let fade = |c: Color32| if on { c } else { c.gamma_multiply(0.4) };
    let fg = fade(if look == Look::Primary { p.on_accent } else { p.ink });
    let galley = ui.painter().layout_no_wrap(label.to_string(), strong(14.5), fg);
    let icon_w = if icon.is_some() { 26.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0 + icon_w + galley.size().x, if mobile() { 44.0 } else { 38.0 }), Sense::click());
    if ui.is_rect_visible(rect) {
        let hover = resp.hovered() && on;
        let painter = ui.painter();
        let (fill, stroke) = match look {
            Look::Primary => (fade(if hover { p.accent.lerp_to_gamma(p.ink, 0.14) } else { p.accent }), Stroke::NONE),
            Look::Ghost => (
                if hover { p.card_hi } else { Color32::TRANSPARENT },
                Stroke::new(1.0, fade(if hover { p.muted } else { p.line })),
            ),
        };
        let radius = rect.height() / 2.0;
        painter.rect_filled(rect, radius, fill);
        if stroke.width > 0.0 {
            painter.rect_stroke(rect, radius, stroke, StrokeKind::Inside);
        }
        if resp.has_focus() {
            painter.rect_stroke(rect.expand(2.0), 21.0, Stroke::new(2.0, p.ring), StrokeKind::Outside);
        }
        let mut x = rect.left() + 16.0;
        if let Some(icon) = icon {
            let color = if look == Look::Primary { fg } else { fade(p.accent_text) };
            paint_icon(painter, pos2(x + 8.0, rect.center().y), 8.5, icon, color);
            x += 26.0;
        }
        painter.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A round button with just an icon; `filled` shows an "on" state.
fn icon_button(ui: &mut egui::Ui, p: Pal, icon: Icon, size: f32, filled: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if filled {
            p.accent
        } else if resp.hovered() {
            p.card_hi
        } else {
            Color32::TRANSPARENT
        };
        painter.circle_filled(rect.center(), size / 2.0, fill);
        if !filled {
            let line = if resp.hovered() { p.muted } else { p.line };
            painter.circle_stroke(rect.center(), size / 2.0 - 0.5, Stroke::new(1.0, line));
        }
        if resp.has_focus() {
            painter.circle_stroke(rect.center(), size / 2.0 + 2.0, Stroke::new(2.0, p.ring));
        }
        let color = if filled { p.on_accent } else { p.ink };
        paint_icon(painter, rect.center(), size * 0.27, icon, color);
    }
    resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand)
}

/// Handwritten tag in a soft tint of `color`, like the category tags on the reference.
fn tag(ui: &mut egui::Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), hand(19.0), color);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 22.0, 27.0), Sense::hover());
    ui.painter().rect_filled(rect, 13.5, color.gamma_multiply(0.16));
    ui.painter().galley(pos2(rect.left() + 11.0, rect.center().y - galley.size().y / 2.0 - 1.0), galley, color);
}

/// The folder where the app keeps its small settings, per operating system.
fn config_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    return crate::android::files_dir().join("config");
    #[cfg(not(target_os = "android"))]
    config_dir_desktop()
}

#[cfg(not(target_os = "android"))]
fn config_dir_desktop() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library").join("Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("drag-y")
}

/// Marker file: exists once the guide has been shown.
fn guide_flag() -> PathBuf {
    config_dir().join("guide-seen")
}

fn pluralize(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `/home/me/Books/x` -> `~/Books/x`
fn pretty_path(path: &Path) -> String {
    if mobile() {
        // app-private paths mean nothing to a phone user
        return path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    if let Some(home) = home {
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display());
        }
    }
    path.display().to_string()
}

// --------------------------------------------------------------------------- start-up

/// Everything both platforms do when the window exists: fonts, theme, logo, first-run guide.
fn create_app(cc: &eframe::CreationContext<'_>, initial: Option<PathBuf>) -> Box<dyn eframe::App> {
    apply_theme(&cc.egui_ctx);
    // dark by default (the design is dark-first); CHAPTER_SPLITTER_THEME=light|system overrides it
    match std::env::var("CHAPTER_SPLITTER_THEME").as_deref() {
        Ok("light") => cc.egui_ctx.set_theme(egui::ThemePreference::Light),
        Ok("system") => cc.egui_ctx.set_theme(egui::ThemePreference::System),
        _ => cc.egui_ctx.set_theme(egui::ThemePreference::Dark),
    }
    let mut app = App::default();
    app.show_guide = !guide_flag().exists(); // the guide opens by itself on the first launch
    let logo = egui::ColorImage::from_rgba_unmultiplied([96, 96], include_bytes!("../assets/logo96.rgba"));
    app.logo = Some(cc.egui_ctx.load_texture("logo", logo, egui::TextureOptions::LINEAR));
    #[cfg(target_os = "android")]
    crate::android::set_context(cc.egui_ctx.clone());
    if let Some(path) = initial {
        app.start_load(&cc.egui_ctx, path);
    }
    Box::new(app)
}

#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result {
    // `drag-y book.pdf` (or "Open with" from the file manager) loads the book straight away.
    let initial = std::env::args_os().nth(1).map(PathBuf::from);
    let icon = egui::IconData { rgba: include_bytes!("../assets/icon64.rgba").to_vec(), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Drag-y")
            .with_app_id("drag-y")
            .with_inner_size([1060.0, 800.0])
            .with_min_inner_size([820.0, 660.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native("Drag-y", options, Box::new(move |cc| Ok(create_app(cc, initial))))
}

#[cfg(target_os = "android")]
pub fn run_android(app: android_activity::AndroidApp) -> eframe::Result {
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    eframe::run_native("Drag-y", options, Box::new(|cc| Ok(create_app(cc, None))))
}

// --------------------------------------------------------------------------- state

enum Msg {
    Loaded(Result<Book, String>),
    Progress(usize, usize),
    Finished(Result<Vec<PathBuf>, String>),
    Downloaded(u64, Result<PathBuf, String>),
}

enum Busy {
    Loading(String),
    Saving { done: usize, total: usize },
}

enum Banner {
    Saved { count: usize, folder: PathBuf },
    SavedOne { path: PathBuf },
    Error(String),
    /// Plain message with no action (Android: where the chapters went, or that the save was cancelled).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Note(String),
}

/// One chapter card. `saved` is set once its PDF exists, so the card can offer "Open".
struct Row {
    id: u64,
    ch: Chapter,
    /// Bookmark depth this chapter came from, so its sections (one depth down) can be found.
    level: u32,
    saved: Option<PathBuf>,
}

#[derive(Default)]
struct App {
    book: Option<Book>,
    source: Option<PathBuf>,
    /// File being loaded; becomes `source` only if the load succeeds, so a bad file can't disturb the open book.
    loading: Option<PathBuf>,
    level: u32,
    rows: Vec<Row>,
    next_id: u64,
    /// Chapter the pointer was on last frame (on the map or on a card), used to highlight both.
    hovered: Option<u64>,
    frame_hover: Option<u64>,
    out_dir: PathBuf,
    banner: Option<Banner>,
    busy: Option<Busy>,
    rx: Option<Receiver<Msg>>,
    pending_ids: Vec<u64>,
    logo: Option<egui::TextureHandle>,
    /// First page of each chapter as a small picture, keyed by page number.
    thumbs: HashMap<u32, egui::TextureHandle>,
    thumb_rx: Option<Receiver<(u32, engine::Thumb)>>,
    thumb_tx: Option<Sender<(u32, engine::Thumb)>>,
    thumb_requested: HashSet<u32>,
    /// Text typed into the chapter search box.
    query: String,
    show_guide: bool,
}

#[derive(Clone, Copy)]
enum Kind {
    Pdf,
    Epub,
    Any,
}

impl App {
    fn set_rows(&mut self, chapters: Vec<(Chapter, u32)>) {
        self.rows = chapters
            .into_iter()
            .map(|(ch, level)| {
                self.next_id += 1;
                Row { id: self.next_id, ch, level, saved: None }
            })
            .collect();
    }

    fn start_load(&mut self, ctx: &egui::Context, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.banner = None;
        self.busy = Some(Busy::Loading(name));
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.loading = Some(path.clone());
        let ctx = ctx.clone();
        thread::spawn(move || {
            let work_dir = std::env::temp_dir().join("drag-y");
            let result = engine::load(&path, &work_dir).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Loaded(result));
            ctx.request_repaint();
        });
    }

    /// Download every included chapter into the folder. File numbers follow the position among included chapters.
    fn start_save(&mut self, ctx: &egui::Context) {
        let Some(book) = &self.book else { return };
        let pdf = book.pdf_path.clone();
        let ticked: Vec<&Row> = self.rows.iter().filter(|r| r.ch.enabled).collect();
        let total = ticked.len();
        if total == 0 {
            return;
        }
        let picks: Vec<(usize, Chapter)> = ticked.iter().enumerate().map(|(i, r)| (i + 1, r.ch.clone())).collect();
        let ids: Vec<u64> = ticked.iter().map(|r| r.id).collect();
        let out_dir = self.out_dir.clone();
        self.banner = None;
        self.pending_ids = ids;
        self.busy = Some(Busy::Saving { done: 0, total });
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress_ctx = ctx.clone();
            let result = engine::split_picks(&pdf, &picks, total, &out_dir, move |done, total| {
                let _ = progress_tx.send(Msg::Progress(done, total));
                progress_ctx.request_repaint();
            })
            .map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Finished(result));
            ctx.request_repaint();
        });
    }

    /// Download one chapter to a place the user picks.
    fn download_one(&mut self, ctx: &egui::Context, id: u64) {
        let Some(book) = &self.book else { return };
        let pdf = book.pdf_path.clone();
        let total = self.rows.iter().filter(|r| r.ch.enabled).count();
        let Some(index) = self.rows.iter().position(|r| r.id == id) else { return };
        let number = self.rows[..index].iter().filter(|r| r.ch.enabled).count() + 1;
        let ch = self.rows[index].ch.clone();
        let name = engine::chapter_filename(number, total, &ch.title);
        #[cfg(target_os = "android")]
        let picked = {
            // written to private storage first; the save dialog opens once the file is ready (see `poll`)
            let _ = std::fs::create_dir_all(crate::android::out_dir());
            Some(crate::android::out_dir().join(&name))
        };
        #[cfg(not(target_os = "android"))]
        let picked = {
            let dir = self.source.as_deref().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
            rfd::FileDialog::new().set_file_name(name).set_directory(dir).add_filter("PDF", &["pdf"]).save_file()
        };
        let Some(target) = picked else { return };
        self.banner = None;
        self.busy = Some(Busy::Saving { done: 0, total: 1 });
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = engine::write_chapter(&pdf, &ch, &target).map(|_| target).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Downloaded(id, result));
            ctx.request_repaint();
        });
    }

    /// A fresh picture channel for a newly opened book; the old book's renderers stop on their own.
    fn start_thumbs(&mut self) {
        self.thumbs.clear();
        self.thumb_requested.clear();
        let (tx, rx) = mpsc::channel();
        self.thumb_tx = Some(tx);
        self.thumb_rx = Some(rx);
    }

    /// Render, in the background, the first page of every chapter that has no picture yet.
    fn request_missing_thumbs(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return; // don't start renders for every value while a page number is being dragged
        }
        let (Some(book), Some(tx)) = (&self.book, &self.thumb_tx) else { return };
        let mut pages: Vec<u32> = self
            .rows
            .iter()
            .map(|r| r.ch.start)
            .filter(|p| (1..=book.page_count).contains(p) && !self.thumbs.contains_key(p) && !self.thumb_requested.contains(p))
            .collect();
        pages.sort_unstable();
        pages.dedup();
        pages.truncate(400);
        if pages.is_empty() {
            return;
        }
        self.thumb_requested.extend(pages.iter().copied());
        let (pdf, tx, ctx) = (book.pdf_path.clone(), tx.clone(), ctx.clone());
        thread::spawn(move || {
            let _ = engine::render_thumbnails(&pdf, &pages, 180.0, |page, thumb| {
                let alive = tx.send((page, thumb)).is_ok(); // false once the book is closed
                ctx.request_repaint();
                alive
            });
        });
    }

    fn poll_thumbs(&mut self, ctx: &egui::Context) {
        self.request_missing_thumbs(ctx);
        let Some(rx) = &self.thumb_rx else { return };
        for (page, t) in rx.try_iter().collect::<Vec<_>>() {
            let image = egui::ColorImage::from_rgba_unmultiplied([t.width as usize, t.height as usize], &t.rgba);
            self.thumbs.insert(page, ctx.load_texture(format!("page{page}"), image, egui::TextureOptions::LINEAR));
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.poll_thumbs(ctx);
        let Some(rx) = &self.rx else { return };
        let messages: Vec<Msg> = rx.try_iter().collect();
        for msg in messages {
            match msg {
                Msg::Loaded(Ok(book)) => {
                    self.source = self.loading.take();
                    self.level = engine::default_level(&book.toc);
                    let chapters = engine::build_chapters_smart(&book.toc, book.page_count, self.level);
                    self.set_rows(chapters);
                    #[cfg(target_os = "android")]
                    let parent = crate::android::out_dir();
                    #[cfg(not(target_os = "android"))]
                    let parent = self.source.as_deref().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
                    self.out_dir = parent.join(format!("{} - chapters", engine::safe_filename(&book.title, 60)));
                    #[cfg(target_os = "android")]
                    if let Some(source) = &self.source {
                        crate::android::clean_imports(source);
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{} - Drag-y", book.title)));
                    self.query.clear();
                    self.start_thumbs();
                    self.book = Some(book);
                    self.busy = None;
                }
                Msg::Loaded(Err(e)) | Msg::Finished(Err(e)) | Msg::Downloaded(_, Err(e)) => {
                    self.loading = None;
                    self.banner = Some(Banner::Error(e));
                    self.busy = None;
                }
                Msg::Progress(done, total) => self.busy = Some(Busy::Saving { done, total }),
                Msg::Finished(Ok(files)) => {
                    for (id, path) in self.pending_ids.drain(..).zip(files.iter()) {
                        if let Some(row) = self.rows.iter_mut().find(|r| r.id == id) {
                            row.saved = Some(path.clone());
                        }
                    }
                    #[cfg(target_os = "android")]
                    {
                        let folder = self.out_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        crate::android::export(&folder, &files);
                        self.banner = Some(Banner::Note("Choose where to put the chapters.".into()));
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        self.banner = Some(Banner::Saved { count: files.len(), folder: self.out_dir.clone() });
                    }
                    self.busy = None;
                }
                Msg::Downloaded(id, Ok(path)) => {
                    if let Some(row) = self.rows.iter_mut().find(|r| r.id == id) {
                        row.saved = Some(path.clone());
                    }
                    #[cfg(target_os = "android")]
                    {
                        crate::android::export("", std::slice::from_ref(&path));
                        self.banner = Some(Banner::Note("Choose where to save the chapter.".into()));
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        self.banner = Some(Banner::SavedOne { path });
                    }
                    self.busy = None;
                }
            }
        }
    }

    /// Android has no "show in folder"; the buttons that call this are not drawn there.
    #[cfg(target_os = "android")]
    fn open(&mut self, _path: &Path) {}

    #[cfg(not(target_os = "android"))]
    fn open(&mut self, path: &Path) {
        let program = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(target_os = "windows") {
            "explorer"
        } else {
            "xdg-open"
        };
        if let Err(e) = Command::new(program).arg(path).spawn() {
            self.banner = Some(Banner::Error(format!("Could not open {}. Is `{program}` installed? ({e})", path.display())));
        }
    }

    /// Results from the Java side: a picked book, a finished export, or an error.
    #[cfg(target_os = "android")]
    fn poll_android(&mut self, ctx: &egui::Context) {
        use crate::android::Event;
        for event in crate::android::drain() {
            match event {
                Event::Book(path) if self.busy.is_none() => self.start_load(ctx, path),
                Event::Book(_) => {} // busy with another book or a save: ignore
                Event::Exported { count, error } => {
                    self.banner = Some(match (count, error) {
                        (_, Some(e)) => Banner::Error(format!("Could not save: {e}")),
                        (n, None) if n < 0 => Banner::Note("Not saved: no place was chosen. Press Download to try again.".into()),
                        (n, None) => Banner::Note(format!("Saved {}.", pluralize(n as usize, "chapter", "chapters"))),
                    });
                }
                Event::Failed(message) => {
                    self.busy = None;
                    self.banner = Some(Banner::Error(message));
                }
            }
        }
    }

    #[cfg(target_os = "android")]
    fn pick_book(&mut self, _ctx: &egui::Context, _kind: Kind) {
        crate::android::pick_book();
    }

    #[cfg(not(target_os = "android"))]
    fn pick_book(&mut self, ctx: &egui::Context, kind: Kind) {
        let dialog = rfd::FileDialog::new();
        let dialog = match kind {
            Kind::Pdf => dialog.add_filter("PDF books", &["pdf"]),
            Kind::Epub => dialog.add_filter("EPUB books", &["epub"]),
            Kind::Any => dialog.add_filter("Books", &["pdf", "epub"]),
        };
        if let Some(path) = dialog.pick_file() {
            self.start_load(ctx, path);
        }
    }
}

// --------------------------------------------------------------------------- UI

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = pal(ui);
        #[cfg(target_os = "android")]
        self.poll_android(&ctx);
        self.poll(&ctx);

        let idle = self.busy.is_none();
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let (Some(path), true) = (dropped.into_iter().next(), idle) {
            self.start_load(&ctx, path);
        }
        if idle && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.pick_book(&ctx, Kind::Any);
        }

        // on a wide window the content stays in a column about 1180 px wide, centred
        let side = if compact(&ctx) { 12 } else { (((ctx.content_rect().width() - 1180.0) / 2.0).max(28.0)).min(120.0) as i8 };
        egui::Panel::top("top_bar")
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: side, right: side, top: 16, bottom: 10 }))
            .show(ui, |ui| self.top_bar(ui, &ctx, p, idle));

        if self.book.is_some() && !matches!(self.busy, Some(Busy::Loading(_))) {
            egui::Panel::bottom("save_bar")
                .frame(egui::Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin::symmetric(side, 14)))
                .show(ui, |ui| self.save_bar(ui, &ctx, p));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: side, right: side, top: 8, bottom: 8 }))
            .show(ui, |ui| match (&self.busy, &self.book) {
                (Some(Busy::Loading(name)), _) => self.loading(ui, p, name.clone()),
                (_, None) => self.welcome(ui, &ctx, p),
                (_, Some(_)) => self.workspace(ui, &ctx, p),
            });

        self.drop_overlay(&ctx, p);
        self.guide(&ctx, p);
    }
}

impl App {
    fn top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Pal, idle: bool) {
        let narrow = compact(ctx);
        let tap = if mobile() { 44.0 } else { 38.0 };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = if narrow { 8.0 } else { 12.0 };
            // the app logo (the same artwork as the launcher icon); a phone has no room for it
            if !narrow {
                let (logo, _) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
                if let Some(tex) = &self.logo {
                    ui.painter().image(tex.id(), logo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
            // brand pill, like the active tab on the reference
            let galley = ui.painter().layout_no_wrap("Drag-y".into(), display(if narrow { 22.0 } else { 24.0 }), p.bg);
            let (pill, _) = ui.allocate_exact_size(vec2(galley.size().x + 32.0, 38.0), Sense::hover());
            ui.painter().rect_filled(pill, 19.0, p.ink);
            ui.painter().galley(pos2(pill.center().x - galley.size().x / 2.0, pill.center().y - galley.size().y / 2.0), galley, p.bg);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = if narrow { 8.0 } else { 10.0 };
                if icon_button(ui, p, Icon::Theme, tap, false, "Switch light and dark").clicked() {
                    let next = if p.bg == DARK.bg { egui::ThemePreference::Light } else { egui::ThemePreference::Dark };
                    ctx.set_theme(next);
                }
                if icon_button(ui, p, Icon::Help, tap, false, "How Drag-y works").clicked() {
                    self.show_guide = true;
                }
                if narrow {
                    // one button: the system picker lists PDFs and EPUBs together
                    let open = ui.add_enabled_ui(idle, |ui| pill_button(ui, p, Some(Icon::Book), "Open", Look::Ghost)).inner;
                    if open.clicked() {
                        self.pick_book(ctx, Kind::Any);
                    }
                } else {
                    let epub = ui.add_enabled_ui(idle, |ui| pill_button(ui, p, Some(Icon::Book), "Add EPUB", Look::Ghost)).inner;
                    if epub.on_hover_text("Choose an EPUB book").clicked() {
                        self.pick_book(ctx, Kind::Epub);
                    }
                    let pdf = ui.add_enabled_ui(idle, |ui| pill_button(ui, p, Some(Icon::Pdf), "Add PDF", Look::Ghost)).inner;
                    if pdf.on_hover_text("Choose a PDF book").clicked() {
                        self.pick_book(ctx, Kind::Pdf);
                    }
                }
            });
        });
    }

    fn close_guide(&mut self) {
        self.show_guide = false;
        let flag = guide_flag();
        if let Some(dir) = flag.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(flag, "1");
    }

    #[allow(deprecated)] // Id::new is the stable-id constructor an Area needs
    /// The introduction: three steps, opened on first launch and by the ? button.
    fn guide(&mut self, ctx: &egui::Context, p: Pal) {
        if !self.show_guide {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.close_guide();
            return;
        }
        let screen = ctx.content_rect();
        // dims the app and swallows clicks, so nothing underneath reacts while the guide is open
        egui::Area::new(Id::new("guide_block")).order(Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(185));
            ui.allocate_rect(screen, Sense::click_and_drag());
        });
        let narrow = compact(ctx);
        let width = (screen.width() - if narrow { 24.0 } else { 60.0 }).clamp(280.0, 680.0);
        let margin = if narrow { 18 } else { 32 };
        let mut done = false;
        egui::Area::new(Id::new("guide")).order(Order::Foreground).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            egui::Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.line)).corner_radius(28.0).inner_margin(Margin::same(margin)).show(ui, |ui| {
                ui.set_width(width - 2.0 * margin as f32 - 2.0);
                // a phone held upright is shorter than the guide: let it scroll
                egui::ScrollArea::vertical().max_height((screen.height() - 2.0 * margin as f32 - 40.0).max(200.0)).auto_shrink([false, true]).show(ui, |ui| {
                    ui.label(RichText::new("How Drag-y works").font(display(if narrow { 34.0 } else { 44.0 })).color(p.ink));
                    ui.label(RichText::new("Pull any chapter out of a book as its own PDF. Three steps.").size(16.0).color(p.muted));
                    ui.add_space(18.0);
                    guide_step(ui, p, Icon::Pdf, "Add a book", if mobile() {
                        "Tap Open and pick a PDF or EPUB from your phone. You can also share a book to Drag-y from another app. Drag-y reads the book's own table of contents to find the chapters."
                    } else {
                        "Click Add PDF or Add EPUB, or drop the file onto the window. Drag-y reads the book's own table of contents to find the chapters."
                    });
                    guide_step(ui, p, Icon::Check, "Check the chapters", if mobile() {
                        "The strip shows the whole book, one segment per chapter. Tap a segment to skip that chapter. On a card you can rename the chapter or change its pages."
                    } else {
                        "The strip shows the whole book, one segment per chapter. Click a segment to skip that chapter. On a card you can rename the chapter or change its pages."
                    });
                    guide_step(ui, p, Icon::Download, "Download", if mobile() {
                        "Tap Download on a card for just that chapter, or the Download button at the bottom for every included chapter, then choose where to save. Each chapter is a separate PDF, named like 03 - The Storm.pdf."
                    } else {
                        "Press Download on a card for just that chapter, or the Download button at the bottom for every included chapter. Each chapter is a separate PDF, named like 03 - The Storm.pdf."
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new("No contents in the book? Drag-y looks for \u{201c}Chapter N\u{201d} headings, and you can always add chapters by hand. Page numbers count from the first page of the file, which may differ from the numbers printed on the pages.").small().color(p.muted));
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if pill_button(ui, p, Some(Icon::Check), "Got it", Look::Primary).clicked() {
                            done = true;
                        }
                        ui.label(RichText::new("Open this again any time with the ? button.").small().color(p.muted));
                    });
                });
            });
        });
        if done {
            self.close_guide();
        }
    }

    fn drop_overlay(&self, ctx: &egui::Context, p: Pal) {
        if ctx.input(|i| i.raw.hovered_files.is_empty()) {
            return;
        }
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("drop_overlay")));
        painter.rect_filled(screen, 0.0, p.bg.gamma_multiply(0.95));
        painter.rect_stroke(screen.shrink(14.0), 28.0, Stroke::new(2.5, p.accent), StrokeKind::Inside);
        let text = if self.book.is_some() { "Drop to open this book instead" } else { "Drop the book here" };
        painter.text(screen.center(), Align2::CENTER_CENTER, text, display(46.0), p.ink);
    }

    fn loading(&self, ui: &mut egui::Ui, p: Pal, name: String) {
        ui.add_space(80.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new(format!("Reading {name}")).font(display(34.0)).color(p.ink));
        });
        ui.label(RichText::new("EPUBs take a little longer because they are converted to PDF first.").color(p.muted));
    }

    // ---- empty state

    fn welcome(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Pal) {
        let narrow = compact(ctx);
        ui.add_space(if narrow { 14.0 } else { 34.0 });
        ui.label(RichText::new("Pull one chapter out of a book.").font(display(if narrow { 40.0 } else { 60.0 })).color(p.ink));
        ui.add_space(2.0);
        ui.label(RichText::new("Every chapter becomes its own PDF, so the one you love is a single click away.").size(if narrow { 15.0 } else { 17.0 }).color(p.muted));
        ui.add_space(if narrow { 18.0 } else { 30.0 });

        let pdf_text = "Chapters come from the bookmarks, or from \u{201c}Chapter N\u{201d} headings.";
        let epub_text = "Converted to PDF first, then split the same way.";
        if narrow {
            // stacked, full width, one tap each
            let w = ui.available_width();
            if file_card(ui, p, Icon::Pdf, "PDF", pdf_text, w, true).clicked() {
                self.pick_book(ctx, Kind::Pdf);
            }
            ui.add_space(12.0);
            if file_card(ui, p, Icon::Book, "EPUB", epub_text, w, true).clicked() {
                self.pick_book(ctx, Kind::Epub);
            }
        } else {
            let gap = 18.0;
            let w = ((ui.available_width() - gap) / 2.0).clamp(240.0, 330.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if file_card(ui, p, Icon::Pdf, "PDF", pdf_text, w, false).clicked() {
                    self.pick_book(ctx, Kind::Pdf);
                }
                if file_card(ui, p, Icon::Book, "EPUB", epub_text, w, false).clicked() {
                    self.pick_book(ctx, Kind::Epub);
                }
            });
        }
        ui.add_space(if narrow { 14.0 } else { 22.0 });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            if pill_button(ui, p, Some(Icon::Help), "How it works", Look::Ghost).clicked() {
                self.show_guide = true;
            }
            if !mobile() {
                ui.label(RichText::new("or drop a book anywhere on this window").font(hand(24.0)).color(p.accent_text));
            }
        });
        ui.add_space(4.0);
        let privacy = if mobile() { "Works offline. Your books never leave this phone." } else { "Works offline. Your books never leave this computer." };
        ui.label(RichText::new(privacy).small().color(p.muted));
        if let Some(Banner::Error(e)) = &self.banner {
            ui.add_space(16.0);
            let msg = e.clone();
            self.error_banner(ui, p, &msg);
        }
    }

    // ---- main screen

    fn workspace(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Pal) {
        let Some(book) = &self.book else { return };
        let (page_count, title, method) = (book.page_count, book.title.clone(), book.method);
        let levels = engine::levels(&book.toc);

        ui.add(egui::Label::new(RichText::new(&title).font(display(if compact(ctx) { 32.0 } else { 46.0 })).color(p.ink)).truncate());
        ui.add_space(2.0);
        let how = match method {
            Method::Bookmarks => "chapters from the book's contents",
            Method::Headings => "chapters guessed from headings",
            Method::None => "chapters added by hand",
        };
        let included = self.rows.iter().filter(|r| r.ch.enabled).count();
        ui.label(
            RichText::new(format!("{}, {how}, {included} of {} included", pluralize(page_count as usize, "page", "pages"), self.rows.len()))
                .color(p.muted),
        );
        ui.add_space(16.0);

        self.book_map(ui, p, page_count);
        ui.add_space(8.0);

        match method {
            Method::Bookmarks => {}
            Method::Headings => self.note(ui, p, "This book has no table of contents, so chapters were guessed from \"Chapter N\" headings. Check the page numbers before downloading."),
            Method::None => self.note(ui, p, "No chapters were found automatically. Use \"Add chapter\" and type the page numbers from the book's contents page."),
        }
        match &self.banner {
            Some(Banner::Saved { count, folder }) => {
                let (count, folder) = (*count, folder.clone());
                let text = format!("Downloaded {} to {}", pluralize(count, "chapter", "chapters"), pretty_path(&folder));
                self.saved_banner(ui, p, &text, "Open folder", folder);
            }
            Some(Banner::SavedOne { path }) => {
                let path = path.clone();
                let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.saved_banner(ui, p, &format!("Downloaded {name}"), "Show in folder", folder);
            }
            Some(Banner::Error(e)) => {
                let msg = e.clone();
                self.error_banner(ui, p, &msg);
            }
            Some(Banner::Note(text)) => {
                let text = text.clone();
                self.note_banner(ui, p, &text);
            }
            None => {}
        }

        self.toolbar(ui, ctx, p, &levels);
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.chapter_cards(ui, ctx, p, page_count);
            ui.add_space(10.0);
            if pill_button(ui, p, Some(Icon::Plus), "Add chapter", Look::Ghost).clicked() {
                let start = self.rows.last().map_or(1, |r| (r.ch.end + 1).min(page_count));
                let title = format!("Chapter {}", self.rows.len() + 1);
                self.next_id += 1;
                let id = self.next_id;
                self.rows.push(Row { id, ch: Chapter { title, start, end: page_count, enabled: true }, level: self.level, saved: None });
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Page numbers count pages in the file, starting with 1 at the cover. They can differ from the numbers printed on the pages.").small().color(p.muted));
            ui.add_space(14.0);
        });

        // the map and the cards both set `frame_hover`; the result is used for next frame's highlight
        let now = self.frame_hover.take();
        if now != self.hovered {
            self.hovered = now;
            ctx.request_repaint();
        }
    }

    fn banner_frame(&self, ui: &mut egui::Ui, tint: Color32, add: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::new().fill(tint.gamma_multiply(0.14)).stroke(Stroke::new(1.0, tint.gamma_multiply(0.45))).corner_radius(16.0).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
        ui.add_space(8.0);
    }

    fn note(&self, ui: &mut egui::Ui, p: Pal, text: &str) {
        self.banner_frame(ui, p.warn, |ui| {
            ui.label(RichText::new(text).color(p.ink));
        });
    }

    fn note_banner(&mut self, ui: &mut egui::Ui, p: Pal, text: &str) {
        let mut dismiss = false;
        self.banner_frame(ui, p.accent, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(text).color(p.ink));
                dismiss = ui.button("Dismiss").clicked();
            });
        });
        if dismiss {
            self.banner = None;
        }
    }

    fn error_banner(&mut self, ui: &mut egui::Ui, p: Pal, msg: &str) {
        let mut dismiss = false;
        self.banner_frame(ui, p.danger, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(msg).color(p.danger));
                dismiss = ui.small_button("Dismiss").clicked();
            });
        });
        if dismiss {
            self.banner = None;
        }
    }

    fn saved_banner(&mut self, ui: &mut egui::Ui, p: Pal, text: &str, action: &str, folder: PathBuf) {
        let (mut open, mut dismiss) = (false, false);
        self.banner_frame(ui, p.accent, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(text).color(p.ink));
                open = ui.button(action).clicked();
                dismiss = ui.small_button("Dismiss").clicked();
            });
        });
        if open {
            self.open(&folder);
        }
        if dismiss {
            self.banner = None;
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Pal, levels: &[u32]) {
        let narrow = compact(ctx);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Chapters").font(display(30.0)).color(p.ink));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.rows.is_empty() {
                    let all = self.rows.iter().all(|r| r.ch.enabled);
                    if pill_button(ui, p, None, if all { "Skip all" } else { "Include all" }, Look::Ghost).clicked() {
                        for r in &mut self.rows {
                            r.ch.enabled = !all;
                        }
                    }
                    if !narrow {
                        self.search_box(ui, 190.0);
                    }
                }
                if levels.len() > 1 {
                    let before = self.level;
                    egui::ComboBox::from_id_salt("level").selected_text(format!("Depth {}", self.level)).show_ui(ui, |ui| {
                        for l in levels {
                            ui.selectable_value(&mut self.level, *l, format!("Depth {l}"));
                        }
                    });
                    if before != self.level {
                        if let Some(book) = &self.book {
                            let chapters = engine::build_chapters_smart(&book.toc, book.page_count, self.level);
                            self.set_rows(chapters);
                        }
                    }
                }
            });
        });
        if narrow && !self.rows.is_empty() {
            // no room beside the title: the search box gets its own full-width line
            let width = ui.available_width();
            self.search_box(ui, width);
        }
    }

    fn search_box(&mut self, ui: &mut egui::Ui, width: f32) {
        let margin = if mobile() { Margin::symmetric(12, 11) } else { Margin::symmetric(12, 7) };
        ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search chapters").desired_width(width).margin(margin));
    }

    /// The whole book as one strip: every chapter is a segment as wide as its page count.
    fn book_map(&mut self, ui: &mut egui::Ui, p: Pal, page_count: u32) {
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, 66.0), Sense::hover());
        let bar = Rect::from_min_size(rect.min, vec2(width, 42.0));
        ui.painter().rect_filled(bar, 12.0, p.card);

        if self.rows.is_empty() {
            ui.painter().text(bar.center(), Align2::CENTER_CENTER, "No chapters yet", FontId::proportional(14.0), p.muted);
        }
        let n = page_count.max(1) as f32;
        let mut hover_now = None;
        let mut toggle = None;
        let mut position = 0;
        for row in &self.rows {
            let ch = &row.ch;
            if !ch.is_valid(page_count) {
                continue;
            }
            let x0 = bar.left() + width * (ch.start - 1) as f32 / n;
            let x1 = bar.left() + width * ch.end as f32 / n;
            let seg = Rect::from_min_max(pos2(x0 + 1.0, bar.top() + 3.0), pos2((x1 - 1.0).max(x0 + 2.5), bar.bottom() - 3.0));
            let resp = ui.interact(seg, ui.scope_id().with(("segment", row.id)), Sense::click());
            let linked = resp.hovered() || self.hovered == Some(row.id);
            if resp.hovered() {
                hover_now = Some(row.id);
            }
            if resp.clicked() {
                toggle = Some(row.id);
            }
            let painter = ui.painter();
            if ch.enabled {
                position += 1;
                painter.rect_filled(seg, 9.0, if position % 2 == 1 { p.accent } else { p.accent_2 });
                if seg.width() >= 26.0 {
                    painter.text(seg.center() + vec2(0.0, -1.0), Align2::CENTER_CENTER, position.to_string(), display(20.0), p.on_accent);
                }
            } else {
                painter.rect_stroke(seg.shrink(1.0), 9.0, Stroke::new(1.0, p.muted.gamma_multiply(0.6)), StrokeKind::Inside);
            }
            if linked {
                painter.rect_stroke(seg, 9.0, Stroke::new(2.5, p.ring), StrokeKind::Inside);
            }
            resp.on_hover_ui(|ui| {
                ui.label(RichText::new(&ch.title).strong());
                ui.label(format!("Pages {} to {}, {}", ch.start, ch.end, pluralize((ch.end - ch.start + 1) as usize, "page", "pages")));
                ui.label(RichText::new(if ch.enabled { "Click to skip this chapter" } else { "Click to include this chapter" }).weak());
            });
        }
        self.frame_hover = hover_now;
        if let Some(id) = toggle {
            if let Some(row) = self.rows.iter_mut().find(|r| r.id == id) {
                row.ch.enabled = !row.ch.enabled;
            }
        }
        let painter = ui.painter();
        let label_y = bar.bottom() + 13.0;
        painter.text(pos2(bar.left() + 4.0, label_y), Align2::LEFT_CENTER, "Page 1", FontId::proportional(12.5), p.muted);
        painter.text(pos2(bar.right() - 4.0, label_y), Align2::RIGHT_CENTER, format!("Page {page_count}"), FontId::proportional(12.5), p.muted);
    }

    /// Chapters as a grid of rounded cards; each card carries its own Download button.
    fn chapter_cards(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Pal, page_count: u32) {
        let narrow = compact(ctx);
        let tap = if mobile() { 44.0 } else { 34.0 };
        let field = if mobile() { [64.0, 40.0] } else { [48.0, 28.0] };
        const GAP: f32 = 16.0;
        const MIN_CARD: f32 = 310.0;
        const PAD: f32 = 16.0;
        let cols = (((ui.available_width() - 14.0 + GAP) / (MIN_CARD + GAP)).floor() as usize).max(1);
        // leave room for the scroll bar so it never overlaps the last column
        let usable = ui.available_width() - 14.0;
        let card_w = (usable - GAP * (cols - 1) as f32) / cols as f32;

        let mut remove = None;
        let mut split = None;
        let mut download = None;
        let mut open_file = None;
        let mut hover_row = None;
        let linked = self.hovered;
        let idle = self.busy.is_none();

        // position among included chapters, fixed before the loop so a card can be drawn on its own
        let mut numbers = Vec::with_capacity(self.rows.len());
        let mut count = 0;
        for r in &self.rows {
            if r.ch.enabled {
                count += 1;
            }
            numbers.push(count);
        }

        // how many sections each chapter has inside it (for the Split button)
        let kids: Vec<usize> = match &self.book {
            Some(book) => self.rows.iter().map(|r| engine::sub_chapters(&book.toc, page_count, &r.ch, r.level).len()).collect(),
            None => vec![0; self.rows.len()],
        };
        let q = self.query.trim().to_lowercase();
        let indices: Vec<usize> = (0..self.rows.len()).filter(|&i| q.is_empty() || self.rows[i].ch.title.to_lowercase().contains(&q)).collect();
        if indices.is_empty() && !self.rows.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(format!("No chapter matches \u{201c}{}\u{201d}.", self.query.trim())).color(p.muted));
        }
        for chunk in indices.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for &index in chunk {
                    let row = &mut self.rows[index];
                    let valid = row.ch.is_valid(page_count);
                    let enabled = row.ch.enabled;
                    let hot = linked == Some(row.id);
                    let stroke = if !valid {
                        Stroke::new(1.5, p.warn)
                    } else if hot {
                        Stroke::new(1.5, p.accent)
                    } else {
                        Stroke::new(1.0, p.line)
                    };
                    let frame = ui
                        .vertical(|ui| {
                            ui.set_width(card_w);
                            egui::Frame::new()
                                .fill(p.card)
                                .stroke(stroke)
                                .corner_radius(20.0)
                                .inner_margin(Margin::same(PAD as i8))
                                .show(ui, |ui| {
                                    ui.set_width(card_w - 2.0 * PAD - 2.0);
                                    if !enabled {
                                        ui.set_opacity(0.5);
                                    }
                                    let mut edited = false;
                                    ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 12.0;
                                    let left_w = ui.available_width() - 72.0 - 12.0;
                                    ui.vertical(|ui| {
                                    ui.set_width(left_w);
                                    ui.horizontal(|ui| {
                                        let num = if enabled { format!("{:02}", numbers[index]) } else { "skipped".to_string() };
                                        let font = if enabled { display(36.0) } else { display(22.0) };
                                        ui.label(RichText::new(num).font(font).color(if enabled { p.accent_text } else { p.muted }));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if valid {
                                                tag(ui, &pluralize((row.ch.end - row.ch.start + 1) as usize, "page", "pages"), p.accent_text);
                                            } else {
                                                tag(ui, "check the pages", p.warn);
                                            }
                                        });
                                    });
                                    // frameless title with a hairline under it, so it still reads as editable
                                    let title = ui.add(
                                        egui::TextEdit::singleline(&mut row.ch.title)
                                            .font(serif(27.0))
                                            .frame(egui::Frame::new())
                                            .desired_width(f32::INFINITY)
                                            .hint_text("Chapter title"),
                                    );
                                    edited |= title.changed();
                                    let y = title.rect.bottom() + 2.0;
                                    let (w, c) = if title.has_focus() { (1.5, p.accent_text) } else { (1.0, p.line) };
                                    ui.painter().line_segment([pos2(title.rect.left(), y), pos2(title.rect.right(), y)], Stroke::new(w, c));
                                    title.on_hover_text("Click to rename");
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.label(RichText::new("From").color(p.muted));
                                        edited |= ui.add_sized(field, egui::DragValue::new(&mut row.ch.start).range(1..=page_count).speed(0.2)).changed();
                                        ui.label(RichText::new("to").color(p.muted));
                                        edited |= ui.add_sized(field, egui::DragValue::new(&mut row.ch.end).range(1..=page_count).speed(0.2)).changed();
                                    });
                                    });
                                    // first page of the chapter, rendered in the background
                                    let (tr, _) = ui.allocate_exact_size(vec2(72.0, 100.0), Sense::hover());
                                    ui.painter().rect_filled(tr, 8.0, p.card_hi);
                                    if let Some(tex) = self.thumbs.get(&row.ch.start) {
                                        let size = tex.resolution_vec2();
                                        let k = (72.0 / size.x).min(100.0 / size.y);
                                        let img = Rect::from_center_size(tr.center(), size * k);
                                        ui.painter().image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                        ui.painter().rect_stroke(img, 2.0, Stroke::new(1.0, p.line), StrokeKind::Outside);
                                    } else {
                                        paint_icon(ui.painter(), tr.center(), 14.0, Icon::Pdf, p.muted);
                                    }
                                    });
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        if icon_button(ui, p, Icon::Check, tap, enabled, if enabled { "Included. Click to skip" } else { "Skipped. Click to include" }).clicked() {
                                            row.ch.enabled = !enabled;
                                        }
                                        if icon_button(ui, p, Icon::Cross, tap, false, "Remove from the list").clicked() {
                                            remove = Some(index);
                                        }
                                        if kids[index] > 0 && row.saved.is_none() {
                                            let tip = format!("This chapter has {} sections inside. Split it into them", kids[index]);
                                            if icon_button(ui, p, Icon::Split, tap, false, &tip).clicked() {
                                                split = Some(index);
                                            }
                                        }
                                        if !narrow {
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                if enabled && valid {
                                                    let dl = ui.add_enabled_ui(idle, |ui| pill_button(ui, p, Some(Icon::Download), "Download", Look::Primary)).inner;
                                                    if dl.on_hover_text("Download only this chapter as a PDF").clicked() {
                                                        download = Some(row.id);
                                                    }
                                                    if let (Some(path), false) = (&row.saved, mobile()) {
                                                        if icon_button(ui, p, Icon::External, tap, false, "Open the downloaded PDF").clicked() {
                                                            open_file = Some(path.clone());
                                                        }
                                                    }
                                                }
                                            });
                                        }
                                    });
                                    if narrow && enabled && valid {
                                        // on a phone the buttons above leave no room beside Download: it gets a line of its own
                                        ui.add_space(2.0);
                                        let dl = ui.add_enabled_ui(idle, |ui| pill_button(ui, p, Some(Icon::Download), "Download this chapter", Look::Primary)).inner;
                                        if dl.clicked() {
                                            download = Some(row.id);
                                        }
                                    }
                                    if edited {
                                        row.saved = None; // the saved file no longer matches what's on screen
                                    }
                                })
                                .response
                        })
                        .inner;
                    if ui.rect_contains_pointer(frame.rect) {
                        hover_row = Some(row.id);
                    }
                }
            });
            ui.add_space(GAP - 8.0);
        }

        if hover_row.is_some() {
            self.frame_hover = hover_row;
        }
        if let Some(i) = split {
            if let Some(book) = &self.book {
                let parent = &self.rows[i];
                let sections = engine::sub_chapters(&book.toc, page_count, &parent.ch, parent.level);
                let level = parent.level + 1;
                if !sections.is_empty() {
                    let mut new_rows = Vec::new();
                    for ch in sections {
                        self.next_id += 1;
                        new_rows.push(Row { id: self.next_id, ch, level, saved: None });
                    }
                    self.rows.splice(i..=i, new_rows);
                }
            }
        }
        if let Some(i) = remove {
            self.rows.remove(i);
        }
        if let Some(path) = open_file {
            self.open(&path);
        }
        if let Some(id) = download {
            self.download_one(ctx, id);
        }
    }

    // ---- sticky bar

    fn save_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: Pal) {
        let page_count = self.book.as_ref().map_or(0, |b| b.page_count);
        let ticked: Vec<&Row> = self.rows.iter().filter(|r| r.ch.enabled).collect();
        let n = ticked.len();
        let all_valid = ticked.iter().all(|r| r.ch.is_valid(page_count));
        let idle = self.busy.is_none();
        let label = if n == 0 { "Download chapters".to_string() } else { format!("Download {}", pluralize(n, "chapter", "chapters")) };

        if mobile() {
            // no folder to show or change: Android asks where to save when the chapters are ready
            ui.vertical_centered(|ui| match &self.busy {
                Some(Busy::Saving { done, total }) => {
                    let fraction = *done as f32 / (*total).max(1) as f32;
                    ui.add(egui::ProgressBar::new(fraction).desired_width(ui.available_width()).text(format!("Saving {done} of {total}")));
                }
                _ => {
                    let resp = ui.add_enabled_ui(idle && n > 0 && all_valid, |ui| pill_button(ui, p, Some(Icon::Download), &label, Look::Primary)).inner;
                    if resp.clicked() {
                        self.start_save(ctx);
                    }
                    if n > 0 && !all_valid {
                        ui.label(RichText::new("Fix the page ranges marked in amber first").small().color(p.warn));
                    }
                }
            });
            return;
        }

        ui.horizontal(|ui| {
            let (spot, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            paint_icon(ui.painter(), spot.center(), 9.0, Icon::Folder, p.muted);
            ui.label(RichText::new("Downloads go to").color(p.muted));
            #[cfg(not(target_os = "android"))]
            if pill_button(ui, p, None, "Change", Look::Ghost).clicked() {
                let start = self.out_dir.parent().map(Path::to_path_buf).unwrap_or_default();
                if let Some(dir) = rfd::FileDialog::new().set_directory(start).pick_folder() {
                    self.out_dir = dir;
                }
            }
            // a long folder name is cut short, never pushed over the buttons (room kept for the Download button)
            let room = (ui.available_width() - 270.0).max(60.0);
            let folder = pretty_path(&self.out_dir);
            ui.add_sized([room, 22.0], egui::Label::new(RichText::new(folder).monospace().color(p.ink)).truncate())
                .on_hover_text(self.out_dir.display().to_string());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match &self.busy {
                Some(Busy::Saving { done, total }) => {
                    let fraction = *done as f32 / (*total).max(1) as f32;
                    ui.add(egui::ProgressBar::new(fraction).desired_width(240.0).text(format!("Saving {done} of {total}")));
                }
                _ => {
                    let resp = ui.add_enabled_ui(idle && n > 0 && all_valid, |ui| pill_button(ui, p, Some(Icon::Download), &label, Look::Primary)).inner;
                    if resp.clicked() {
                        self.start_save(ctx);
                    }
                    if n == 0 {
                        resp.on_disabled_hover_text("Include at least one chapter");
                    } else if !all_valid {
                        resp.on_disabled_hover_text("Fix the page ranges marked in amber first");
                    }
                }
            });
        });
    }
}

/// One numbered step of the guide: an icon in a disc, a title and a short explanation.
fn guide_step(ui: &mut egui::Ui, p: Pal, icon: Icon, title: &str, text: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = if mobile() { 12.0 } else { 16.0 };
        let size = if mobile() { 40.0 } else { 52.0 };
        let (disc, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        ui.painter().circle_filled(disc.center(), size / 2.0, p.accent.gamma_multiply(0.18));
        paint_icon(ui.painter(), disc.center(), size / 3.0, icon, p.accent_text);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).font(display(if mobile() { 24.0 } else { 28.0 })).color(p.ink));
            ui.label(RichText::new(text).color(p.muted));
        });
    });
    ui.add_space(14.0);
}

/// Big clickable card on the empty screen: one for PDF, one for EPUB. `short` is the phone version.
fn file_card(ui: &mut egui::Ui, p: Pal, icon: Icon, title: &str, sub: &str, width: f32, short: bool) -> Response {
    let (height, disc_y, title_y, sub_y, disc_r) = if short { (176.0, 50.0, 88.0, 134.0, 28.0) } else { (210.0, 62.0, 104.0, 162.0, 34.0) };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hover = resp.hovered();
    let painter = ui.painter();
    painter.rect_filled(rect, 26.0, if hover { p.card_hi } else { p.card });
    painter.rect_stroke(rect, 26.0, Stroke::new(if hover { 1.5 } else { 1.0 }, if hover { p.accent } else { p.line }), StrokeKind::Inside);
    if resp.has_focus() {
        painter.rect_stroke(rect.expand(3.0), 29.0, Stroke::new(2.0, p.ring), StrokeKind::Outside);
    }
    // icon in a coral disc
    let disc = pos2(rect.left() + 56.0 * disc_r / 34.0, rect.top() + disc_y);
    painter.circle_filled(disc, disc_r, p.accent.gamma_multiply(0.16));
    paint_icon(painter, disc, disc_r * 0.65, icon, p.accent_text);
    painter.text(pos2(rect.left() + 26.0, rect.top() + title_y), Align2::LEFT_TOP, title, display(if short { 38.0 } else { 44.0 }), p.ink);
    let galley = painter.layout(sub.to_string(), FontId::proportional(13.5), p.muted, width - 52.0);
    painter.galley(pos2(rect.left() + 26.0, rect.top() + sub_y), galley, p.muted);
    painter.text(pos2(rect.right() - 24.0, rect.top() + 36.0), Align2::RIGHT_CENTER, if mobile() { "tap to choose" } else { "choose file" }, hand(22.0), if hover { p.accent_text } else { p.muted });
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
