use crate::board::types::Ink;
use crate::picture::{HIND, HIND_BOLD, KALAM, KALAM_BOLD, STIX};
use eframe::egui::{self, *};
use std::sync::Arc;

pub const BAR: Color32 = Color32::from_rgb(0xe6, 0xea, 0xf0);
pub const BAR_ON: Color32 = Color32::from_rgb(0xc9, 0xd2, 0xe0);
pub const TEXT: Color32 = Color32::from_rgb(0x1d, 0x24, 0x30);
pub const BUTTON: Color32 = Color32::from_rgb(0x23, 0x27, 0x2d);
pub const BUTTON_ON: Color32 = Color32::from_rgb(0x3a, 0x40, 0x49);
pub const QUIET: Color32 = Color32::from_rgb(0xa6, 0xad, 0xb8);
pub const BOARD: Color32 = Color32::from_rgb(0x08, 0x09, 0x0a);

pub fn ink(ink: Ink) -> Color32 {
    Color32::from_hex(crate::picture::hex(ink)).unwrap_or(Color32::WHITE)
}

fn named(name: &str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(name.into()))
}

pub fn hand(size: f32) -> FontId {
    named("hand", size)
}

pub fn hand_bold(size: f32) -> FontId {
    named("hand-bold", size)
}

pub fn print(size: f32) -> FontId {
    named("print", size)
}

pub fn label(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn label_bold(size: f32) -> FontId {
    named("label-bold", size)
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let own = [("kalam", KALAM), ("kalam-bold", KALAM_BOLD), ("stix", STIX), ("hind", HIND), ("hind-bold", HIND_BOLD)];
    for (name, data) in own {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let spare = fonts.families[&FontFamily::Proportional].clone();
    let family = |first: &str| {
        let own = [first, "stix", "hind", "kalam"].map(str::to_owned);
        own.into_iter().chain(spare.iter().cloned()).collect::<Vec<_>>()
    };
    let families = [
        (FontFamily::Name("hand".into()), "kalam"),
        (FontFamily::Name("hand-bold".into()), "kalam-bold"),
        (FontFamily::Name("print".into()), "stix"),
        (FontFamily::Name("label-bold".into()), "hind-bold"),
        (FontFamily::Proportional, "hind"),
    ];
    for (name, first) in families {
        fonts.families.insert(name, family(first));
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Light);
    ctx.all_styles_mut(style);
}

fn style(style: &mut Style) {
    let mut visuals = Visuals::light();
    let square = CornerRadius::same(2);
    visuals.override_text_color = Some(TEXT);
    visuals.window_fill = BAR;
    visuals.panel_fill = BAR;
    visuals.window_stroke = Stroke::NONE;
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.text_edit_bg_color = Some(Color32::WHITE);
    visuals.selection.bg_fill = Color32::from_rgb(0xb4, 0xc7, 0xff);
    visuals.selection.stroke = Stroke::new(1.5, Color32::from_rgb(0x2f, 0x5b, 0xe0));
    visuals.slider_trailing_fill = true;
    let widgets = &mut visuals.widgets;
    for (state, fill) in [
        (&mut widgets.inactive, Color32::WHITE),
        (&mut widgets.hovered, Color32::from_rgb(0xf3, 0xf6, 0xfb)),
        (&mut widgets.active, BAR_ON),
        (&mut widgets.open, BAR_ON),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.corner_radius = square;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke = Stroke::new(1.5, TEXT);
        state.expansion = 0.0;
    }
    style.visuals = visuals;
    style.text_styles = [
        (TextStyle::Small, label(13.0)),
        (TextStyle::Body, label(16.0)),
        (TextStyle::Button, label(16.0)),
        (TextStyle::Heading, label_bold(19.0)),
        (TextStyle::Monospace, label(16.0)),
    ]
    .into();
    style.spacing.button_padding = vec2(12.0, 5.0);
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.interact_size.y = 32.0;
    style.interaction.selectable_labels = false;
}

pub fn write(painter: &Painter, at: Pos2, text: &str, font: FontId, color: Color32, width: f32) -> Rect {
    let galley = painter.layout(text.to_owned(), font, color, width);
    let rect = Rect::from_min_size(at, galley.size());
    painter.galley(at, galley, color);
    rect
}

pub fn button(ui: &mut Ui, at: Pos2, text: &str, main: bool, id: impl std::hash::Hash + std::fmt::Debug) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), label_bold(16.0), Color32::PLACEHOLDER);
    let rect = Rect::from_min_size(at, vec2(galley.size().x + 24.0, 34.0));
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let hot = response.hovered() || response.has_focus();
    let (fill, color) = match (main, hot) {
        (true, false) => (Color32::WHITE, BOARD),
        (true, true) => (BAR, BOARD),
        (false, false) => (BUTTON, Color32::WHITE),
        (false, true) => (BUTTON_ON, Color32::WHITE),
    };
    ui.painter().rect_filled(rect, 0, fill);
    if response.has_focus() {
        ui.painter().rect_stroke(rect, 0, Stroke::new(2.0, ink(Ink::Blue)), StrokeKind::Outside);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0 + vec2(0.0, 1.0), galley, color);
    response
}

pub fn quiet_edit<'a>(text: &'a mut String, font: FontId, color: Color32) -> egui::TextEdit<'a> {
    egui::TextEdit::multiline(text)
        .font(font)
        .text_color(color)
        .background_color(Color32::TRANSPARENT)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .desired_rows(1)
}
