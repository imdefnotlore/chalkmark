use super::types::{Mark, Point, Shape};
use std::sync::Arc;

const STEP: f32 = 2.0;

fn near(x: f32, y: f32, path: &[[f32; 2]], reach: f32) -> bool {
    let close = |ax: f32, ay: f32| (x - ax).hypot(y - ay) <= reach;
    if path.len() == 1 {
        return close(path[0][0], path[0][1]);
    }
    path.windows(2).any(|pair| {
        let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
        let (dx, dy) = (bx - ax, by - ay);
        let length = dx * dx + dy * dy;
        let t = if length > 0.0 { (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
        close(ax + dx * t, ay + dy * t)
    })
}

fn cut(points: &[Point], path: &[[f32; 2]], reach: f32) -> Option<Vec<Vec<Point>>> {
    let gone = |p: &Point| near(p[0], p[1], path, reach);
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    let mut piece: Vec<Point> = Vec::new();
    let mut touched = false;
    let mut before: Option<Point> = None;
    let mut visit = |p: Point, corner: bool| {
        if gone(&p) {
            touched = true;
            if let Some(end) = before.take().filter(|end| piece.last() != Some(end)) {
                piece.push(end);
            }
            if !piece.is_empty() {
                pieces.push(std::mem::take(&mut piece));
            }
        } else {
            if corner || piece.is_empty() {
                piece.push(p);
            }
            before = Some(p);
        }
    };
    visit(points[0], true);
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / STEP).ceil().max(1.0) as usize;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            visit(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t), i == steps);
        }
    }
    pieces.push(piece);
    touched.then(|| pieces.into_iter().filter(|p| p.len() > 1).collect())
}

pub fn erase(mark: &Mark, path: &[[f32; 2]], radius: f32) -> Option<Vec<Mark>> {
    if path.is_empty() {
        return None;
    }
    match &mark.shape {
        Shape::Stroke { color, points } => {
            let pieces = cut(points, path, radius + mark.size * 0.3)?;
            let rest = pieces.into_iter().enumerate().map(|(i, points)| Mark {
                id: if i == 0 { mark.id.clone() } else { super::store::uid() },
                shape: Shape::Stroke { color: *color, points },
                ..mark.clone()
            });
            Some(rest.collect())
        }
        Shape::Label { x, y, text, .. } => {
            let (wide, tall) = label_size(text, mark.size);
            let inside = |p: &[f32; 2]| {
                (x - radius..x + wide + radius).contains(&p[0]) && (y - radius..y + tall + radius).contains(&p[1])
            };
            path.iter().any(inside).then(Vec::new)
        }
        Shape::Wipe { .. } => None,
    }
}

pub fn label_size(text: &str, size: f32) -> (f32, f32) {
    let widest = text.lines().map(|line| line.chars().count()).max().unwrap_or(0);
    (widest as f32 * size * 0.5, text.lines().count().max(1) as f32 * size * 1.3)
}

pub fn settle(marks: Vec<Mark>) -> Vec<Arc<Mark>> {
    let mut out: Vec<Arc<Mark>> = Vec::new();
    for mark in marks {
        let Shape::Wipe { points } = &mark.shape else {
            out.push(Arc::new(mark));
            continue;
        };
        let path: Vec<[f32; 2]> = points.iter().map(|p| [p[0], p[1]]).collect();
        out = out
            .into_iter()
            .flat_map(|old| match (old.row == mark.row).then(|| erase(&old, &path, mark.size / 2.0)).flatten() {
                Some(rest) => rest.into_iter().map(Arc::new).collect(),
                None => vec![old],
            })
            .collect();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::types::{Author, Ink};
    use super::*;

    fn line() -> Mark {
        let shape = Shape::Stroke { color: Ink::White, points: vec![[0.0, 0.0, 0.5], [100.0, 0.0, 0.5]] };
        Mark { id: "a".into(), row: "q".into(), author: Author::Student, tag: None, size: 0.0, shape }
    }

    #[test]
    fn rubs_out_the_middle_of_a_line() {
        let rest = erase(&line(), &[[50.0, -30.0], [50.0, 30.0]], 10.0).unwrap();
        assert_eq!(rest.len(), 2);
        let Shape::Stroke { points, .. } = &rest[1].shape else { panic!() };
        assert!((60.0..64.0).contains(&points[0][0]) && points[1][0] == 100.0);
        assert!(erase(&line(), &[[50.0, 40.0]], 10.0).is_none());
    }

    #[test]
    fn rubs_out_a_whole_word() {
        let shape = Shape::Label { color: Ink::White, x: 10.0, y: 10.0, text: "hello".into() };
        let label = Mark { size: 30.0, shape, ..line() };
        assert_eq!(erase(&label, &[[40.0, 20.0]], 5.0), Some(vec![]));
        assert_eq!(erase(&label, &[[400.0, 20.0]], 5.0), None);
    }
}
