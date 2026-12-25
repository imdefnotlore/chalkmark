use super::theme::{self, BAR};
use super::{App, BAR_HEIGHT, Panel, Pick, View};
use crate::board::erase::label_size;
use crate::board::layout::MARGIN;
use crate::board::store::uid;
use crate::board::types::{Author, Backing, Ink, Mark, Shape};
use crate::files::{self, MODELS};
use crate::tools::formulas::FORMULAS;
use crate::tools::units::{UNITS, convert};
use crate::tools::{expression, graph, tidy::tidy_maths};
use eframe::egui::{self, *};
use std::time::{Duration, Instant};

const COLORS: [[u8; 3]; 6] = [[8, 9, 10], [22, 54, 42], [16, 28, 52], [48, 26, 30], [44, 44, 46], [58, 44, 32]];

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Sheet {
    #[default]
    Calculator,
    Units,
    Formulas,
    Random,
}

pub struct Tools {
    sheet: Sheet,
    sum: String,
    degrees: bool,
    kind: usize,
    units: [usize; 2],
    amount: String,
    range: [i64; 2],
    rolled: Option<i64>,
    curve: String,
    span: [f64; 2],
    problem: Option<String>,
    minutes: u32,
    started: Option<Instant>,
    before: Duration,
    counting_down: bool,
    renaming: Option<(String, String)>,
    key: String,
    connected: Option<bool>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            sheet: Sheet::default(),
            sum: String::new(),
            degrees: true,
            kind: 0,
            units: [1, 2],
            amount: "1".into(),
            range: [1, 6],
            rolled: None,
            curve: "x^2".into(),
            span: [-5.0, 5.0],
            problem: None,
            minutes: 25,
            started: None,
            before: Duration::ZERO,
            counting_down: true,
            renaming: None,
            key: String::new(),
            connected: None,
        }
    }
}

fn face(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
}

impl Tools {
    fn spent(&self) -> Duration {
        self.before + self.started.map_or(Duration::ZERO, |at| at.elapsed())
    }

    fn total(&self) -> Duration {
        Duration::from_secs(self.minutes as u64 * 60)
    }

    fn shown(&self) -> Duration {
        if !self.counting_down {
            return self.spent();
        }
        let left = self.total().saturating_sub(self.spent());
        if left.subsec_nanos() > 0 { left + Duration::from_secs(1) } else { left }
    }

    pub fn clock(&self, ctx: &Context) -> Option<String> {
        self.started?;
        ctx.request_repaint_after(Duration::from_millis(250));
        Some(face(self.shown()))
    }

    fn pause(&mut self) {
        self.before = self.spent();
        self.started = None;
    }
}

fn random(low: i64, high: i64) -> Option<i64> {
    let span = high.checked_sub(low)?.checked_add(1).filter(|span| *span > 0)? as u64;
    let limit = u64::MAX - u64::MAX % span;
    loop {
        let value = getrandom::u64().ok()?;
        if value < limit {
            return Some(low + (value % span) as i64);
        }
    }
}

fn tabs<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, items: &[(T, &str)]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (item, name) in items {
            let on = value == item;
            let button = Button::new(*name).fill(if on { theme::TEXT } else { Color32::TRANSPARENT });
            let text = if on { Color32::WHITE } else { theme::TEXT };
            ui.scope(|ui| {
                ui.visuals_mut().override_text_color = Some(text);
                if ui.add(button).clicked() {
                    *value = *item;
                }
            });
        }
    });
}

fn big(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::label_bold(30.0)));
}

impl App {
    pub(super) fn panels(&mut self, ctx: &Context, rect: Rect) {
        self.ring(ctx);
        let Some(panel) = self.panel else { return };
        let pages = panel == Panel::Pages;
        let corner = if pages { Align2::LEFT_BOTTOM } else { Align2::RIGHT_BOTTOM };
        let radius = CornerRadius { nw: if pages { 0 } else { 9 }, ne: if pages { 9 } else { 0 }, sw: 0, se: 0 };
        let shown = Area::new(Id::unique(("panel", panel as u8)))
            .anchor(corner, vec2(0.0, -BAR_HEIGHT))
            .order(Order::Middle)
            .show(ctx, |ui| {
                Frame::new().fill(BAR).corner_radius(radius).inner_margin(18.0).show(ui, |ui| {
                    ui.set_width(if pages { 270.0 } else { 336.0 });
                    let most = rect.height() - BAR_HEIGHT - 80.0;
                    ScrollArea::vertical().max_height(most).min_scrolled_height(most).show(ui, |ui| match panel {
                        Panel::Pages => self.pages_panel(ui),
                        Panel::Maths => self.maths_panel(ui, rect),
                        Panel::Graph => self.graph_panel(ui, rect),
                        Panel::Timer => self.timer_panel(ui),
                        Panel::Board => self.board_panel(ui),
                        Panel::Save => self.save_panel(ui),
                        Panel::Claude => self.claude_panel(ui),
                    });
                });
            });
        ctx.move_to_top(shown.response.layer_id);
    }

    fn ring(&mut self, ctx: &Context) {
        let tools = &mut self.tools;
        if tools.started.is_some() && tools.counting_down && tools.spent() >= tools.total() {
            tools.started = None;
            tools.before = Duration::ZERO;
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(UserAttentionType::Critical));
            self.say("Time's up!");
        }
    }

    fn pages_panel(&mut self, ui: &mut Ui) {
        ui.heading("Pages");
        let active = self.store.board().id.clone();
        for board in self.store.doc().boards.clone() {
            if let Some((_, mut name)) = self.tools.renaming.take_if(|(id, _)| *id == board.id) {
                let response = ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY));
                if response.lost_focus() {
                    self.store.rename_board(&board.id, &name);
                } else {
                    response.request_focus();
                    self.tools.renaming = Some((board.id.clone(), name));
                }
                continue;
            }
            ui.horizontal(|ui| {
                let fill = if board.id == active { Color32::WHITE } else { Color32::TRANSPARENT };
                let open = Button::new(&board.name).fill(fill).truncate().min_size(vec2(210.0, 34.0));
                if ui.add_sized([210.0, 34.0], open).clicked() {
                    self.commit_typing();
                    self.store.open_board(&board.id);
                    self.scroll = 0.0;
                }
                ui.menu_button("…", |ui| {
                    if ui.button("Rename").clicked() {
                        self.tools.renaming = Some((board.id.clone(), board.name.clone()));
                    }
                    if ui.button("Delete").clicked() {
                        self.store.remove_board(&board.id);
                        self.say("Page deleted. Undo brings it back.");
                    }
                });
            });
        }
    }

    fn put(&mut self, rect: Rect, text: String) {
        let view: View = self.view(rect);
        let (row, y) = self.landing(&view);
        let text = tidy_maths(&text);
        let size = 34.0;
        let lowest = y + label_size(&text, size).1;
        let shape = Shape::Label { color: self.ink, x: MARGIN + 20.0, y, text };
        let mark = Mark { id: uid(), row: row.clone(), author: Author::Student, tag: None, size, shape };
        self.store.add_marks(vec![mark]);
        self.make_room(&row, lowest);
    }

    fn maths_panel(&mut self, ui: &mut Ui, rect: Rect) {
        tabs(
            ui,
            &mut self.tools.sheet,
            &[
                (Sheet::Calculator, "Calculator"),
                (Sheet::Units, "Units"),
                (Sheet::Formulas, "Formulas"),
                (Sheet::Random, "Random"),
            ],
        );
        ui.add_space(4.0);
        match self.tools.sheet {
            Sheet::Calculator => self.calculator(ui, rect),
            Sheet::Units => self.units(ui, rect),
            Sheet::Formulas => self.formulas(ui, rect),
            Sheet::Random => self.random(ui),
        }
    }

    fn calculator(&mut self, ui: &mut Ui, rect: Rect) {
        let tools = &mut self.tools;
        let edit = egui::TextEdit::singleline(&mut tools.sum).font(theme::label(22.0)).desired_width(f32::INFINITY);
        let field = ui.add(edit.hint_text("sin(30) + 2^3").margin(vec2(10.0, 8.0)));
        let result = (!tools.sum.trim().is_empty()).then(|| expression::evaluate(&tools.sum, tools.degrees));
        match &result {
            None => big(ui, " "),
            Some(Ok(value)) => big(ui, &format!("= {}", expression::format(*value))),
            Some(Err(error)) => {
                ui.add_sized([ui.available_width(), 38.0], Label::new(error.as_str()));
            }
        }
        for keys in [
            ["7", "8", "9", "÷", "√("],
            ["4", "5", "6", "×", "^"],
            ["1", "2", "3", "−", "("],
            ["0", ".", "π", "+", ")"],
        ] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for key in keys {
                    if ui.add_sized([62.0, 38.0], Button::new(key)).clicked() {
                        tools.sum.push_str(key);
                        field.request_focus();
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut tools.degrees, "Degrees");
            if ui.button("Clear").clicked() {
                tools.sum.clear();
            }
        });
        let value = result.and_then(Result::ok);
        if ui.add_enabled(value.is_some(), Button::new("Write it on the board")).clicked()
            && let Some(value) = value
        {
            self.put(rect, format!("{} = {}", self.tools.sum.trim(), expression::format(value)));
        }
    }

    fn units(&mut self, ui: &mut Ui, rect: Rect) {
        let tools = &mut self.tools;
        let before = tools.kind;
        ComboBox::from_id_salt("kind").width(300.0).show_index(ui, &mut tools.kind, UNITS.len(), |i| UNITS[i].0);
        let units = UNITS[tools.kind].1;
        if tools.kind != before {
            tools.units = [0, 1];
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut tools.amount).desired_width(110.0).margin(vec2(10.0, 7.0)));
            ComboBox::from_id_salt("from")
                .width(140.0)
                .show_index(ui, &mut tools.units[0], units.len(), |i| units[i].name);
        });
        ComboBox::from_id_salt("to").width(140.0).show_index(ui, &mut tools.units[1], units.len(), |i| units[i].name);
        let [from, to] = tools.units.map(|i| &units[i]);
        let text = expression::evaluate(&tools.amount, true).ok().map(|value| {
            let answer = expression::format(convert(value, from, to));
            (format!("= {answer} {}", to.name), format!("{} {} = {answer} {}", tools.amount.trim(), from.name, to.name))
        });
        big(ui, text.as_ref().map_or(" ", |(short, _)| short));
        if ui.add_enabled(text.is_some(), Button::new("Write it on the board")).clicked()
            && let Some((_, line)) = text
        {
            self.put(rect, line);
        }
    }

    fn formulas(&mut self, ui: &mut Ui, rect: Rect) {
        ui.label("Click one to write it on the board.");
        for (group, items) in FORMULAS {
            ui.add_space(4.0);
            ui.heading(*group);
            for (name, formula) in *items {
                let button = Button::new(RichText::new(*formula).font(theme::print(18.0))).fill(Color32::WHITE);
                if ui.add_sized([ui.available_width(), 36.0], button).on_hover_text(*name).clicked() {
                    self.put(rect, (*formula).to_owned());
                }
            }
        }
    }

    fn random(&mut self, ui: &mut Ui) {
        let tools = &mut self.tools;
        ui.horizontal(|ui| {
            ui.label("From");
            ui.add(DragValue::new(&mut tools.range[0]));
            ui.label("to");
            ui.add(DragValue::new(&mut tools.range[1]));
        });
        big(ui, &tools.rolled.map_or(" ".into(), |value| value.to_string()));
        let [low, high] = [tools.range[0].min(tools.range[1]), tools.range[0].max(tools.range[1])];
        if ui.button("Pick a number").clicked() {
            tools.rolled = random(low, high);
        }
    }

    fn graph_panel(&mut self, ui: &mut Ui, rect: Rect) {
        ui.heading("Graph");
        ui.horizontal(|ui| {
            ui.label("y =");
            let edit = egui::TextEdit::singleline(&mut self.tools.curve).font(theme::print(20.0));
            ui.add(edit.desired_width(f32::INFINITY).margin(vec2(10.0, 6.0)));
        });
        ui.horizontal(|ui| {
            ui.label("x from");
            ui.add(DragValue::new(&mut self.tools.span[0]).speed(0.1));
            ui.label("to");
            ui.add(DragValue::new(&mut self.tools.span[1]).speed(0.1));
        });
        if ui.button("Draw it on the board").clicked() {
            let view = self.view(rect);
            let (row, top) = self.landing(&view);
            let [from, to] = self.tools.span;
            match graph::draw(&self.tools.curve, from, to, &row, MARGIN + 30.0, top + 10.0, self.ink) {
                Ok(marks) => {
                    self.store.add_marks(marks);
                    self.make_room(&row, top + graph::HEIGHT + 20.0);
                    self.tools.problem = None;
                }
                Err(error) => self.tools.problem = Some(error),
            }
        }
        if let Some(problem) = &self.tools.problem {
            ui.label(problem);
        }
    }

    fn timer_panel(&mut self, ui: &mut Ui) {
        let tools = &mut self.tools;
        let before = tools.counting_down;
        tabs(ui, &mut tools.counting_down, &[(true, "Timer"), (false, "Stopwatch")]);
        if tools.counting_down != before {
            tools.started = None;
            tools.before = Duration::ZERO;
        }
        ui.label(RichText::new(face(tools.shown())).font(theme::label_bold(58.0)));
        let fresh = tools.started.is_none() && tools.before.is_zero();
        if tools.counting_down && fresh {
            ui.horizontal(|ui| {
                for minutes in [5, 15, 25, 60] {
                    if ui.button(format!("{minutes}")).clicked() {
                        tools.minutes = minutes;
                    }
                }
                ui.add(DragValue::new(&mut tools.minutes).range(1..=600).suffix(" min"));
            });
        }
        ui.horizontal(|ui| {
            if tools.started.is_some() {
                if ui.button("Pause").clicked() {
                    tools.pause();
                }
            } else if ui.button(if fresh { "Start" } else { "Carry on" }).clicked() {
                tools.started = Some(Instant::now());
            }
            if !fresh && ui.button("Reset").clicked() {
                tools.started = None;
                tools.before = Duration::ZERO;
            }
        });
    }

    fn board_panel(&mut self, ui: &mut Ui) {
        ui.heading("Colour");
        ui.horizontal(|ui| {
            for color in COLORS {
                let [r, g, b] = color;
                let (spot, response) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                ui.painter().rect_filled(spot, 2, Color32::from_rgb(r, g, b));
                if self.settings.color == color || response.hovered() {
                    ui.painter().rect_stroke(
                        spot.expand(2.0),
                        3,
                        Stroke::new(2.5, theme::ink(Ink::Blue)),
                        StrokeKind::Outside,
                    );
                }
                if response.clicked() {
                    self.settings.color = color;
                }
            }
            ui.color_edit_button_srgb(&mut self.settings.color).on_hover_text("Any colour");
        });
        ui.heading("Lines");
        let mut backing = self.store.board().backing;
        let before = backing;
        tabs(
            ui,
            &mut backing,
            &[
                (Backing::Plain, "Plain"),
                (Backing::Squared, "Squares"),
                (Backing::Lined, "Lines"),
                (Backing::Dots, "Dots"),
            ],
        );
        if backing != before {
            self.store.set_backing(backing);
        }
        ui.heading("Your own background");
        ui.horizontal(|ui| {
            if ui.button("Choose a picture or video").clicked() {
                self.pick = Some(Pick::Backdrop);
            }
            if self.settings.picture.is_some() && ui.button("Remove").clicked() {
                self.settings.picture = None;
                self.backdrop = None;
            }
        });
        if self.settings.picture.is_some() {
            ui.horizontal(|ui| {
                ui.label("Darken");
                ui.add(Slider::new(&mut self.settings.dim, 0.0..=0.95).show_value(false));
            });
        }
    }

    fn save_panel(&mut self, ui: &mut Ui) {
        ui.heading("Save");
        ui.label("Your boards save by themselves on this computer.");
        for (name, pick) in [
            ("Save this page as a picture", Pick::Picture),
            ("Save a copy to share", Pick::Copy),
            ("Open a copy", Pick::Open),
        ] {
            if ui.add_sized([ui.available_width(), 38.0], Button::new(name)).clicked() {
                self.commit_typing();
                self.pick = Some(pick);
            }
        }
    }

    fn claude_panel(&mut self, ui: &mut Ui) {
        ui.heading("Claude desktop app");
        let connected = *self.tools.connected.get_or_insert_with(crate::link::desktop::connected);
        if self.jobs.desktop_on() {
            ui.label("Claude is watching this board.");
        } else if connected {
            ui.label("Connected. Quit Claude fully, open it again, then tell it: watch my board.");
        } else {
            ui.label("Use your own Claude plan. Claude can then see this board and write on it.");
        }
        let name = if connected { "Disconnect" } else { "Connect" };
        if ui.button(name).clicked() {
            if let Err(error) = crate::link::desktop::connect(!connected) {
                self.say(error);
            }
            self.tools.connected = None;
        }
        ui.add_space(8.0);
        ui.heading("Your own API key");
        if self.key.is_some() {
            ui.label("A key is saved in this computer's password store.");
            if ui.button("Remove key").clicked() {
                match files::forget_key() {
                    Ok(()) => self.key = None,
                    Err(error) => self.say(format!("The key couldn't be removed: {error}")),
                }
            }
        } else {
            ui.label("Answers come straight into the board. Anthropic charges your key for what you use.");
            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut self.tools.key).password(true).hint_text("sk-ant-…");
                ui.add(edit.desired_width(240.0).margin(vec2(10.0, 7.0)));
                if ui.button("Save").clicked() {
                    let key = std::mem::take(&mut self.tools.key).trim().to_owned();
                    if !key.is_empty() {
                        match files::save_key(&key) {
                            Ok(()) => self.key = Some(key),
                            Err(error) => self.say(format!("The key couldn't be saved: {error}")),
                        }
                    }
                }
            });
            ui.hyperlink_to("Get a key", "https://platform.claude.com/settings/keys");
        }
        ui.add_space(8.0);
        ui.label("Model");
        let mut at = MODELS.iter().position(|(id, _)| *id == self.settings.model).unwrap_or(0);
        if ComboBox::from_id_salt("model").width(320.0).show_index(ui, &mut at, MODELS.len(), |i| MODELS[i].1).changed()
        {
            self.settings.model = MODELS[at].0.into();
        }
        ui.label("Your level");
        let edit = egui::TextEdit::singleline(&mut self.settings.level).hint_text("Class 11, JEE");
        ui.add(edit.desired_width(f32::INFINITY).margin(vec2(10.0, 7.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_inside_the_range() {
        assert!((0..200).all(|_| (1..=6).contains(&random(1, 6).unwrap())));
        assert_eq!(random(4, 4), Some(4));
    }

    #[test]
    fn shows_time() {
        assert_eq!(face(Duration::from_secs(65)), "01:05");
        assert_eq!(face(Duration::from_secs(3661)), "1:01:01");
    }
}
