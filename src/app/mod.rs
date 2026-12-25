mod backdrop;
mod bar;
mod canvas;
mod column;
mod icons;
mod ink;
mod jobs;
mod panels;
#[cfg(test)]
mod tests;
mod theme;

use crate::board::layout::{Row, WIDTH, rows};
use crate::board::store::Store;
use crate::board::types::{Ink, Mark};
use crate::claude::desk::Desk;
use crate::files::{self, Settings};
use backdrop::Backdrop;
use eframe::egui::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

pub const BAR_HEIGHT: f32 = 52.0;
const TITLE_HEIGHT: f32 = 70.0;
const SAVE_AFTER: f64 = 0.6;
const TOAST_TIME: f64 = 5.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Eraser,
    Text,
    Figure(crate::board::shapes::Figure),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Pages,
    Maths,
    Graph,
    Timer,
    Board,
    Save,
    Claude,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Marking,
    Chat,
}

#[derive(Clone, Copy)]
enum Pick {
    Paper,
    Backdrop,
    Picture,
    Copy,
    Open,
}

struct Drawn {
    mark: Arc<Mark>,
    scale: f32,
    origin: Vec2,
    mesh: Arc<Mesh>,
}

#[derive(Clone, Copy)]
pub struct View {
    pub split: f32,
    pub scale: f32,
    pub origin: Vec2,
    pub bottom: f32,
    pub unit: f32,
}

impl View {
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(x * self.scale, y * self.scale) + self.origin
    }

    pub fn board(&self, pos: Pos2) -> [f32; 2] {
        let at = (pos - self.origin) / self.scale;
        [at.x, at.y]
    }
}

pub struct App {
    keeping: bool,
    store: Store,
    saved: u64,
    seen: u64,
    save_at: Option<f64>,
    settings: Settings,
    saved_settings: Settings,
    settings_at: Option<f64>,
    tool: Tool,
    ink: Ink,
    size: usize,
    scroll: f32,
    reach: f32,
    layout: Option<(u64, String, Arc<Vec<Row>>)>,
    drag: Option<canvas::Drag>,
    typing: Option<canvas::Typing>,
    editing: Option<(String, String)>,
    renaming: Option<String>,
    adding: String,
    drawn: HashMap<usize, Drawn>,
    side: Side,
    asking: Option<column::Asking>,
    chat: column::Chat,
    panel: Option<Panel>,
    tools: panels::Tools,
    toast: Option<(String, f64)>,
    backdrop: Option<Backdrop>,
    icons: icons::Icons,
    pick: Option<Pick>,
    desk: Desk,
    key: Option<String>,
    jobs: jobs::Jobs,
    news: Receiver<jobs::News>,
    post: Sender<jobs::News>,
    ctx: Context,
    runtime: tokio::runtime::Runtime,
}

pub fn start(runtime: tokio::runtime::Runtime) -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")).unwrap_or_default();
    let viewport = ViewportBuilder::default()
        .with_title("Chalkmark")
        .with_icon(icon)
        .with_inner_size([1440.0, 810.0])
        .with_min_inner_size([1120.0, 600.0])
        .with_drag_and_drop(true);
    let mut options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.flags = eframe::wgpu::InstanceFlags::empty();
    }
    eframe::run_native("Chalkmark", options, Box::new(|cc| Ok(Box::new(App::open(&cc.egui_ctx, runtime)))))
}

fn open_boards() -> (Store, Option<String>) {
    let path = files::boards();
    match Store::open(&path) {
        Ok(store) => (store, None),
        Err(_) => {
            let aside = path.with_file_name(format!("boards-damaged-{}.json", crate::board::store::uid()));
            let note = match std::fs::rename(&path, &aside) {
                Ok(()) => format!("Your boards couldn't be read, so they were kept at {}.", aside.display()),
                Err(error) => format!("Your boards couldn't be read: {error}"),
            };
            (Store::default(), Some(note))
        }
    }
}

impl App {
    fn open(ctx: &Context, runtime: tokio::runtime::Runtime) -> Self {
        let (store, problem) = open_boards();
        let mut app = Self::new(ctx, runtime, store, Settings::load());
        app.keeping = true;
        app.key = files::load_key();
        jobs::listen(&app.runtime, app.post.clone(), ctx.clone());
        app.load_backdrop();
        if let Some(problem) = problem {
            app.say(problem);
        }
        app
    }

    fn new(ctx: &Context, runtime: tokio::runtime::Runtime, store: Store, settings: Settings) -> Self {
        theme::install(ctx);
        let (post, news) = channel();
        Self {
            keeping: false,
            store,
            saved: 0,
            seen: 0,
            save_at: None,
            saved_settings: settings.clone(),
            settings,
            settings_at: None,
            tool: Tool::Pen,
            ink: Ink::Yellow,
            size: 1,
            scroll: 0.0,
            reach: 0.0,
            layout: None,
            drag: None,
            typing: None,
            editing: None,
            renaming: None,
            adding: String::new(),
            drawn: HashMap::new(),
            side: Side::Marking,
            asking: None,
            chat: column::Chat::default(),
            panel: None,
            tools: panels::Tools::default(),
            toast: None,
            backdrop: None,
            icons: icons::Icons::default(),
            pick: None,
            desk: Desk::default(),
            key: None,
            jobs: jobs::Jobs::default(),
            news,
            post,
            ctx: ctx.clone(),
            runtime,
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), self.ctx.input(|i| i.time) + TOAST_TIME));
    }

    fn load_backdrop(&mut self) {
        let ctx = self.ctx.clone();
        self.backdrop = self.settings.picture.clone().map(|path| Backdrop::open(path, ctx));
    }

    fn rows(&mut self) -> Arc<Vec<Row>> {
        let board = self.store.board().clone();
        if let Some((revision, id, rows)) = &self.layout
            && *revision == self.store.revision()
            && *id == board.id
        {
            return rows.clone();
        }
        let rows = Arc::new(rows(&board, measure(&self.ctx)));
        self.layout = Some((self.store.revision(), board.id.clone(), rows.clone()));
        rows
    }

    fn save(&mut self) {
        self.save_at = None;
        if !self.keeping {
            return;
        }
        match self.store.save(&files::boards()) {
            Ok(()) => self.saved = self.store.revision(),
            Err(error) => self.say(format!("Your board couldn't be saved: {error}")),
        }
    }

    fn save_settings(&mut self) {
        self.settings_at = None;
        self.saved_settings = self.settings.clone();
        if !self.keeping {
            return;
        }
        if let Err(error) = self.settings.save() {
            self.say(format!("Your settings couldn't be saved: {error}"));
        }
    }

    fn keep(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        if self.store.revision() != self.seen {
            self.seen = self.store.revision();
            self.save_at = Some(now + SAVE_AFTER);
        }
        if self.settings != self.saved_settings && self.settings_at.is_none() {
            self.settings_at = Some(now + SAVE_AFTER);
        }
        if self.save_at.is_some_and(|at| now >= at) && self.drag.is_none() {
            self.save();
        }
        if self.settings_at.is_some_and(|at| now >= at) {
            self.save_settings();
        }
        if self.save_at.is_some() || self.settings_at.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn keys(&mut self, ctx: &Context) {
        if ctx.text_edit_focused() {
            return;
        }
        let pressed = |modifiers: Modifiers, key: Key| ctx.input_mut(|i| i.consume_key(modifiers, key));
        let again = pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || pressed(Modifiers::COMMAND, Key::Y);
        if again {
            self.store.redo();
        }
        if pressed(Modifiers::COMMAND, Key::Z) {
            self.store.undo();
        }
        let pens = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7];
        for (key, ink) in pens.into_iter().zip(bar::PENS) {
            if pressed(Modifiers::NONE, key) {
                (self.tool, self.ink) = (Tool::Pen, ink);
            }
        }
        for (key, tool) in [
            (Key::P, Tool::Pen),
            (Key::E, Tool::Eraser),
            (Key::T, Tool::Text),
            (Key::L, Tool::Figure(crate::board::shapes::Figure::Line)),
        ] {
            if pressed(Modifiers::NONE, key) {
                self.tool = tool;
            }
        }
        for (key, by) in [(Key::PageDown, 500.0), (Key::PageUp, -500.0), (Key::ArrowDown, 80.0), (Key::ArrowUp, -80.0)]
        {
            if pressed(Modifiers::NONE, key) {
                self.scroll += by;
            }
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            self.panel = None;
        }
    }

    fn view(&self, rect: Rect) -> View {
        let split = (rect.width() * 0.67).round();
        let scale = split / WIDTH;
        View {
            split,
            scale,
            origin: vec2(0.0, TITLE_HEIGHT - self.scroll * scale),
            bottom: rect.bottom() - BAR_HEIGHT,
            unit: (rect.width() / 1440.0).clamp(0.82, 1.4),
        }
    }

    fn scrolling(&mut self, ui: &Ui, view: &View) {
        let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|pos| {
            let chat = self.side == Side::Chat && pos.x > view.split;
            pos.y < view.bottom && !chat && ui.ctx().layer_id_at(pos).is_none_or(|layer| layer == ui.layer_id())
        });
        if over {
            self.scroll -= ui.input(|i| i.smooth_scroll_delta()).y / view.scale;
        }
        if let Some(touch) = ui.input(|i| i.multi_touch()) {
            self.drag = None;
            self.scroll -= touch.translation_delta.y / view.scale;
        }
        let last = self.rows().last().map_or(0.0, |row| row.top);
        self.scroll = self.scroll.clamp(0.0, (last + 500.0).max(self.reach));
    }

    fn drops(&mut self, ctx: &Context) {
        let paths: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|file| Some(file.path().to_path_buf()).filter(|path| path.is_file()))
                .collect()
        });
        for path in paths {
            if path.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("json")) {
                self.open_copy(&path);
            } else {
                self.attach(&path);
            }
        }
    }

    fn picking(&mut self, frame: &eframe::Frame) {
        let Some(pick) = self.pick.take() else { return };
        let dialog = rfd::FileDialog::new().set_parent(frame);
        let name: String = self.store.board().name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
        let pictures = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];
        match pick {
            Pick::Paper => {
                let chosen = dialog.add_filter("Papers and photos", &["pdf", "png", "jpg", "jpeg", "webp", "bmp"]);
                chosen.pick_files().unwrap_or_default().iter().for_each(|path| self.attach(path));
            }
            Pick::Backdrop => {
                let videos = ["mp4", "webm", "mov", "mkv", "avi", "m4v"];
                let all: Vec<&str> = pictures.into_iter().chain(videos).collect();
                if let Some(path) = dialog.add_filter("Pictures and videos", &all).pick_file() {
                    self.settings.picture = Some(path);
                    self.load_backdrop();
                }
            }
            Pick::Picture => {
                let Some(path) =
                    dialog.set_file_name(format!("{name}.png")).add_filter("Picture", &["png"]).save_file()
                else {
                    return;
                };
                let rows = self.rows();
                let shot = crate::picture::of_board(self.store.board(), &rows, self.settings.color);
                let done = shot.and_then(|shot| std::fs::write(&path, shot.png).map_err(|error| error.to_string()));
                self.report(done, "Picture saved.");
            }
            Pick::Copy => {
                let Some(path) =
                    dialog.set_file_name(format!("{name}.json")).add_filter("Board", &["json"]).save_file()
                else {
                    return;
                };
                let raw = serde_json::to_vec(self.store.board().as_ref()).map_err(|error| error.to_string());
                let done = raw.and_then(|raw| std::fs::write(&path, raw).map_err(|error| error.to_string()));
                self.report(done, "Copy saved.");
            }
            Pick::Open => {
                if let Some(path) = dialog.add_filter("Board", &["json"]).pick_file() {
                    self.open_copy(&path);
                }
            }
        }
    }

    fn report(&mut self, done: Result<(), String>, message: &str) {
        self.say(done.map_or_else(|error| format!("That didn't save: {error}"), |()| message.to_owned()));
    }

    fn open_copy(&mut self, path: &std::path::Path) {
        match std::fs::read_to_string(path).ok().and_then(|raw| crate::board::store::parse_board(&raw)) {
            Some(board) => {
                self.store.insert_board(board);
                self.scroll = 0.0;
            }
            None => self.say("That file isn't a Chalkmark board."),
        }
    }

    fn toast(&mut self, ui: &Ui, rect: Rect) {
        let Some((text, until)) = &self.toast else { return };
        let left = until - ui.input(|i| i.time);
        if left <= 0.0 {
            self.toast = None;
            return;
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
        let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("toast")));
        let galley = painter.layout(text.clone(), theme::label(17.0), theme::TEXT, 620.0);
        let size = galley.size() + vec2(32.0, 20.0);
        let at = pos2(rect.center().x - size.x / 2.0, rect.bottom() - BAR_HEIGHT - 28.0 - size.y);
        painter.rect_filled(Rect::from_min_size(at, size), 2, Color32::WHITE);
        painter.galley(at + vec2(16.0, 11.0), galley, theme::TEXT);
    }
}

pub fn measure(ctx: &Context) -> impl Fn(&str) -> f32 + use<> {
    let ctx = ctx.clone();
    move |text: &str| {
        ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), theme::print(29.0), Color32::WHITE).size().x)
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.hear(ctx);
        self.keep(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let rect = ctx.content_rect();
        ui.set_clip_rect(rect);
        ui.visuals_mut().override_text_color = None;
        ui.visuals_mut().text_cursor.stroke = Stroke::new(2.0, Color32::WHITE);
        ui.visuals_mut().weak_text_color = Some(theme::QUIET);
        self.icons.prepare(&ctx);
        self.drops(&ctx);
        self.keys(&ctx);
        let [r, g, b] = self.settings.color;
        ui.painter().rect_filled(rect, 0, Color32::from_rgb(r, g, b));
        if let Some(backdrop) = &mut self.backdrop {
            let state = backdrop.update(&ctx);
            backdrop.paint(ui.painter(), rect, self.settings.dim);
            if let Err(error) = state {
                self.say(error);
            }
        }
        let view = self.view(rect);
        self.scrolling(ui, &view);
        let view = self.view(rect);
        self.canvas(ui, rect, &view);
        self.column(ui, rect, &view);
        self.bar(ui, rect);
        self.panels(&ctx, rect);
        self.toast(ui, rect);
        self.picking(frame);
    }

    fn on_exit(&mut self) {
        self.commit_typing();
        if self.store.revision() != self.saved {
            self.save();
        }
        if self.settings != self.saved_settings {
            self.save_settings();
        }
    }
}
