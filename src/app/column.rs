use super::jobs::Paper;
use super::theme::{self, button, ink, quiet_edit, write};
use super::{App, Pick, Side, View};
use crate::board::layout::Row;
use crate::board::types::*;
use crate::claude::desk::Job;
use anthropic::types::beta::messages::BetaMessageParam;
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    Student,
    Claude,
    Note,
}

#[derive(Default)]
pub struct Chat {
    pub lines: Vec<(Speaker, String)>,
    pub input: String,
    pub papers: Vec<Paper>,
    pub sent: Option<(String, Vec<Paper>)>,
    pub history: Vec<BetaMessageParam>,
}

impl Chat {
    pub fn add(&mut self, speaker: Speaker, text: String) {
        self.lines.push((speaker, text));
    }

    pub fn stream(&mut self, words: &str) {
        match self.lines.last_mut() {
            Some((Speaker::Claude, text)) => text.push_str(words),
            _ => self.lines.push((Speaker::Claude, words.trim_start().to_owned())),
        }
    }
}

pub struct Asking {
    id: String,
    reading: bool,
    text: String,
    fresh: bool,
}

struct Pen<'a> {
    painter: &'a Painter,
    left: f32,
    width: f32,
    y: f32,
    size: f32,
}

impl Pen<'_> {
    fn text(&mut self, text: &str, color: Color32) {
        let at = pos2(self.left, self.y);
        self.y = write(self.painter, at, text, theme::hand(self.size), color, self.width).bottom() - self.size * 0.2;
    }

    fn led(&mut self, lead: &str, text: &str, color: Color32, rest: Color32) {
        let mut job = text::LayoutJob::default();
        job.wrap.max_width = self.width;
        job.append(lead, 0.0, TextFormat::simple(theme::hand_bold(self.size), color));
        job.append(text, 6.0, TextFormat::simple(theme::hand(self.size), rest));
        let galley = self.painter.layout_job(job);
        let tall = galley.size().y;
        self.painter.galley(pos2(self.left, self.y), galley, rest);
        self.y += tall - self.size * 0.2;
    }
}

fn verdict_words(marking: &Marking) -> (&'static str, Ink) {
    match marking.verdict {
        Verdict::Correct => ("Correct!", Ink::Green),
        Verdict::Partly => ("Nearly", Ink::Orange),
        Verdict::Wrong => ("Not yet", Ink::Red),
        Verdict::Unreadable => ("Can't read this", Ink::Orange),
        Verdict::Blank => ("Nothing here yet", Ink::White),
    }
}

impl App {
    pub(super) fn column(&mut self, ui: &mut Ui, rect: Rect, view: &View) {
        let left = view.split + 28.0 * view.unit;
        let area = Rect::from_min_max(pos2(left, 0.0), pos2(rect.right() - 24.0, view.bottom - 12.0));
        self.heading(ui, area, view);
        let body = Rect::from_min_max(pos2(left, 70.0), area.max);
        match self.side {
            Side::Marking => self.marking(ui, body, view),
            Side::Chat => self.chatting(ui, body, view),
        }
    }

    fn heading(&mut self, ui: &mut Ui, area: Rect, view: &View) {
        let size = 27.0 * view.unit;
        let font = theme::hand_bold(size);
        let questions = &self.store.board().questions;
        let right =
            questions.iter().filter(|q| q.marking.as_ref().is_some_and(|m| m.verdict == Verdict::Correct)).count();
        let score = format!("{right} / {}", questions.len());
        let scored = !questions.is_empty();
        let mut x = area.left();
        for (side, name) in [(Side::Marking, "Marking"), (Side::Chat, "Claude")] {
            let on = self.side == side;
            let galley = ui.painter().layout_no_wrap(name.into(), font.clone(), Color32::PLACEHOLDER);
            let spot = Rect::from_min_size(pos2(x, 44.0 - size), vec2(galley.size().x, size * 1.5));
            let response =
                ui.interact(spot, Id::unique(("side", name)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
            let color = if on || response.hovered() { Color32::WHITE } else { Color32::from_gray(135) };
            super::canvas::line_at(ui.painter(), pos2(x, 44.0), name, font.clone(), color);
            if on {
                let line = [[x, 54.0, 0.5], [x + spot.width() * 0.5, 55.5, 0.6], [x + spot.width(), 53.5, 0.45]];
                ui.painter().add(super::ink::stroke(&line, 2.4, 1.0, color));
            }
            if response.clicked() {
                self.side = side;
            }
            x += spot.width() + 12.0;
            if side == Side::Marking && scored {
                x += super::canvas::line_at(ui.painter(), pos2(x, 44.0), &score, font.clone(), ink(Ink::Green)) + 12.0;
            }
            x += 14.0;
        }
        if let Some(text) = self.tools.clock(ui.ctx()) {
            let at = pos2(area.right(), 44.0 - size * 0.35);
            ui.painter().text(at, Align2::RIGHT_CENTER, text, theme::label_bold(20.0), ink(Ink::Yellow));
        }
    }

    fn marking(&mut self, ui: &mut Ui, area: Rect, view: &View) {
        let rows = self.rows();
        let clip = area.expand2(vec2(8.0, 0.0));
        let old = ui.clip_rect();
        ui.set_clip_rect(clip);
        let mut y = f32::MIN;
        for row in rows.iter().filter(|row| row.is_question) {
            let top = (view.at(0.0, row.top + 10.0).y).max(y);
            if top > area.bottom() + 40.0 {
                break;
            }
            y = self.entry(ui, area, row, top, view) + 26.0;
        }
        ui.set_clip_rect(old);
        self.reach = (y - view.origin.y) / view.scale - 300.0;
        if rows.len() == 1 {
            write(
                ui.painter(),
                area.min,
                "Ticks, notes and hints show up here.",
                theme::hand(21.0 * view.unit),
                theme::QUIET,
                area.width(),
            );
        }
    }

    fn entry(&mut self, ui: &mut Ui, area: Rect, row: &Row, top: f32, view: &View) -> f32 {
        let board = self.store.board().clone();
        let Some(question) = board.question(&row.id) else { return top };
        let painter = ui.painter().clone();
        let mut pen = Pen { painter: &painter, left: area.left(), width: area.width(), y: top, size: 27.0 * view.unit };
        let busy = self.jobs.busy(Some(&row.id));
        let number = format!("{}.", row.index + 1);
        let work = board.has_work(&row.id);
        match &question.marking {
            Some(marking) => {
                let (words, color) = verdict_words(marking);
                let color = ink(color);
                let words = RichWords { number: &number, words };
                words.show(&mut pen, color);
                pen.size = 21.0 * view.unit;
                if !marking.note.is_empty() {
                    pen.text(&marking.note, Color32::WHITE);
                }
                if !marking.reading.is_empty() && marking.verdict != Verdict::Correct {
                    pen.led("I read:", &marking.reading, theme::QUIET, theme::QUIET);
                }
                if marking.stale {
                    pen.text("You've changed your working since.", ink(Ink::Yellow));
                }
            }
            None => {
                RichWords { number: &number, words: "" }.show(&mut pen, theme::QUIET);
                pen.size = 21.0 * view.unit;
            }
        }
        for reply in &question.replies {
            pen.y += 4.0;
            if !reply.asked.is_empty() {
                pen.text(&reply.asked, ink(Ink::Yellow));
            }
            let blue = ink(Ink::Blue);
            match reply.kind {
                ReplyKind::Hint => pen.led("Hint:", &reply.text, blue, Color32::WHITE),
                _ => pen.text(&reply.text, Color32::WHITE),
            }
        }
        let y = pen.y + 10.0;
        if busy {
            let dots = ".".repeat(1 + (ui.input(|i| i.time) * 2.5) as usize % 3);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            let line = write(
                &painter,
                pos2(area.left(), y),
                &format!("Looking at your board{dots}"),
                theme::hand(21.0 * view.unit),
                theme::QUIET,
                area.width(),
            );
            if button(ui, pos2(area.left(), line.bottom() + 4.0), "Stop", false, ("stop", &row.id)).clicked() {
                self.stop(Some(&row.id));
            }
            return line.bottom() + 38.0;
        }
        let y = self.entry_buttons(ui, area, row, question, work, y);
        self.asking_box(ui, area, row, y, view)
    }

    fn entry_buttons(&mut self, ui: &mut Ui, area: Rect, row: &Row, question: &Question, work: bool, y: f32) -> f32 {
        let marked = question.marking.as_ref();
        let right = marked.is_some_and(|m| m.verdict == Verdict::Correct && !m.stale);
        let mut items: Vec<(&str, bool)> = Vec::new();
        if work {
            items.push((if marked.is_some() { "Mark again" } else { "Mark it" }, !right));
        }
        if !right {
            items.extend([("Hint", false), ("Show me", false)]);
        }
        items.push(("Ask", false));
        if marked.is_some_and(|m| !m.reading.is_empty() && m.by == MarkedBy::Teacher && m.verdict != Verdict::Correct) {
            items.push(("Misread?", false));
        }
        let mut at = pos2(area.left(), y);
        for (name, main) in items {
            let wide =
                ui.painter().layout_no_wrap(name.into(), theme::label_bold(16.0), Color32::WHITE).size().x + 24.0;
            if at.x + wide > area.right() {
                at = pos2(area.left(), at.y + 40.0);
            }
            let clicked = button(ui, at, name, main, (name, &row.id)).clicked();
            at.x += wide + 6.0;
            if !clicked {
                continue;
            }
            match name {
                "Hint" => self.ask(&row.id, Job::Teach(ReplyKind::Hint), String::new(), None),
                "Show me" => self.ask(&row.id, Job::Teach(ReplyKind::Explain), String::new(), None),
                "Ask" | "Misread?" => {
                    let reading = name != "Ask";
                    let text = marked.filter(|_| reading).map(|m| m.reading.clone()).unwrap_or_default();
                    let same = self.asking.take_if(|a| a.id == row.id && a.reading == reading).is_some();
                    if !same {
                        self.asking = Some(Asking { id: row.id.clone(), reading, text, fresh: true });
                    }
                }
                _ => self.ask(&row.id, Job::Check, String::new(), None),
            }
        }
        at.y + 34.0
    }

    fn asking_box(&mut self, ui: &mut Ui, area: Rect, row: &Row, y: f32, view: &View) -> f32 {
        let Some(mut asking) = self.asking.take_if(|asking| asking.id == row.id) else { return y };
        let font = theme::hand(21.0 * view.unit);
        let width = area.width() - 24.0;
        let text = if asking.text.is_empty() { " ".into() } else { asking.text.clone() };
        let tall = ui.painter().layout(text, font.clone(), Color32::WHITE, width).size().y;
        let spot = Rect::from_min_size(pos2(area.left(), y + 8.0), vec2(area.width(), tall + 14.0));
        ui.painter().rect_filled(spot, 0, theme::BUTTON);
        let (done, stop) = ui.input(|i| (i.key_pressed(Key::Enter) && !i.modifiers.shift, i.key_pressed(Key::Escape)));
        let hint = if asking.reading { "What you really wrote" } else { "Ask about this question" };
        let edit = quiet_edit(&mut asking.text, font.clone(), Color32::WHITE)
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .hint_text(RichText::new(hint).font(font).color(theme::QUIET))
            .desired_width(width);
        let response = ui.put(Rect::from_min_size(spot.min + vec2(12.0, 7.0), vec2(width, tall)), edit);
        if std::mem::take(&mut asking.fresh) {
            response.request_focus();
        }
        let text = asking.text.trim().to_owned();
        if done && response.has_focus() && !text.is_empty() {
            if asking.reading {
                self.ask(&row.id, Job::Check, String::new(), Some(text));
            } else {
                self.ask(&row.id, Job::Teach(ReplyKind::Answer), text, None);
            }
        } else if !stop {
            self.asking = Some(asking);
        }
        spot.bottom()
    }

    fn chatting(&mut self, ui: &mut Ui, area: Rect, view: &View) {
        let font = theme::hand(21.0 * view.unit);
        let busy = self.jobs.busy(None);
        let text_width = area.width() - 24.0;
        let shown = if self.chat.input.is_empty() { " ".into() } else { self.chat.input.clone() };
        let tall =
            ui.painter().layout(shown, font.clone(), Color32::WHITE, text_width).size().y.min(area.height() * 0.4);
        let chips = if self.chat.papers.is_empty() { 0.0 } else { 34.0 * self.chat.papers.len() as f32 };
        let box_top = area.bottom() - tall - 72.0 - chips;
        let spot = Rect::from_min_max(pos2(area.left(), box_top), area.max);
        let lines = Rect::from_min_max(area.min, pos2(area.right(), box_top - 12.0));
        self.chat_lines(ui, lines, &font, busy);

        ui.painter().rect_filled(spot, 0, theme::BUTTON);
        let mut y = spot.top() + 8.0;
        let mut gone = None;
        for (i, paper) in self.chat.papers.iter().enumerate() {
            let chip = Rect::from_min_size(pos2(spot.left() + 8.0, y), vec2(spot.width() - 16.0, 30.0));
            ui.painter().rect_filled(chip, 0, theme::BUTTON_ON);
            let galley = ui.painter().layout_job({
                let mut job =
                    text::LayoutJob::simple_singleline(paper.name.clone(), theme::label(15.0), Color32::WHITE);
                job.wrap = text::TextWrapping::truncate_at_width(chip.width() - 48.0);
                job
            });
            ui.painter().galley(chip.min + vec2(10.0, 6.0), galley, Color32::WHITE);
            let cross = Rect::from_min_max(pos2(chip.right() - 30.0, chip.top()), chip.max);
            let response = ui.interact(cross, Id::unique(("drop paper", i)), Sense::click()).on_hover_text("Remove");
            let c = cross.center();
            let stroke = Stroke::new(2.0, if response.hovered() { Color32::WHITE } else { theme::QUIET });
            ui.painter().line_segment([c - vec2(5.0, 5.0), c + vec2(5.0, 5.0)], stroke);
            ui.painter().line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], stroke);
            if response.clicked() {
                gone = Some(i);
            }
            y += 34.0;
        }
        if let Some(i) = gone {
            self.chat.papers.remove(i);
        }
        let done = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
        let edit = quiet_edit(&mut self.chat.input, font.clone(), Color32::WHITE)
            .id(Id::unique("chat input"))
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .hint_text(RichText::new("Tell or ask Claude").font(font).color(theme::QUIET))
            .desired_width(text_width);
        let field = Rect::from_min_size(pos2(spot.left() + 12.0, y), vec2(text_width, tall));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(field).id_salt("chat field"));
        inner.set_clip_rect(field.expand(4.0));
        let response = ScrollArea::vertical().max_height(tall).show(&mut inner, |ui| ui.add(edit)).inner;
        let mut send = done && response.has_focus();
        let base = area.bottom() - 42.0;
        let clip = Rect::from_min_size(pos2(spot.left() + 8.0, base), vec2(38.0, 34.0));
        if self.chat_button(ui, clip, "clip", "Add a question paper", false) {
            self.pick = Some(Pick::Paper);
        }
        let go = Rect::from_min_size(pos2(spot.right() - 52.0, base), vec2(44.0, 34.0));
        if busy {
            if button(ui, pos2(spot.right() - 64.0, base), "Stop", false, "stop chat").clicked() {
                self.stop(None);
                self.chat.sent = None;
            }
        } else {
            send |= self.chat_button(ui, go, "send", "Send", true);
        }
        if !self.chat.lines.is_empty()
            && !busy
            && button(ui, pos2(clip.right() + 6.0, base), "New chat", false, "new chat").clicked()
        {
            self.chat.lines.clear();
            self.chat.history.clear();
        }
        if send {
            self.send_chat();
        }
    }

    fn chat_button(&self, ui: &Ui, rect: Rect, icon: &str, name: &str, main: bool) -> bool {
        let response =
            ui.interact(rect, Id::unique(("chat", icon)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        let fill = if main || response.hovered() { Color32::WHITE } else { theme::BAR };
        ui.painter().rect_filled(rect, 0, fill);
        self.icons.centered(ui.painter(), icon, rect, 1.0);
        response.on_hover_text(name).clicked()
    }

    fn chat_lines(&mut self, ui: &mut Ui, area: Rect, font: &FontId, busy: bool) {
        if self.chat.lines.is_empty() {
            let mut y = write(
                ui.painter(),
                area.min,
                "Ask for questions, get help, or add a question paper and I'll write it on the board.",
                font.clone(),
                theme::QUIET,
                area.width(),
            )
            .bottom()
                + 12.0;
            for (name, text) in [
                ("Give me 5 questions", "Give me 5 questions on "),
                ("What should I practise?", "Look at how I did on this board. What should I practise next?"),
            ] {
                if button(ui, pos2(area.left(), y), name, false, name).clicked() {
                    self.chat.input = text.into();
                    ui.memory_mut(|m| m.request_focus(Id::unique("chat input")));
                }
                y += 40.0;
            }
            if button(ui, pos2(area.left(), y), "Add a question paper", false, "starter paper").clicked() {
                self.pick = Some(Pick::Paper);
            }
            return;
        }
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area).id_salt("chat lines"));
        inner.set_clip_rect(area);
        ScrollArea::vertical().stick_to_bottom(true).auto_shrink(false).show(&mut inner, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            for (speaker, text) in &self.chat.lines {
                let color = match speaker {
                    Speaker::Student => ink(Ink::Yellow),
                    Speaker::Claude => Color32::WHITE,
                    Speaker::Note => ink(Ink::Green),
                };
                ui.add(
                    Label::new(RichText::new(text.trim_end()).font(font.clone()).color(color)).wrap().selectable(true),
                );
            }
            if busy {
                let dots = ".".repeat(1 + (ui.input(|i| i.time) * 2.5) as usize % 3);
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                ui.label(RichText::new(dots).font(font.clone()).color(theme::QUIET));
            }
        });
    }
}

struct RichWords<'a> {
    number: &'a str,
    words: &'a str,
}

impl RichWords<'_> {
    fn show(&self, pen: &mut Pen<'_>, color: Color32) {
        let text = format!("{}  {}", self.number, self.words);
        let at = pos2(pen.left, pen.y);
        pen.y = write(pen.painter, at, &text, theme::hand_bold(pen.size), color, pen.width).bottom() - pen.size * 0.25;
    }
}
