use super::types::Point;
use std::f32::consts::PI;

const STEP: f32 = 7.0;
const PRESSURE: f32 = 0.55;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Line,
    Arrow,
    Rect,
    Ellipse,
}

pub fn polyline(corners: &[[f32; 2]]) -> Vec<Point> {
    let mut out = Vec::new();
    for pair in corners.windows(2) {
        let ([x1, y1], [x2, y2]) = (pair[0], pair[1]);
        let count = ((x2 - x1).hypot(y2 - y1) / STEP).ceil().max(2.0) as usize;
        out.extend((0..=count).map(|i| {
            let t = i as f32 / count as f32;
            [x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, PRESSURE]
        }));
    }
    out
}

pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32, overshoot: f32) -> Vec<Point> {
    let count = ((rx + ry) * PI / STEP).ceil().max(24.0) as usize;
    (0..=count)
        .map(|i| {
            let t = i as f32 / count as f32;
            let drift = if overshoot > 0.0 { 1.0 + 0.05 * t } else { 1.0 };
            let angle = -PI * 0.6 + (PI * 2.0 + overshoot) * t;
            [cx + angle.cos() * rx * drift, cy + angle.sin() * ry * drift, PRESSURE]
        })
        .collect()
}

pub fn arrow(x1: f32, y1: f32, x2: f32, y2: f32) -> Vec<Vec<Point>> {
    let angle = (y2 - y1).atan2(x2 - x1);
    let head = ((x2 - x1).hypot(y2 - y1) * 0.4).min(24.0);
    let wing = |side: f32| [x2 - (angle + side * 0.5).cos() * head, y2 - (angle + side * 0.5).sin() * head];
    vec![polyline(&[[x1, y1], [x2, y2]]), polyline(&[wing(1.0), [x2, y2], wing(-1.0)])]
}

pub fn rect(x1: f32, y1: f32, x2: f32, y2: f32) -> Vec<Point> {
    polyline(&[[x1, y1], [x2, y1], [x2, y2], [x1, y2], [x1, y1]])
}

pub fn figure(kind: Figure, [x1, y1]: [f32; 2], [mut x2, mut y2]: [f32; 2], constrain: bool) -> Vec<Vec<Point>> {
    if constrain {
        let (w, h) = (x2 - x1, y2 - y1);
        if matches!(kind, Figure::Line | Figure::Arrow) {
            let step = PI / 12.0;
            let angle = (h.atan2(w) / step).round() * step;
            let length = w.hypot(h);
            (x2, y2) = (x1 + angle.cos() * length, y1 + angle.sin() * length);
        } else {
            let side = w.abs().max(h.abs());
            (x2, y2) = (x1 + side.copysign(w), y1 + side.copysign(h));
        }
    }
    match kind {
        Figure::Line => vec![polyline(&[[x1, y1], [x2, y2]])],
        Figure::Arrow => arrow(x1, y1, x2, y2),
        Figure::Rect => vec![rect(x1, y1, x2, y2)],
        Figure::Ellipse => {
            vec![ellipse((x1 + x2) / 2.0, (y1 + y2) / 2.0, (x2 - x1).abs() / 2.0, (y2 - y1).abs() / 2.0, 0.0)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constrains_to_squares_and_even_angles() {
        let square = &figure(Figure::Rect, [0.0, 0.0], [30.0, -10.0], true)[0];
        assert!(square.iter().any(|p| p[0] == 30.0 && p[1] == -30.0));
        let line = &figure(Figure::Line, [0.0, 0.0], [100.0, 4.0], true)[0];
        assert!(line.last().unwrap()[1].abs() < 0.01);
    }
}
