use crate::board::layout::{Row, WIDTH};
use crate::board::shapes::{arrow, ellipse, polyline, rect};
use crate::board::store::uid;
use crate::board::types::*;
use serde::Deserialize;

const SIZE: f32 = 4.5;
const MAX_DRAWINGS: usize = 60;

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Spot {
    x: f32,
    y: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "shape", rename_all = "lowercase")]
pub enum Drawing {
    Circle { x1: f32, y1: f32, x2: f32, y2: f32, color: Ink },
    Rect { x1: f32, y1: f32, x2: f32, y2: f32, color: Ink },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, color: Ink },
    Arrow { x1: f32, y1: f32, x2: f32, y2: f32, color: Ink },
    Curve { points: Vec<Spot>, color: Ink },
    Text { x: f32, y: f32, size: f32, text: String, color: Ink },
}

pub fn drawing_marks(drawings: &[Drawing], row: &str, height: f32, scale: f32, tag: Tag) -> Vec<Mark> {
    let x = |value: f32| (value / scale).clamp(0.0, WIDTH);
    let y = |value: f32| (value / scale).clamp(0.0, height);
    let mark =
        |size, shape| Mark { id: uid(), row: row.to_owned(), author: Author::Teacher, tag: Some(tag), size, shape };
    let mut out = Vec::new();
    for drawing in drawings.iter().take(MAX_DRAWINGS) {
        let (color, paths) = match drawing {
            Drawing::Text { x: left, y: top, size, text, color } => {
                if !text.trim().is_empty() {
                    let shape = Shape::Label { color: *color, x: x(*left), y: y(*top), text: text.clone() };
                    out.push(mark((size / scale).clamp(18.0, 48.0), shape));
                }
                continue;
            }
            Drawing::Curve { points, color } => {
                (color, vec![polyline(&points.iter().map(|p| [x(p.x), y(p.y)]).collect::<Vec<_>>())])
            }
            Drawing::Line { x1, y1, x2, y2, color } => (color, vec![polyline(&[[x(*x1), y(*y1)], [x(*x2), y(*y2)]])]),
            Drawing::Arrow { x1, y1, x2, y2, color } => (color, arrow(x(*x1), y(*y1), x(*x2), y(*y2))),
            Drawing::Rect { x1, y1, x2, y2, color } => (color, vec![rect(x(*x1), y(*y1), x(*x2), y(*y2))]),
            Drawing::Circle { x1, y1, x2, y2, color } => {
                let (x1, y1, x2, y2) = (x(*x1), y(*y1), x(*x2), y(*y2));
                let (rx, ry) = (((x2 - x1).abs() / 2.0).max(8.0), ((y2 - y1).abs() / 2.0).max(8.0));
                (color, vec![ellipse((x1 + x2) / 2.0, (y1 + y2) / 2.0, rx, ry, 0.5)])
            }
        };
        let strokes = paths.into_iter().filter(|points| points.len() > 1);
        out.extend(strokes.map(|points| mark(SIZE, Shape::Stroke { color: *color, points })));
    }
    out.retain(Mark::is_valid);
    out
}

pub fn verdict_marks(verdict: Verdict, row: &Row) -> Vec<Mark> {
    let (x, y) = (WIDTH - 82.0, row.header + 22.0);
    let paths: (Ink, Vec<Vec<[f32; 2]>>) = match verdict {
        Verdict::Correct => (Ink::Green, vec![vec![[x, y + 24.0], [x + 13.0, y + 40.0], [x + 42.0, y]]]),
        Verdict::Wrong => {
            let down = vec![[x + 4.0, y + 4.0], [x + 36.0, y + 38.0]];
            (Ink::Red, vec![down, vec![[x + 36.0, y + 3.0], [x + 4.0, y + 39.0]]])
        }
        Verdict::Partly => {
            let wave = vec![
                [x, y + 26.0],
                [x + 9.0, y + 16.0],
                [x + 20.0, y + 24.0],
                [x + 31.0, y + 26.0],
                [x + 42.0, y + 14.0],
            ];
            (Ink::Orange, vec![wave])
        }
        Verdict::Unreadable | Verdict::Blank => return Vec::new(),
    };
    let mark = |path: Vec<[f32; 2]>| Mark {
        id: uid(),
        row: row.id.clone(),
        author: Author::Teacher,
        tag: Some(Tag::Check),
        size: 7.0,
        shape: Shape::Stroke { color: paths.0, points: polyline(&path) },
    };
    paths.1.into_iter().map(mark).collect()
}
