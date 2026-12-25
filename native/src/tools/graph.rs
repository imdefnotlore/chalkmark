use super::expression::{compile, format};
use super::tidy::tidy_maths;
use crate::board::shapes::polyline;
use crate::board::store::uid;
use crate::board::types::{Author, Ink, Mark, Shape};

pub const WIDTH: f32 = 520.0;
pub const HEIGHT: f32 = 360.0;
const SAMPLES: usize = 400;

pub fn nice_step(span: f64, target: f64) -> f64 {
    let raw = span / target;
    let unit = 10f64.powf(raw.log10().floor());
    let factor = raw / unit;
    let nice = if factor < 1.5 {
        1.0
    } else if factor < 3.5 {
        2.0
    } else if factor < 7.5 {
        5.0
    } else {
        10.0
    };
    nice * unit
}

pub fn vertical_range(points: &[(f64, f64)]) -> (f64, f64) {
    let mut values: Vec<f64> = points.iter().map(|p| p.1).filter(|y| y.is_finite()).collect();
    if values.is_empty() {
        return (-1.0, 1.0);
    }
    values.sort_by(f64::total_cmp);
    let at = |t: f64| values[((values.len() - 1) as f64 * t).round() as usize];
    let (mut low, mut high) = (at(0.0), at(1.0));
    let inner = at(0.95) - at(0.05);
    if high - low > inner * 8.0 && inner > 0.0 {
        (low, high) = (at(0.05), at(0.95));
    }
    (low, high) = (low.min(0.0), high.max(0.0));
    if high - low < 1e-9 {
        return (-1.0, 1.0);
    }
    let pad = (high - low) * 0.08;
    (low - pad, high + pad)
}

fn ticks(from: f64, to: f64, count: f64) -> impl Iterator<Item = f64> {
    let step = nice_step(to - from, count);
    let last = ((to + 1e-9) / step).floor() as i64;
    ((from / step).ceil() as i64..=last).filter(|k| *k != 0).map(move |k| k as f64 * step)
}

pub fn draw(
    expression: &str,
    from: f64,
    to: f64,
    row: &str,
    left: f32,
    top: f32,
    color: Ink,
) -> Result<Vec<Mark>, String> {
    let curve = compile(expression, false)?;
    let span = to - from;
    if !span.is_finite() || span < 1e-6 {
        return Err("The graph has to end after it starts".into());
    }
    let points: Vec<(f64, f64)> = (0..=SAMPLES)
        .map(|i| {
            let x = from + span * i as f64 / SAMPLES as f64;
            (x, curve.at(x))
        })
        .collect();
    let (low, high) = vertical_range(&points);
    let px = |x: f64| left + ((x - from) / span) as f32 * WIDTH;
    let py = |y: f64| top + HEIGHT - ((y - low) / (high - low)) as f32 * HEIGHT;
    let mark = |size: f32, shape: Shape| Mark {
        id: uid(),
        row: row.to_owned(),
        author: Author::Student,
        tag: None,
        size,
        shape,
    };
    let line = |a: [f32; 2], b: [f32; 2]| mark(3.0, Shape::Stroke { color: Ink::White, points: polyline(&[a, b]) });
    let label = |text: String, x: f32, y: f32, size: f32, color: Ink| mark(size, Shape::Label { color, x, y, text });
    let axis_x = px(0.0).clamp(left, left + WIDTH);
    let axis_y = py(0.0).clamp(top, top + HEIGHT);
    let mut marks = vec![line([left, axis_y], [left + WIDTH, axis_y]), line([axis_x, top + HEIGHT], [axis_x, top])];
    for value in ticks(from, to, 8.0) {
        let x = px(value);
        let text = format(value);
        marks.push(line([x, axis_y - 5.0], [x, axis_y + 5.0]));
        marks.push(label(text.clone(), x - text.chars().count() as f32 * 5.0, axis_y + 6.0, 18.0, Ink::White));
    }
    for value in ticks(low, high, 6.0) {
        let y = py(value);
        marks.push(line([axis_x - 5.0, y], [axis_x + 5.0, y]));
        marks.push(label(format(value), axis_x + 10.0, y - 13.0, 18.0, Ink::White));
    }
    let mut run = Vec::new();
    let mut flush = |run: &mut Vec<[f32; 3]>| {
        let points = std::mem::take(run);
        if points.len() > 1 {
            marks.push(mark(5.0, Shape::Stroke { color, points }));
        }
    };
    let mut last = None;
    for &(x, y) in &points {
        let inside = y.is_finite() && y >= low && y <= high;
        let jump = last.is_some_and(|last: f64| (y - last).abs() > (high - low) * 0.6);
        if !inside || jump {
            flush(&mut run);
        }
        if inside {
            run.push([px(x), py(y), 0.55]);
        }
        last = Some(y);
    }
    flush(&mut run);
    marks.push(label(format!("y = {}", tidy_maths(expression)), left + WIDTH + 24.0, top, 28.0, color));
    Ok(marks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_round_steps() {
        assert_eq!((nice_step(10.0, 8.0), nice_step(100.0, 8.0)), (1.0, 10.0));
    }

    #[test]
    fn trims_and_breaks_at_an_asymptote() {
        let marks = draw("1/x", -5.0, 5.0, "r", 0.0, 0.0, Ink::Yellow).unwrap();
        let curves = marks.iter().filter(|m| m.size == 5.0).count();
        assert_eq!(curves, 2);
        assert!(marks.iter().all(Mark::is_valid));
    }

    #[test]
    fn refuses_a_backwards_range() {
        assert!(draw("x", 5.0, -5.0, "r", 0.0, 0.0, Ink::Yellow).is_err());
        assert!(draw("x", f64::NAN, 1.0, "r", 0.0, 0.0, Ink::Yellow).is_err());
    }
}
