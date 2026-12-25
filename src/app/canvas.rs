use super::theme::{self, ink, quiet_edit};
use super::{App, Drawn, Pick, Tool, View};
use crate::board::erase::label_size;
use crate::board::layout::{HEADER_TOP, LINE_HEIGHT, MARGIN, Row, SCRATCH, WIDTH, row_at};
use crate::board::shapes::figure;
use crate::board::store::uid;
use crate::board::types::{Author, Backing, Ink, Mark, MarkedBy, Marking, Point, Shape, Verdict};
use crate::tools::tidy::{split_questions, tidy_maths};
use eframe::egui::{self, *};
use std::sync::Arc;

pub const SIZES: [f32; 3] = [3.0, 5.0, 9.0];
const RUBBERS: [f32; 3] = [14.0, 28.0, 52.0];
const LETTERS: [f32; 3] = [28.0, 36.0, 50.0];
const PLAIN_FORCE: f32 = 0.55;

pub enum Drag {
    Ink { row: String, top: f32, points: Vec<Point> },
    Erase { last: [f32; 2], changed: bool },
    Figure { row: String, top: f32, from: [f32; 2], to: [f32; 2] },
    Text,
}

pub struct Typing {
    row: String,
    x: f32,
    y: f32,
    size: f32,
    color: Ink,
    old: Option<Arc<Mark>>,
    text: String,
    fresh: bool,
}

impl Typing {
    pub fn recolor(&mut self, color: Ink) {
        self.color = color;
        self.fresh = true;
    }
}

fn baseline(painter: &Painter, font: FontId) -> f32 {
    let galley = painter.layout_no_wrap("x".into(), font, Color32::WHITE);
    galley.rows.first().and_then(|row| row.glyphs.first()).map_or(0.0, |glyph| glyph.pos.y)
}

pub fn line_at(painter: &Painter, at: Pos2, text: &str, font: FontId, color: Color32) -> f32 {
    let galley = painter.layout_no_wrap(text.to_owned(), font, color);
    let base = galley.rows.first().and_then(|row| row.glyphs.first()).map_or(0.0, |glyph| glyph.pos.y);
    let width = galley.size().x;
    painter.galley(at - vec2(0.0, base), galley, color);
    width
}

fn pattern(painter: &Painter, rect: Rect, view: &View, backing: Backing) {
    let color = Color32::from_white_alpha(20);
    let step = 40.0 * view.scale;
    let top = view.origin.y.rem_euclid(step);
    let across = || (0..=(rect.width() / step) as usize).map(|i| i as f32 * step);
    let down = || (0..=(rect.height() / step) as usize).map(|i| top + i as f32 * step);
    match backing {
        Backing::Plain => {}
        Backing::Dots => {
            across().for_each(|x| {
                down().for_each(|y| {
                    painter.circle_filled(pos2(x, y), 1.4, Color32::from_white_alpha(48));
                })
            });
        }
        Backing::Lined | Backing::Squared => {
            down().for_each(|y| {
                painter.hline(rect.x_range(), y, Stroke::new(1.0, color));
            });
            if backing == Backing::Squared {
                across().for_each(|x| {
                    painter.vline(x, rect.y_range(), Stroke::new(1.0, color));
                });
            }
        }
    }
}

fn samples(ui: &Ui) -> Vec<(Pos2, f32)> {
    ui.input(|i| {
        let touches: Vec<_> = i
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Touch { pos, force, phase: TouchPhase::Start | TouchPhase::Move, .. } => {
                    Some((*pos, force.filter(|f| *f > 0.0).unwrap_or(PLAIN_FORCE)))
                }
                _ => None,
            })
            .collect();
        if !touches.is_empty() {
            return touches;
        }
        let moved = i.events.iter().filter_map(|event| match event {
            Event::PointerMoved(pos) => Some((*pos, PLAIN_FORCE)),
            _ => None,
        });
        moved.collect()
    })
}

impl App {
    pub(super) fn canvas(&mut self, ui: &mut Ui, rect: Rect, view: &View) {
        let area = Rect::from_min_max(rect.min, pos2(view.split, view.bottom));
        let board = self.store.board().clone();
        pattern(&ui.painter().with_clip_rect(rect), rect, view, board.backing);
        let rows = self.rows();
        let painter = ui.painter().with_clip_rect(area);
        let response = ui.interact(area, Id::unique("canvas"), Sense::drag());
        self.draw(ui, &response, &rows, view);
        let rows = self.rows();
        for row in rows.iter() {
            let top = view.at(0.0, row.top).y;
            if top > view.bottom || top + row.height * view.scale < -200.0 {
                continue;
            }
            self.marks(&painter, row, view);
            if row.is_question {
                self.question(ui, &painter, row, view);
            } else {
                self.add_row(ui, row, view);
            }
        }
        self.preview(&painter, view);
        self.typing_box(ui, &rows, view, area);
        self.title(ui, view, area);
        for dot in super::ink::dashes(pos2(view.split, 84.0), pos2(view.split, view.bottom - 34.0), 9.0) {
            ui.painter().circle_filled(dot, 1.3, ink(Ink::Orange));
        }
        self.cursor(ui, &response, view);
    }

    fn title(&mut self, ui: &mut Ui, view: &View, area: Rect) {
        let y = 44.0 - self.scroll * view.scale;
        if y < -30.0 {
            return;
        }
        let x = (MARGIN - 10.0) * view.scale;
        let size = 27.0 * view.unit;
        let color = ink(Ink::Pink);
        if let Some(mut name) = self.renaming.take() {
            let spot = Rect::from_min_size(pos2(x, y - size * 1.1), vec2(520.0, size * 1.6));
            let edit = egui::TextEdit::singleline(&mut name).font(theme::hand_bold(size)).text_color(color);
            let response = ui.put(spot, edit.frame(Frame::NONE).background_color(Color32::TRANSPARENT));
            if response.lost_focus() {
                self.store.rename_board(&self.store.board().id.clone(), &name);
            } else {
                response.request_focus();
                self.renaming = Some(name);
            }
            return;
        }
        let name = self.store.board().name.clone();
        let painter = ui.painter().with_clip_rect(area);
        let width = line_at(&painter, pos2(x, y), &name, theme::hand_bold(size), color);
        let line = super::ink::stroke(
            &[[x, y + 10.0, 0.5], [x + width * 0.5, y + 12.0, 0.6], [x + width + 6.0, y + 9.0, 0.45]],
            2.6,
            1.0,
            color,
        );
        painter.add(line);
        let spot = Rect::from_min_size(pos2(x, y - size), vec2(width, size * 1.5));
        let response = ui.interact(spot, Id::unique("title"), Sense::click()).on_hover_text("Rename this board");
        if response.on_hover_cursor(CursorIcon::Text).clicked() {
            self.renaming = Some(name);
        }
    }

    fn question(&mut self, ui: &mut Ui, painter: &Painter, row: &Row, view: &View) {
        let scale = view.scale;
        let font = theme::print(29.0 * scale);
        let left = MARGIN - 10.0;
        let hovered = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|pos| pos.x < view.split && (row.top..row.top + row.height).contains(&view.board(pos)[1]));
        if let Some((_, mut text)) = self.editing.take_if(|(id, _)| *id == row.id) {
            let spot = Rect::from_min_max(
                view.at(left, row.top + 14.0),
                view.at(WIDTH - MARGIN + 10.0, row.top + row.header.max(74.0) - 2.0),
            );
            painter.rect_stroke(spot, 0, Stroke::new(2.0, ink(Ink::Yellow)), StrokeKind::Inside);
            let done = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
            let edit = quiet_edit(&mut text, font, Color32::WHITE)
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
            let top = view.at(0.0, row.top + 51.0).y - baseline(painter, theme::print(29.0 * scale));
            let field = Rect::from_min_max(pos2(view.at(MARGIN + 50.0, 0.0).x, top), spot.max - vec2(14.0, 0.0));
            let response = ui.put(field, edit.desired_width(f32::INFINITY));
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                return;
            }
            if done || response.lost_focus() {
                let text = tidy_maths(text.trim());
                if !text.is_empty() {
                    self.store.edit_question(&row.id, text);
                }
            } else {
                response.request_focus();
                self.editing = Some((row.id.clone(), text));
            }
            return;
        }
        let mut widest = 0f32;
        for (i, line) in row.lines.iter().enumerate() {
            let y = row.top + 51.0 + i as f32 * LINE_HEIGHT;
            if i == 0 {
                line_at(
                    painter,
                    view.at(MARGIN + 6.0, y),
                    &format!("{}.", row.index + 1),
                    font.clone(),
                    Color32::WHITE,
                );
            }
            widest = widest.max(line_at(painter, view.at(MARGIN + 50.0, y), line, font.clone(), Color32::WHITE));
        }
        let right = (view.at(MARGIN + 74.0, 0.0).x + widest).min(view.at(WIDTH - MARGIN + 10.0, 0.0).x);
        let frame = Rect::from_min_max(
            view.at(left, row.top + 14.0),
            pos2(right, view.at(0.0, row.top + HEADER_TOP + row.lines.len() as f32 * LINE_HEIGHT - 2.0).y),
        );
        painter.rect_stroke(frame, 0, Stroke::new(1.8, Color32::WHITE), StrokeKind::Inside);
        self.question_menu(ui, painter, row, frame, hovered, view);
        self.resize(ui, painter, row, hovered, view);
    }

    fn question_menu(&mut self, ui: &mut Ui, painter: &Painter, row: &Row, frame: Rect, hovered: bool, view: &View) {
        let x = (frame.right() + 6.0).min(view.split - 34.0);
        let spot = Rect::from_min_size(pos2(x, frame.top()), vec2(28.0, frame.height().min(44.0)));
        let response = ui.interact(spot, Id::unique(("menu", &row.id)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Question options"));
        if hovered || response.has_focus() || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response)) {
            for i in -1..=1 {
                let color = if response.hovered() { Color32::WHITE } else { theme::QUIET };
                painter.circle_filled(spot.center() + vec2(0.0, i as f32 * 7.0), 2.2, color);
            }
        }
        let id = row.id.clone();
        let last = self.store.board().questions.len().saturating_sub(1);
        Popup::menu(&response).show(|ui| {
            ui.set_min_width(190.0);
            if ui.button("Edit question").clicked() {
                self.editing = self.store.board().question(&id).map(|q| (id.clone(), q.text.clone()));
            }
            for (verdict, text) in [(Verdict::Correct, "I got it right"), (Verdict::Wrong, "I got it wrong")] {
                if ui.button(text).clicked() {
                    self.mark_myself(row, verdict);
                }
            }
            if ui.add_enabled(row.index > 0, Button::new("Move up")).clicked() {
                self.store.move_question(&id, -1);
            }
            if ui.add_enabled(row.index < last, Button::new("Move down")).clicked() {
                self.store.move_question(&id, 1);
            }
            if ui.button("Rub out all working").clicked() {
                self.store.clear_row(&id);
            }
            if ui.button("Delete question").clicked() {
                self.store.remove_question(&id);
                self.say("Question deleted. Undo brings it back.");
            }
        });
    }

    fn mark_myself(&mut self, row: &Row, verdict: Verdict) {
        let marking =
            Marking { verdict, reading: String::new(), note: String::new(), by: MarkedBy::Student, stale: false };
        let board = self.store.board().id.clone();
        let marks = crate::claude::drawings::verdict_marks(verdict, row);
        self.store.set_marking(&board, &row.id, Some(marking), marks);
    }

    fn resize(&mut self, ui: &mut Ui, painter: &Painter, row: &Row, hovered: bool, view: &View) {
        let middle = view.at(WIDTH / 2.0, row.top + row.height - 6.0);
        let spot = Rect::from_center_size(middle, vec2(70.0, 14.0));
        let response = ui.interact(spot, Id::unique(("resize", &row.id)), Sense::drag());
        let response = response.on_hover_cursor(CursorIcon::ResizeVertical).on_hover_text("Drag for more room");
        if hovered || response.dragged() {
            let color = if response.hovered() || response.dragged() { Color32::WHITE } else { Color32::from_gray(90) };
            painter.rect_filled(Rect::from_center_size(middle, vec2(46.0, 4.0)), 2, color);
        }
        if response.dragged()
            && let Some(question) = self.store.board().question(&row.id)
        {
            let height = question.height + response.drag_delta().y / view.scale;
            self.store.resize_question(&row.id, height, response.drag_started());
        }
    }

    fn add_row(&mut self, ui: &mut Ui, row: &Row, view: &View) {
        let scale = view.scale;
        let number = format!("{}.", self.store.board().questions.len() + 1);
        let font = theme::print(29.0 * scale);
        let paper = 44.0;
        let left = view.at(MARGIN - 10.0, row.top + 14.0);
        let width = 860.0 * scale;
        let inner = width - 60.0 * scale - 14.0;
        let lines = {
            let text = if self.adding.is_empty() { " ".into() } else { self.adding.clone() };
            ui.painter().layout(text, font.clone(), Color32::WHITE, inner).size().y
        };
        let spot = Rect::from_min_size(left, vec2(width, (lines + 22.0 * scale).max(52.0 * scale)));
        let painter = ui.painter().clone();
        painter.rect_filled(spot, 0, Color32::from_black_alpha(90));
        let id = Id::unique("add question");
        let focused = ui.memory(|m| m.has_focus(id));
        let line = if focused { ink(Ink::Yellow) } else { Color32::from_gray(120) };
        painter.rect_stroke(spot, 0, Stroke::new(1.8, line), StrokeKind::Inside);
        let y = row.top + 51.0;
        line_at(&painter, view.at(MARGIN + 6.0, y), &number, font.clone(), Color32::from_gray(150));
        let done = focused && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
        let text_top = view.at(0.0, y).y - baseline(&painter, font.clone());
        let edit = quiet_edit(&mut self.adding, font.clone(), Color32::WHITE)
            .id(id)
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .hint_text(RichText::new("Write a question").font(font).color(Color32::from_gray(150)))
            .desired_width(inner);
        ui.put(Rect::from_min_size(pos2(view.at(MARGIN + 50.0, 0.0).x, text_top), vec2(inner, lines)), edit);
        if done {
            let added = split_questions(&self.adding);
            self.adding.clear();
            self.store.add_questions(added);
        }
        let button = Rect::from_min_size(pos2(spot.right() + 8.0, spot.top()), vec2(paper, 52.0 * scale));
        let response =
            ui.interact(button, Id::unique("add paper"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Add a question paper"));
        painter.rect_filled(button, 0, if response.hovered() { Color32::WHITE } else { theme::BAR });
        self.icons.centered(&painter, "paper", button, 1.0);
        if response.on_hover_text("Add a question paper").clicked() {
            self.pick = Some(Pick::Paper);
        }
        let board = self.store.board();
        if board.questions.is_empty() && board.marks.is_empty() && self.drag.is_none() {
            let words = [
                "Write a question above, or add a photo or PDF of a question paper.",
                "Work it out underneath with the pens, then press Mark it on the right.",
            ];
            for (i, text) in words.into_iter().enumerate() {
                let at = view.at(MARGIN, row.top + 140.0 + i as f32 * 44.0);
                line_at(&painter, at, text, theme::hand(26.0 * scale), theme::QUIET);
            }
        }
    }

    fn marks(&mut self, painter: &Painter, row: &Row, view: &View) {
        let origin = view.at(0.0, row.top).to_vec2();
        let board = self.store.board().clone();
        if self.drawn.len() > board.marks.len() * 2 + 200 {
            self.drawn.clear();
        }
        let hidden = self.typing.as_ref().and_then(|typing| typing.old.clone());
        for mark in board.marks.iter().filter(|mark| mark.row == row.id) {
            match &mark.shape {
                Shape::Stroke { color, points } => {
                    let make = || {
                        let mut mesh = super::ink::stroke(points, mark.size, view.scale, ink(*color));
                        mesh.translate(origin);
                        Drawn { mark: mark.clone(), scale: view.scale, origin, mesh: Arc::new(mesh) }
                    };
                    let drawn = self.drawn.entry(Arc::as_ptr(mark) as usize).or_insert_with(make);
                    if drawn.scale != view.scale || !Arc::ptr_eq(&drawn.mark, mark) {
                        *drawn = make();
                    } else if drawn.origin != origin {
                        Arc::make_mut(&mut drawn.mesh).translate(origin - drawn.origin);
                        drawn.origin = origin;
                    }
                    painter.add(egui::Shape::Mesh(drawn.mesh.clone()));
                }
                Shape::Label { color, x, y, text } if hidden.as_ref().is_none_or(|old| old.id != mark.id) => {
                    for (i, line) in text.lines().enumerate() {
                        let base = row.top + y + mark.size * (0.95 + 1.3 * i as f32);
                        line_at(painter, view.at(*x, base), line, theme::hand(mark.size * view.scale), ink(*color));
                    }
                }
                _ => {}
            }
        }
    }

    fn draw(&mut self, ui: &Ui, response: &Response, rows: &[Row], view: &View) {
        if response.drag_started()
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.panel = None;
            self.commit_typing();
            let at = view.board(ui.input(|i| i.pointer.press_origin()).unwrap_or(pos));
            let row = row_at(rows, at[1]);
            let (id, top) = (row.id.clone(), row.top);
            self.drag = Some(match self.tool {
                Tool::Pen => Drag::Ink { row: id, top, points: vec![[at[0], at[1] - top, PLAIN_FORCE]] },
                Tool::Eraser => Drag::Erase { last: at, changed: false },
                Tool::Figure(_) => Drag::Figure { row: id, top, from: [at[0], at[1] - top], to: [at[0], at[1] - top] },
                Tool::Text => Drag::Text,
            });
        }
        let Some(mut drag) = self.drag.take() else { return };
        match &mut drag {
            Drag::Ink { top, points, .. } => {
                for (pos, force) in samples(ui) {
                    let [x, y] = view.board(pos);
                    let last = points[points.len() - 1];
                    let next = [
                        last[0] + (x - last[0]) * 0.72,
                        last[1] + (y - *top - last[1]) * 0.72,
                        last[2] * 0.7 + force * 0.3,
                    ];
                    if (next[0] - last[0]).hypot(next[1] - last[1]) * view.scale > 0.8 {
                        points.push(next);
                    }
                }
            }
            Drag::Erase { last, changed } => {
                let path: Vec<[f32; 2]> =
                    std::iter::once(*last).chain(samples(ui).into_iter().map(|(pos, _)| view.board(pos))).collect();
                let radius = RUBBERS[self.size];
                let paths: Vec<_> = rows
                    .iter()
                    .filter(|row| path.iter().any(|p| p[1] + 400.0 > row.top && p[1] - 400.0 < row.top + row.height))
                    .map(|row| (row.id.clone(), path.iter().map(|p| [p[0], p[1] - row.top]).collect()))
                    .collect();
                *changed |= self.store.erase(&paths, radius, !*changed);
                *last = path[path.len() - 1];
            }
            Drag::Figure { top, to, .. } => {
                if let Some(pos) = response.interact_pointer_pos() {
                    let [x, y] = view.board(pos);
                    *to = [x, y - *top];
                }
            }
            Drag::Text => {}
        }
        if !response.drag_stopped() {
            if response.dragged() {
                self.drag = Some(drag);
            }
            return;
        }
        match drag {
            Drag::Ink { row, points, .. } => {
                let shape = Shape::Stroke { color: self.ink, points };
                self.add_drawing(&row, vec![shape]);
            }
            Drag::Figure { row, from, to, .. } => {
                let far = (to[0] - from[0]).hypot(to[1] - from[1]) > 6.0;
                if let (Tool::Figure(kind), true) = (self.tool, far) {
                    let paths = figure(kind, from, to, ui.input(|i| i.modifiers.shift));
                    let shapes = paths.into_iter().map(|points| Shape::Stroke { color: self.ink, points });
                    self.add_drawing(&row, shapes.collect());
                }
            }
            Drag::Text => {
                if let Some(pos) = response.interact_pointer_pos() {
                    self.start_typing(rows, view.board(pos));
                }
            }
            Drag::Erase { .. } => {}
        }
    }

    fn add_drawing(&mut self, row: &str, shapes: Vec<Shape>) {
        let size = SIZES[self.size];
        let lowest = shapes.iter().filter_map(|shape| match shape {
            Shape::Stroke { points, .. } => points.iter().map(|p| p[1]).reduce(f32::max),
            _ => None,
        });
        let lowest = lowest.fold(0.0, f32::max);
        let mark = |shape| Mark { id: uid(), row: row.to_owned(), author: Author::Student, tag: None, size, shape };
        self.store.add_marks(shapes.into_iter().map(mark).collect());
        self.make_room(row, lowest);
    }

    pub(super) fn make_room(&mut self, id: &str, lowest: f32) {
        let rows = self.rows();
        let Some(row) = rows.iter().find(|row| row.id == id && row.is_question) else { return };
        let short = lowest + 50.0 - row.height;
        if short > 0.0
            && let Some(question) = self.store.board().question(id)
        {
            self.store.resize_question(id, question.height + short.max(120.0), false);
        }
    }

    fn preview(&self, painter: &Painter, view: &View) {
        let size = SIZES[self.size];
        let add = |points: &[Point], top: f32| {
            let mut mesh = super::ink::stroke(points, size, view.scale, ink(self.ink));
            mesh.translate(view.at(0.0, top).to_vec2());
            painter.add(mesh);
        };
        match (&self.drag, self.tool) {
            (Some(Drag::Ink { top, points, .. }), _) => add(points, *top),
            (Some(Drag::Figure { top, from, to, .. }), Tool::Figure(kind)) => {
                let shift = painter.ctx().input(|i| i.modifiers.shift);
                figure(kind, *from, *to, shift).iter().for_each(|points| add(points, *top));
            }
            _ => {}
        }
    }

    fn start_typing(&mut self, rows: &[Row], at: [f32; 2]) {
        let row = row_at(rows, at[1]);
        let y = at[1] - row.top;
        let hit = self.store.board().marks.iter().rev().find(|mark| match &mark.shape {
            Shape::Label { x, y: top, text, .. } if mark.row == row.id => {
                let (wide, tall) = label_size(text, mark.size);
                (*x..x + wide).contains(&at[0]) && (*top..top + tall).contains(&y)
            }
            _ => false,
        });
        self.typing = Some(match hit.cloned() {
            Some(old) => {
                let Shape::Label { color, x, y, text } = old.shape.clone() else { return };
                Typing { row: row.id.clone(), x, y, size: old.size, color, old: Some(old), text, fresh: true }
            }
            None => {
                let size = LETTERS[self.size];
                let color = self.ink;
                let y = y - size * 0.7;
                Typing { row: row.id.clone(), x: at[0], y, size, color, old: None, text: String::new(), fresh: true }
            }
        });
    }

    pub(super) fn commit_typing(&mut self) {
        let Some(typing) = self.typing.take() else { return };
        let text = tidy_maths(typing.text.trim_end());
        let shape = Shape::Label { color: typing.color, x: typing.x, y: typing.y, text: text.clone() };
        match typing.old {
            Some(old) if text.trim().is_empty() => self.store.replace_mark(&old.id, None),
            Some(old) => {
                let mark = Mark { shape, ..old.as_ref().clone() };
                if mark != *old {
                    self.store.replace_mark(&old.id, Some(mark));
                }
            }
            None if text.trim().is_empty() => {}
            None => {
                let lowest = typing.y + label_size(&text, typing.size).1;
                let mark = Mark {
                    id: uid(),
                    row: typing.row.clone(),
                    author: Author::Student,
                    tag: None,
                    size: typing.size,
                    shape,
                };
                self.store.add_marks(vec![mark]);
                self.make_room(&typing.row, lowest);
            }
        }
    }

    fn typing_box(&mut self, ui: &mut Ui, rows: &[Row], view: &View, area: Rect) {
        let Some(typing) = &mut self.typing else { return };
        let Some(row) = rows.iter().find(|row| row.id == typing.row) else {
            self.typing = None;
            return;
        };
        let font = theme::hand(typing.size * view.scale);
        let at = view.at(typing.x, row.top + typing.y);
        let color = ink(typing.color);
        let size = {
            let text = if typing.text.is_empty() { " " } else { &typing.text };
            ui.painter().layout_no_wrap(text.to_owned(), font.clone(), color).size()
        };
        let spot = Rect::from_min_size(at, vec2(size.x + 40.0, size.y));
        let outline = spot.expand2(vec2(6.0, 2.0));
        ui.painter().with_clip_rect(area).rect_stroke(
            outline,
            0,
            Stroke::new(1.2, Color32::from_gray(120)),
            StrokeKind::Inside,
        );
        let (done, stop) = ui.input(|i| (i.key_pressed(Key::Enter) && !i.modifiers.shift, i.key_pressed(Key::Escape)));
        let edit = quiet_edit(&mut typing.text, font, color)
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .desired_width(spot.width());
        let response = ui.put(spot, edit);
        if std::mem::take(&mut typing.fresh) {
            response.request_focus();
        } else if stop {
            self.typing = None;
        } else if done {
            self.commit_typing();
        }
    }

    fn cursor(&self, ui: &Ui, response: &Response, view: &View) {
        let Some(pos) = response.hover_pos().or(self.drag.as_ref().and(response.interact_pointer_pos())) else {
            return;
        };
        let painter = ui.painter();
        match self.tool {
            Tool::Text => ui.ctx().set_cursor_icon(CursorIcon::Text),
            Tool::Figure(_) => ui.ctx().set_cursor_icon(CursorIcon::Crosshair),
            Tool::Eraser => {
                ui.ctx().set_cursor_icon(CursorIcon::None);
                painter.circle_stroke(pos, RUBBERS[self.size] * view.scale, Stroke::new(1.5, Color32::WHITE));
            }
            Tool::Pen => {
                ui.ctx().set_cursor_icon(CursorIcon::None);
                painter.circle_filled(pos, (SIZES[self.size] * view.scale / 2.0).max(1.8), ink(self.ink));
                painter.circle_stroke(pos, 7.0, Stroke::new(1.0, Color32::from_white_alpha(110)));
            }
        }
    }

    pub(super) fn landing(&mut self, view: &View) -> (String, f32) {
        let rows = self.rows();
        let row = row_at(&rows, view.board(pos2(0.0, view.bottom * 0.45))[1]);
        let used = self.store.board().marks.iter().filter(|mark| mark.row == row.id).map(|mark| match &mark.shape {
            Shape::Stroke { points, .. } | Shape::Wipe { points } => points.iter().map(|p| p[1]).fold(0.0, f32::max),
            Shape::Label { y, text, .. } => y + label_size(text, mark.size).1,
        });
        let start = if row.id == SCRATCH { row.header + 10.0 } else { row.header + 16.0 };
        (row.id.clone(), used.fold(start, |low, bottom| low.max(bottom + 14.0)))
    }
}
