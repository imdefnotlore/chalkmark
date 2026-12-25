use super::canvas::SIZES;
use super::theme::{self, BAR, BAR_ON, TEXT};
use super::{App, BAR_HEIGHT, Panel, Tool};
use crate::board::shapes::Figure;
use crate::board::types::Ink;
use eframe::egui::{self, *};

pub const PENS: [Ink; 7] = [Ink::White, Ink::Yellow, Ink::Orange, Ink::Pink, Ink::Green, Ink::Blue, Ink::Red];
const PEN_NAMES: [(&str, &str); 7] = [
    ("pen-white", "White pen (1)"),
    ("pen-yellow", "Yellow pen (2)"),
    ("pen-orange", "Orange pen (3)"),
    ("pen-pink", "Pink pen (4)"),
    ("pen-green", "Green pen (5)"),
    ("pen-blue", "Blue pen (6)"),
    ("pen-red", "Red pen (7)"),
];
const TOOLS: [(Panel, &str, &str); 6] = [
    (Panel::Maths, "maths", "Maths"),
    (Panel::Graph, "graph", "Graph"),
    (Panel::Timer, "timer", "Timer"),
    (Panel::Board, "board", "Board"),
    (Panel::Save, "save", "Save"),
    (Panel::Claude, "chat", "Claude"),
];

fn hit(ui: &Ui, rect: Rect, name: &str) -> Response {
    let response = ui.interact(rect, Id::unique(("bar", name)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    if response.has_focus() {
        ui.painter().rect_stroke(rect, 2, Stroke::new(2.0, theme::ink(Ink::Blue)), StrokeKind::Inside);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn tab(ui: &Ui, left: f32, width: f32, rect: Rect, nw: u8, ne: u8) -> Rect {
    let tab = Rect::from_min_size(pos2(left, rect.bottom() - BAR_HEIGHT), vec2(width, BAR_HEIGHT));
    ui.painter().rect_filled(tab, CornerRadius { nw, ne, sw: 0, se: 0 }, BAR);
    ui.interact(tab, Id::unique(("tab", left as i32)), Sense::click_and_drag());
    tab
}

struct Walk {
    x: f32,
    tab: Rect,
}

impl Walk {
    fn next(&mut self, width: f32) -> Rect {
        let rect = Rect::from_min_size(pos2(self.x, self.tab.top()), vec2(width, BAR_HEIGHT));
        self.x += width;
        rect
    }
}

impl App {
    pub(super) fn bar(&mut self, ui: &mut Ui, rect: Rect) {
        self.pages_tab(ui, rect);
        self.pens_tab(ui, rect);
        self.tools_tab(ui, rect);
    }

    fn highlight(&self, ui: &Ui, rect: Rect, on: bool, response: &Response) {
        let strength =
            if on { 1.0 } else { ui.ctx().animate_bool_with_time(response.id, response.hovered(), 0.08) * 0.5 };
        ui.painter().rect_filled(rect.shrink2(vec2(2.0, 6.0)), 2, BAR_ON.gamma_multiply(strength));
    }

    fn pages_tab(&mut self, ui: &Ui, rect: Rect) {
        let tab = tab(ui, rect.left(), 214.0, rect, 0, 9);
        let mut walk = Walk { x: tab.left() + 8.0, tab };
        let boards = &self.store.doc().boards;
        let count = boards.len();
        let at = boards.iter().position(|board| board.id == self.store.board().id).unwrap_or(0);
        let near = |by: isize| at.checked_add_signed(by).and_then(|i| boards.get(i)).map(|board| board.id.clone());
        let (before, after) = (near(-1), near(1));

        let plus = walk.next(44.0);
        let response = hit(ui, plus, "New page");
        self.highlight(ui, plus, false, &response);
        let stroke = Stroke::new(3.2, TEXT);
        ui.painter().hline(Rangef::new(plus.center().x - 9.0, plus.center().x + 9.0), plus.center().y, stroke);
        ui.painter().vline(plus.center().x, Rangef::new(plus.center().y - 9.0, plus.center().y + 9.0), stroke);
        if response.on_hover_text("New page").clicked() {
            self.store.add_board();
            self.scroll = 0.0;
        }
        for (target, side, name) in [(before, -1.0, "Previous page"), (after, 1.0, "Next page")] {
            if side > 0.0 {
                let middle = walk.next(54.0).center() + vec2(0.0, 1.0);
                let text = format!("{} / {count}", at + 1);
                ui.painter().text(middle, Align2::CENTER_CENTER, text, theme::label_bold(19.0), TEXT);
            }
            let spot = walk.next(28.0);
            let c = spot.center();
            let color = if target.is_some() { TEXT } else { Color32::from_rgb(0xa9, 0xb2, 0xc1) };
            let points = vec![c + vec2(-6.0 * side, -9.0), c + vec2(7.0 * side, 0.0), c + vec2(-6.0 * side, 9.0)];
            ui.painter().add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
            if hit(ui, spot, name).on_hover_text(name).clicked()
                && let Some(id) = target
            {
                self.commit_typing();
                self.store.open_board(&id);
                self.scroll = 0.0;
            }
        }
        let all = walk.next(46.0);
        self.panel_button(ui, all, Panel::Pages, "pages", "All pages");
    }

    fn panel_button(&mut self, ui: &Ui, rect: Rect, panel: Panel, icon: &str, name: &str) {
        let response = hit(ui, rect, name);
        self.highlight(ui, rect, self.panel == Some(panel), &response);
        self.icons.centered(ui.painter(), icon, rect, 1.0);
        if response.on_hover_text(name).clicked() {
            self.panel = if self.panel == Some(panel) { None } else { Some(panel) };
        }
    }

    fn pens_tab(&mut self, ui: &Ui, rect: Rect) {
        let width = 600.0;
        let left = (214.0 + rect.width() - 336.0 - width) / 2.0;
        let tab = tab(ui, left, width, rect, 9, 9);
        let mut walk = Walk { x: left + 10.0, tab };
        for (name, text, able) in
            [("undo", "Undo (Ctrl+Z)", self.store.can_undo()), ("redo", "Redo (Ctrl+Y)", self.store.can_redo())]
        {
            let spot = walk.next(40.0);
            let response = hit(ui, spot, name);
            self.highlight(ui, spot, false, &response);
            self.icons.centered(ui.painter(), name, spot, if able { 1.0 } else { 0.3 });
            if response.on_hover_text(text).clicked() {
                if name == "undo" { self.store.undo() } else { self.store.redo() }
            }
        }
        walk.x += 6.0;
        for (ink, (name, text)) in PENS.into_iter().zip(PEN_NAMES) {
            let spot = walk.next(32.0);
            let response = hit(ui, spot, name);
            let on = self.tool != Tool::Eraser && self.ink == ink;
            let lift = ui.ctx().animate_bool_with_time(response.id.with("lift"), on, 0.12) * 18.0;
            let nudge = ui.ctx().animate_bool_with_time(response.id.with("nudge"), response.hovered(), 0.08) * 4.0;
            let painter = ui.painter().with_clip_rect(rect);
            self.icons.standing(&painter, name, spot.center().x, tab.top() + 4.0 - lift.max(nudge));
            if response.on_hover_text(text).clicked() {
                self.ink = ink;
                if self.tool == Tool::Eraser {
                    self.tool = Tool::Pen;
                }
                if let Some(typing) = &mut self.typing {
                    typing.recolor(ink);
                }
            }
        }
        walk.x += 8.0;
        for (i, (size, name)) in SIZES.into_iter().zip(["Thin", "Medium", "Thick"]).enumerate() {
            let spot = walk.next(28.0);
            let response = hit(ui, spot, name);
            self.highlight(ui, spot, self.size == i, &response);
            let c = spot.center();
            let line = [[c.x - 6.0, c.y + 6.0, 0.55], [c.x + 6.0, c.y - 6.0, 0.55]];
            ui.painter().add(super::ink::stroke(&line, size, 1.0, TEXT));
            if response.on_hover_text(name).clicked() {
                self.size = i;
            }
        }
        walk.x += 6.0;
        let line = Tool::Figure(Figure::Line);
        for (tool, icon, text) in [
            (Tool::Pen, "", "Pen (P)"),
            (Tool::Eraser, "eraser", "Rubber (E)"),
            (Tool::Text, "text", "Type (T)"),
            (line, "line", "Straight line (L)"),
        ] {
            let spot = walk.next(34.0);
            let response = hit(ui, spot, text);
            self.highlight(ui, spot, self.tool == tool, &response);
            if icon.is_empty() {
                let c = spot.center();
                let squiggle = [[-10.0, 5.0], [-5.0, -6.0], [0.0, 4.0], [5.0, -5.0], [10.0, 3.0]];
                let points: Vec<_> = squiggle.iter().map(|[x, y]| [c.x + x, c.y + y, 0.6]).collect();
                ui.painter().add(super::ink::stroke(&points, 3.4, 1.0, TEXT));
            } else {
                self.icons.centered(ui.painter(), icon, spot, 1.0);
            }
            if response.on_hover_text(text).clicked() {
                self.tool = tool;
            }
        }
        let spot = walk.next(36.0);
        let response = hit(ui, spot, "Shapes");
        self.highlight(ui, spot, matches!(self.tool, Tool::Figure(kind) if kind != Figure::Line), &response);
        self.icons.centered(ui.painter(), "shapes", spot, 1.0);
        let response = response.on_hover_text("Shapes");
        Popup::menu(&response).show(|ui| {
            ui.set_min_width(110.0);
            for (kind, name) in [(Figure::Arrow, "Arrow"), (Figure::Rect, "Box"), (Figure::Ellipse, "Circle")] {
                if ui.button(name).clicked() {
                    self.tool = Tool::Figure(kind);
                }
            }
        });
    }

    fn tools_tab(&mut self, ui: &Ui, rect: Rect) {
        let width = 336.0;
        let tab = tab(ui, rect.right() - width, width, rect, 9, 0);
        let mut walk = Walk { x: tab.left() + 6.0, tab };
        for (panel, icon, name) in TOOLS {
            let spot = walk.next(54.0);
            let response = hit(ui, spot, name);
            self.highlight(ui, spot, self.panel == Some(panel), &response);
            let (top, bottom) = spot.split_top_bottom_at_y(spot.top() + 38.0);
            self.icons.centered(ui.painter(), icon, top.translate(vec2(0.0, 2.0)), 1.0);
            let at = bottom.center() - vec2(0.0, 1.0);
            ui.painter().text(at, Align2::CENTER_CENTER, name, theme::label_bold(12.0), TEXT);
            if response.clicked() {
                self.panel = if self.panel == Some(panel) { None } else { Some(panel) };
            }
        }
    }
}
