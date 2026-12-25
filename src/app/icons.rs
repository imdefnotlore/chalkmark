use eframe::egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use std::collections::HashMap;

macro_rules! pictures {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../assets/icons/", $name, ".png")) as &[u8])),*]
    };
}

const ALL: &[(&str, &[u8])] = pictures![
    "pen-white",
    "pen-yellow",
    "pen-orange",
    "pen-pink",
    "pen-green",
    "pen-blue",
    "pen-red",
    "eraser",
    "chat",
    "paper",
    "clip",
    "text",
    "shapes",
    "undo",
    "redo",
    "line",
    "send",
    "pages",
    "maths",
    "graph",
    "timer",
    "board",
    "save",
];

#[derive(Default)]
pub struct Icons {
    density: f32,
    textures: HashMap<&'static str, TextureHandle>,
}

fn height(name: &str) -> f32 {
    match name {
        "eraser" => 40.0,
        "paper" | "clip" | "send" => 24.0,
        _ if name.starts_with("pen") => 74.0,
        _ => 28.0,
    }
}

impl Icons {
    pub fn prepare(&mut self, ctx: &Context) {
        let density = ctx.pixels_per_point();
        if density == self.density {
            return;
        }
        self.density = density;
        for (name, raw) in ALL {
            let Ok(picture) = image::load_from_memory(raw) else { continue };
            let tall = (height(name) * density).round() as u32;
            let wide = (picture.width() * tall).div_ceil(picture.height());
            let picture = picture.resize_exact(wide, tall, image::imageops::FilterType::Lanczos3).to_rgba8();
            let image = ColorImage::from_rgba_unmultiplied([wide as usize, tall as usize], picture.as_raw());
            self.textures.insert(name, ctx.load_texture(*name, image, TextureOptions::LINEAR));
        }
    }

    fn size(&self, name: &str) -> Vec2 {
        self.textures.get(name).map_or(vec2(1.0, 1.0), |texture| texture.resolution_vec2() / self.density)
    }

    pub fn centered(&self, painter: &Painter, name: &str, rect: Rect, strength: f32) {
        self.paint(painter, name, Rect::from_center_size(rect.center(), self.size(name)), strength);
    }

    pub fn standing(&self, painter: &Painter, name: &str, x: f32, top: f32) {
        let size = self.size(name);
        self.paint(painter, name, Rect::from_min_size(pos2(x - size.x / 2.0, top), size), 1.0);
    }

    fn paint(&self, painter: &Painter, name: &str, rect: Rect, strength: f32) {
        if let Some(texture) = self.textures.get(name) {
            let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture.id(), rect, all, Color32::WHITE.gamma_multiply(strength));
        }
    }
}
