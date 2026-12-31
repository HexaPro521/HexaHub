//! The window: a tile for each app and the files used last.

use crate::find::{self, AI, APPS, Found, Program, Recent};
use crate::start;
use eframe::egui::{self, Align, Align2, Button, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Key, Layout, Margin, Modal, Panel, Popup, Pos2, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, Ui, WidgetInfo, vec2};
use hexa_ui::{HUB, Palette};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// None follows the system.
    pub dark: Option<bool>,
    pub motion: Option<bool>,
    /// The folder that holds `Releases` and `HexaAI`.
    pub folder: Option<PathBuf>,
    pub recent: bool,
    /// Files that stay at the top of the list.
    pub pinned: Vec<PathBuf>,
    /// Names of apps without a tile. Searching still finds them.
    pub hidden: Vec<String>,
    /// Whether the note is shown, and what is in it.
    pub notes: bool,
    pub note: String,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { dark: Some(true), motion: None, folder: None, recent: true, pinned: vec![], hidden: vec![], notes: false, note: String::new() }
    }
}

enum News {
    Apps(Vec<Found>),
    Recent(Vec<Recent>),
    /// Whether HexaAI runs, asked from time to time.
    Ai(bool),
    AiReady(SocketAddr, bool),
}

pub struct Hub {
    pub settings: Settings,
    stored: Settings,
    file: Option<PathBuf>,
    pub apps: Vec<Found>,
    pub recent: Vec<Recent>,
    pub search: String,
    pub toast: Option<(String, f64)>,
    pub message: Option<String>,
    /// A file that several apps could open.
    pub choose: Option<(PathBuf, Vec<usize>)>,
    news: (Sender<News>, Receiver<News>),
    icons: Vec<TextureHandle>,
    ai: Option<Child>,
    pub ai_on: bool,
    ai_starting: bool,
    looked: f64,
    theme: Option<Option<bool>>,
    /// For tests: only notes what would have been started.
    pub dry: Option<Vec<(PathBuf, Option<PathBuf>)>>,
}

impl Hub {
    pub fn new(ctx: &egui::Context, data: Option<PathBuf>) -> Hub {
        ctx.set_fonts(hexa_ui::fonts());
        hexa_ui::install(ctx, &HUB);
        let file = data.map(|d| d.join("settings.json"));
        let settings: Settings = file.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let icons = APPS
            .iter()
            .map(|(a, _)| ctx.load_texture(a.name, egui::ColorImage::from_rgba_unmultiplied([128, 128], &hexa_ui::icon::rgba(a, 128)), egui::TextureOptions::LINEAR))
            .collect();
        let mut hub = Hub {
            stored: settings.clone(),
            settings,
            file,
            apps: vec![Found::default(); APPS.len()],
            recent: vec![],
            search: String::new(),
            toast: None,
            message: None,
            choose: None,
            news: channel(),
            icons,
            ai: None,
            ai_on: false,
            ai_starting: false,
            looked: 0.0,
            theme: None,
            dry: None,
        };
        // Next to the other downloads, it knows where they are; and still does once it is installed.
        if let Some(h) = std::env::current_exe().ok().and_then(|e| find::home(&e)) {
            hub.settings.folder = Some(h);
        }
        hub.look(ctx);
        hub
    }
    pub fn animated(&self) -> bool {
        self.settings.motion.unwrap_or(!crate::motion::reduced())
    }
    pub fn say(&mut self, ctx: &egui::Context, t: impl Into<String>) {
        self.toast = Some((t.into(), ctx.input(|i| i.time) + 5.0));
    }

    /// Looks for apps and files, without holding up the window.
    pub fn look(&mut self, ctx: &egui::Context) {
        let (tx, ctx, root, files) = (self.news.0.clone(), ctx.clone(), self.settings.folder.clone(), self.settings.recent);
        let at = self.ai_address();
        std::thread::spawn(move || {
            let _ = tx.send(News::Apps(APPS.iter().map(|(a, _)| find::look(root.as_deref(), a, find::installed(a))).collect()));
            ctx.request_repaint();
            let _ = tx.send(News::Ai(start::ai_answers(at)));
            ctx.request_repaint();
            let _ = tx.send(News::Recent(if files { find::recent(&find::places(), 90) } else { vec![] }));
            ctx.request_repaint();
        });
    }
    fn ai_address(&self) -> SocketAddr {
        let p = self.apps.get(AI).and_then(|f| f.program.as_ref());
        let dir = p.and_then(|p| p.folder.clone().or(p.path.parent().map(Path::to_path_buf))).or_else(|| self.settings.folder.as_ref().map(|f| f.join("HexaAI")));
        start::ai_address(&dir.and_then(|d| std::fs::read_to_string(d.join("hexa.toml")).ok()).unwrap_or_default())
    }
    fn hear(&mut self, ctx: &egui::Context) {
        while let Ok(n) = self.news.1.try_recv() {
            match n {
                News::Apps(a) => self.apps = a,
                News::Recent(r) => self.recent = r,
                News::Ai(on) => self.ai_on = on,
                News::AiReady(at, ok) => {
                    (self.ai_on, self.ai_starting) = (ok, false);
                    if !ok {
                        self.message = Some("HexaAI does not answer. Start it by hand to see what it says.".into());
                    } else if let Err(e) = start::open(&format!("http://{at}")) {
                        self.message = Some(e);
                    } else {
                        self.say(ctx, "HexaAI is open in your browser. It runs until you close HexaHub.");
                    }
                }
            }
        }
        if let Some(c) = &mut self.ai
            && matches!(c.try_wait(), Ok(Some(_)))
        {
            self.ai = None;
            self.ai_on = false;
        }
    }

    pub fn launch(&mut self, ctx: &egui::Context, app: usize, file: Option<PathBuf>) {
        let name = APPS[app].0.name;
        let Some(p) = self.apps[app].program.clone() else {
            return self.missing(app);
        };
        if let Some(d) = &mut self.dry {
            return d.push((p.path, file));
        }
        if app == AI {
            return self.launch_ai(ctx, &p);
        }
        match start::run(&p, file.as_deref()) {
            Ok(_) => self.say(ctx, format!("Starting {name}…")),
            Err(e) => self.message = Some(e),
        }
    }
    fn missing(&mut self, app: usize) {
        let name = APPS[app].0.name;
        self.message = Some(format!("{name} was not found on this computer. Install it, or choose the folder that holds your Releases folder in the menu."));
    }
    fn launch_ai(&mut self, ctx: &egui::Context, p: &Program) {
        if self.ai_starting {
            return;
        }
        let at = self.ai_address();
        if !start::ai_answers(at) {
            match start::ai_run(p) {
                Ok(c) => self.ai = Some(c),
                Err(e) => return self.message = Some(e),
            }
            self.say(ctx, "Starting HexaAI…");
        }
        self.ai_starting = true;
        let (tx, ctx) = (self.news.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(News::AiReady(at, start::ai_wait(at)));
            ctx.request_repaint();
        });
    }
    pub fn stop_ai(&mut self) {
        if let Some(c) = self.ai.take() {
            start::ai_stop(c);
            self.ai_on = false;
        }
    }
    /// Opens a file with the app it belongs to.
    pub fn open(&mut self, ctx: &egui::Context, file: PathBuf) {
        let ext = file.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
        match find::apps_for(&ext)[..] {
            [app] => self.launch(ctx, app, Some(file)),
            ref several => self.choose = Some((file, several.to_vec())),
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.hear(&ctx);
        let on = self.animated();
        if (ctx.global_style().animation_time > 0.0) != on {
            hexa_ui::motion(&ctx, on);
        }
        if self.theme != Some(self.settings.dark) {
            self.theme = Some(self.settings.dark);
            ctx.set_theme(match self.settings.dark {
                None => egui::ThemePreference::System,
                Some(true) => egui::ThemePreference::Dark,
                Some(false) => egui::ThemePreference::Light,
            });
        }
        // Coming back from an app, there may be new files or versions.
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true)))) && now - self.looked > 5.0 {
            self.looked = now;
            self.look(&ctx);
        }
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
            self.open(&ctx, f.path().to_path_buf());
        }
        if let Some((_, end)) = &self.toast {
            let left = (*end - now) as f32;
            if left < 0.0 { self.toast = None } else { ctx.request_repaint_after_secs(left + 0.05) }
        }

        let p = Palette::new(&HUB, ctx.global_style().visuals.dark_mode);
        hexa_ui::strip(ui, &HUB);
        Panel::top("top").frame(Frame::new().inner_margin(Margin::symmetric(20, 12)).fill(p.panel)).show(ui, |ui| self.top(ui));
        Panel::bottom("status").frame(Frame::new().inner_margin(Margin::symmetric(20, 0)).fill(p.panel)).exact_size(28.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let t = match (&self.toast, self.ai_starting) {
                    (Some((t, _)), _) => RichText::new(t),
                    (_, true) => RichText::new("Starting HexaAI…"),
                    _ => RichText::new("Click an app to start it. Drop a file here to open it with its app.").weak(),
                };
                ui.add(egui::Label::new(t.small()).truncate());
            });
        });
        egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin::symmetric(20, 16)).fill(p.bg)).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                self.answer(ui, &p);
                self.tiles(ui, &p);
                self.note(ui);
                self.files(ui, &p);
            });
        });
        self.dialogs(&ctx);
        if self.settings != self.stored {
            self.stored = self.settings.clone();
            if let Some(f) = &self.file {
                let _ = f.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(f, serde_json::to_vec_pretty(&self.settings).unwrap_or_default());
            }
        }
    }

    fn top(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("HexaHub");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("Menu", |ui| self.menu(ui));
                let w = (ui.available_width() - 20.0).clamp(80.0, 260.0);
                let find = Id::unique("search");
                let r = ui.add(TextEdit::singleline(&mut self.search).id(find).hint_text("Search or calculate").desired_width(w));
                r.ctx.accesskit_node_builder(r.id, |n| n.set_label("Search"));
                let ctx = ui.ctx().clone();
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F)) {
                    r.request_focus();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.search.trim().is_empty() {
                    if let Some(x) = result(&self.search) {
                        self.copy_result(&ctx, x);
                    } else if let Some(app) = self.matching().first().copied() {
                        self.launch(&ctx, app, None);
                    } else if let Some(f) = self.files_matching().first().cloned() {
                        self.launch(&ctx, f.app, Some(f.path));
                    }
                }
                if r.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.search.clear();
                }
            });
        });
    }
    fn menu(&mut self, ui: &mut Ui) {
        if ui.button("Look again").on_hover_text("For new versions and files").clicked() {
            self.look(ui.ctx());
        }
        if ui.button("Choose the apps folder…").on_hover_text("The folder that holds Releases and HexaAI").clicked()
            && let Some(d) = rfd::FileDialog::new().pick_folder()
        {
            match find::home(&d) {
                Some(h) => {
                    self.settings.folder = Some(h);
                    self.look(ui.ctx());
                }
                None => self.message = Some("There is no Releases folder in there.".into()),
            }
        }
        if ui.button("Websites of the apps").clicked()
            && let Err(e) = start::open("https://hexapro521.github.io/")
        {
            self.message = Some(e);
        }
        ui.separator();
        if ui.checkbox(&mut self.settings.recent, "Recent files").changed() {
            self.look(ui.ctx());
        }
        ui.checkbox(&mut self.settings.notes, "Note").on_hover_text("A place for short notes on this page");
        if !self.settings.hidden.is_empty() {
            ui.menu_button("Hidden apps", |ui| {
                for name in self.settings.hidden.clone() {
                    if ui.button(format!("Show {name}")).clicked() {
                        self.settings.hidden.retain(|n| *n != name);
                    }
                }
            });
        }
        let mut on = self.animated();
        if ui.checkbox(&mut on, "Animations").changed() {
            self.settings.motion = Some(on);
        }
        ui.menu_button("Theme", |ui| {
            for (name, v) in [("Dark", Some(true)), ("Light", Some(false)), ("Like the system", None)] {
                ui.radio_value(&mut self.settings.dark, v, name);
            }
        });
        ui.separator();
        ui.label(RichText::new(format!("HexaHub {}", env!("CARGO_PKG_VERSION"))).weak().small());
    }

    fn matching(&self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        (0..APPS.len()).filter(|&i| q.is_empty() && !self.settings.hidden.iter().any(|n| n == APPS[i].0.name) || !q.is_empty() && (APPS[i].0.name.to_lowercase().contains(&q) || APPS[i].1.to_lowercase().contains(&q))).collect()
    }
    fn files_matching(&self) -> Vec<Recent> {
        let q = self.search.trim().to_lowercase();
        let pinned = self.settings.pinned.iter().filter_map(|p| {
            // Also those that are too old for the list, but not the ones that were deleted.
            self.recent.iter().find(|r| r.path == *p).cloned().or_else(|| find::one(p))
        });
        let rest = self.recent.iter().filter(|r| !self.settings.pinned.contains(&r.path)).cloned();
        pinned.chain(rest).filter(|r| r.path.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&q))).collect()
    }

    /// What a calculation in the search field gives.
    fn answer(&mut self, ui: &mut Ui, p: &Palette) {
        let Some(x) = result(&self.search) else { return };
        Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(10).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Copy").on_hover_text("Or press Enter").clicked() {
                        self.copy_result(&ui.ctx().clone(), x.clone());
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(format!("= {x}")).size(24.0)).truncate());
                    });
                });
            });
        });
        ui.add_space(12.0);
    }
    fn copy_result(&mut self, ctx: &egui::Context, x: String) {
        self.say(ctx, format!("Copied {x}"));
        ctx.copy_text(x);
    }
    fn note(&mut self, ui: &mut Ui) {
        if !self.settings.notes || !self.search.trim().is_empty() {
            return;
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Note").font(FontId::new(15.0, FontFamily::Name(hexa_ui::BOLD.into()))));
        let r = ui.add(TextEdit::multiline(&mut self.settings.note).hint_text("Write anything here. It is kept on this computer.").desired_rows(3).desired_width(f32::INFINITY).char_limit(20_000));
        r.ctx.accesskit_node_builder(r.id, |n| n.set_label("Your note"));
    }

    fn tiles(&mut self, ui: &mut Ui, p: &Palette) {
        let list = self.matching();
        if list.is_empty() && result(&self.search).is_none() {
            ui.label(RichText::new(if self.search.trim().is_empty() { "All apps are hidden. The menu shows them again." } else { "No app with this name" }).weak());
        }
        let gap = 12.0;
        let columns = ((ui.available_width() + gap) / (140.0 + gap)).floor().clamp(1.0, 7.0);
        let size = vec2((ui.available_width() + gap) / columns - gap - 0.01, 148.0);
        for row in list.chunks(columns as usize) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &i in row {
                    let r = self.tile(ui, p, i, size);
                    if r.clicked() {
                        self.launch(&ui.ctx().clone(), i, None);
                    }
                    Popup::context_menu(&r).show(|ui| self.tile_menu(ui, i));
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
    }
    fn tile(&self, ui: &mut Ui, p: &Palette, i: usize, size: egui::Vec2) -> Response {
        let ((app, what), f) = (APPS[i], &self.apps[i]);
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, app.name));
        let on = ui.ctx().animate_bool(resp.id, resp.hovered() || resp.has_focus());
        let paint = ui.painter();
        let fill = p.panel.lerp_to_gamma(p.raised, on * 0.8);
        let edge = if resp.has_focus() { p.accent } else { p.line };
        paint.rect(r, CornerRadius::same(10), if resp.is_pointer_button_down_on() { p.active } else { fill }, Stroke::new(1.0, edge), StrokeKind::Inside);
        let there = f.program.is_some();
        let icon = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 44.0), vec2(56.0, 56.0) * (1.0 + 0.06 * on));
        paint.image(self.icons[i].id(), icon, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), if there { Color32::WHITE } else { Color32::from_white_alpha(70) });
        let mid = |y: f32| Pos2::new(r.center().x, r.top() + y);
        paint.text(mid(88.0), Align2::CENTER_CENTER, app.name, FontId::new(15.0, FontFamily::Name(hexa_ui::BOLD.into())), if there { p.text } else { p.dim });
        paint.text(mid(107.0), Align2::CENTER_CENTER, what, FontId::proportional(12.5), p.dim);
        let (state, c) = match (&f.program, &f.setup) {
            _ if i == AI && self.ai_on => ("Running".to_string(), p.accent),
            (None, _) => ("Not found".into(), p.dim),
            (Some(_), Some((_, v))) if f.installed => (format!("Update to {}", find::show(*v)), p.accent),
            (Some(g), _) => (g.version.map(find::show).unwrap_or_default(), p.dim),
        };
        paint.text(mid(128.0), Align2::CENTER_CENTER, state, FontId::proportional(11.5), c);
        if on > 0.0 {
            let w = r.width() * 0.5 * on;
            hexa_ui::gradient(paint, Rect::from_center_size(Pos2::new(r.center().x, r.bottom() - 2.5), vec2(w, 3.0)), app);
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
    fn tile_menu(&mut self, ui: &mut Ui, i: usize) {
        let (ctx, f, name) = (ui.ctx().clone(), self.apps[i].clone(), APPS[i].0.name);
        if ui.add_enabled(f.program.is_some(), Button::new("Start")).clicked() {
            self.launch(&ctx, i, None);
        }
        let last: Vec<PathBuf> = self.recent.iter().filter(|r| r.app == i).take(5).map(|r| r.path.clone()).collect();
        if f.program.is_some() && !last.is_empty() {
            ui.separator();
            for path in last {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let short = if name.chars().count() > 34 { format!("{}…", name.chars().take(33).collect::<String>()) } else { name };
                if ui.button(short).on_hover_text(path.to_string_lossy()).clicked() {
                    self.launch(&ctx, i, Some(path));
                }
            }
            ui.separator();
        }
        if i == AI {
            if self.ai.is_some() && ui.button("Stop").clicked() {
                self.stop_ai();
            }
        } else if ui.button("Open the website").clicked()
            && let Err(e) = start::open(&format!("https://hexapro521.github.io/{name}/"))
        {
            self.message = Some(e);
        }
        if ui.button("Hide").on_hover_text("The menu shows it again").clicked() {
            self.settings.hidden.push(name.into());
        }
        if let Some((setup, v)) = &f.setup
            && ui.button(format!("{} {}…", if f.installed { "Update to" } else { "Install" }, find::show(*v))).clicked()
        {
            let p = Program { path: setup.clone(), folder: None, version: None, installed: false };
            if let Err(e) = start::run(&p, None) {
                self.message = Some(e);
            }
        }
        if let Some(p) = &f.program
            && ui.button("Show in its folder").clicked()
            && let Err(e) = start::reveal(&p.path)
        {
            self.message = Some(e);
        }
    }

    fn files(&mut self, ui: &mut Ui, p: &Palette) {
        let mut list = self.files_matching();
        list.truncate(12.max(self.settings.pinned.len()));
        if list.is_empty() || !self.settings.recent {
            return;
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Files").font(FontId::new(15.0, FontFamily::Name(hexa_ui::BOLD.into()))));
        for f in list {
            let name = f.path.file_name().unwrap_or_default().to_string_lossy().to_string();
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            if resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r, 6.0, p.raised);
            }
            let icon = Rect::from_center_size(r.left_center() + vec2(18.0, 0.0), vec2(22.0, 22.0));
            ui.painter().image(self.icons[f.app].id(), icon, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            let pinned = self.settings.pinned.contains(&f.path);
            let when = ui.painter().text(r.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, if pinned { "Pinned".into() } else { find::ago(f.when) }, FontId::proportional(12.0), p.dim);
            let place = f.path.parent().and_then(|d| d.file_name()).unwrap_or_default().to_string_lossy().to_string();
            let text = |t: String, w: f32, c| egui::WidgetText::from(RichText::new(t).color(c)).into_galley(ui, Some(egui::TextWrapMode::Truncate), w, egui::TextStyle::Body);
            let room = when.left() - r.left() - 50.0;
            let a = text(name, room * 0.65, p.text);
            let x = r.left() + 38.0;
            let b = text(place, (room - a.size().x - 12.0).max(10.0), p.dim);
            let y = |h: f32| r.center().y - h / 2.0;
            let next = x + a.size().x + 12.0;
            ui.painter().galley(Pos2::new(x, y(a.size().y)), a, p.text);
            ui.painter().galley(Pos2::new(next, y(b.size().y)), b, p.dim);
            let resp = resp.on_hover_text(f.path.to_string_lossy());
            if resp.clicked() {
                self.launch(&ui.ctx().clone(), f.app, Some(f.path.clone()));
            }
            resp.context_menu(|ui| {
                if ui.button(if pinned { "Unpin" } else { "Pin to the top" }).clicked() {
                    if pinned {
                        self.settings.pinned.retain(|p| *p != f.path);
                    } else {
                        self.settings.pinned.push(f.path.clone());
                    }
                }
                if ui.button("Show in its folder").clicked()
                    && let Err(e) = start::reveal(&f.path)
                {
                    self.message = Some(e);
                }
            });
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let frame = Frame::popup(&ctx.global_style()).inner_margin(16);
        if let Some(t) = self.message.clone() {
            let r = Modal::new(Id::unique("message")).frame(frame).show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.label(t);
                ui.add_space(10.0);
                hexa_ui::primary(ui, &HUB, "OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter))
            });
            if r.inner || r.should_close() {
                self.message = None;
            }
        } else if let Some((file, apps)) = self.choose.clone() {
            let r = Modal::new(Id::unique("choose")).frame(frame).show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.heading("Open with");
                ui.label(RichText::new(format!("Older versions of several apps used the same ending as {}.", file.file_name().unwrap_or_default().to_string_lossy())).weak());
                ui.add_space(6.0);
                let mut hit = None;
                ui.horizontal(|ui| {
                    for i in apps {
                        if ui.button(APPS[i].0.name).clicked() {
                            hit = Some(i);
                        }
                    }
                });
                hit
            });
            if let Some(i) = r.inner {
                self.choose = None;
                self.launch(ctx, i, Some(file));
            } else if r.should_close() {
                self.choose = None;
            }
        }
    }
}

/// The result if this is a calculation, and not just a number or the name of an app.
pub fn result(t: &str) -> Option<String> {
    if !t.chars().any(|c| c.is_ascii_digit()) || t.trim().parse::<f64>().is_ok() || t.len() > 500 {
        return None;
    }
    let x = crate::calc::run(t, true, 0.0, &[]).ok().filter(|x| x.is_finite())?;
    // Twelve digits: what rounding spoils in the last ones is not shown.
    let s = format!("{x:.11e}").parse::<f64>().ok()?;
    Some(if s != 0.0 && !(1e-6..1e15).contains(&s.abs()) { format!("{s:e}") } else { format!("{s}") })
}

impl eframe::App for Hub {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.show(ui);
    }
}
impl Drop for Hub {
    /// Nobody could end HexaAI afterwards, because it has no window.
    fn drop(&mut self) {
        self.stop_ai();
    }
}
