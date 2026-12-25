use crate::board::types::Point;
use eframe::egui::epaint::{Color32, Mesh, Pos2, Vec2, pos2, vec2};
use std::f32::consts::PI;

const FEATHER: f32 = 0.6;

struct Dot {
    at: Vec2,
    half: f32,
}

fn curve(points: &[Point], scale: f32) -> Vec<[f32; 3]> {
    let mut path: Vec<[f32; 3]> = Vec::with_capacity(points.len() * 3);
    let near = |a: &[f32; 3], b: &[f32; 3]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.4;
    let scaled: Vec<[f32; 3]> = points.iter().map(|p| [p[0] * scale, p[1] * scale, p[2]]).collect();
    for i in 0..scaled.len().saturating_sub(1) {
        let (p1, p2) = (scaled[i], scaled[i + 1]);
        let p0 = scaled[i.saturating_sub(1)];
        let p3 = scaled[(i + 2).min(scaled.len() - 1)];
        let sharp = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
            let (u, v) = (vec2(b[0] - a[0], b[1] - a[1]), vec2(c[0] - b[0], c[1] - b[1]));
            u.dot(v) < 0.5 * u.length() * v.length()
        };
        let p0 = if sharp(p0, p1, p2) { p1 } else { p0 };
        let p3 = if sharp(p1, p2, p3) { p2 } else { p3 };
        let steps = ((p2[0] - p1[0]).hypot(p2[1] - p1[1]) / 3.0).ceil().clamp(1.0, 64.0) as usize;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let at = std::array::from_fn(|k| {
                let (a, b, c, d) = (p0[k], p1[k], p2[k], p3[k]);
                let cubic = (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t;
                0.5 * (2.0 * b + (c - a) * t + cubic)
            });
            if path.last().is_none_or(|last| !near(last, &at)) {
                path.push(at);
            }
        }
    }
    if path.is_empty() {
        path.extend(scaled.first());
    }
    path
}

fn dots(points: &[Point], size: f32, scale: f32) -> Vec<Dot> {
    let path = curve(points, scale);
    let lengths: Vec<f32> = path
        .iter()
        .scan(None::<[f32; 3]>, |last, p| {
            let step = last.map_or(0.0, |l| (l[0] - p[0]).hypot(l[1] - p[1]));
            *last = Some(*p);
            Some(step)
        })
        .scan(0.0, |sum, step| {
            *sum += step;
            Some(*sum)
        })
        .collect();
    let total = lengths.last().copied().unwrap_or(0.0);
    let taper = (size * scale * 2.2).min(total * 0.3).max(0.01);
    path.iter()
        .zip(&lengths)
        .map(|(p, along)| {
            let ends =
                if total < size * scale { 1.0 } else { 0.72 + 0.28 * (along.min(total - along) / taper).min(1.0) };
            Dot { at: vec2(p[0], p[1]), half: size * scale / 2.0 * (0.6 + 0.73 * p[2].clamp(0.0, 1.0)) * ends }
        })
        .collect()
}

fn fan(mesh: &mut Mesh, at: Vec2, half: f32, from: f32, sweep: f32, color: Color32) {
    let count = ((half * sweep / 2.5).ceil() as usize).clamp(6, 40);
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(at.to_pos2(), color);
    for i in 0..=count {
        let direction = Vec2::angled(from + sweep * i as f32 / count as f32);
        mesh.colored_vertex((at + direction * (half - FEATHER).max(0.0)).to_pos2(), color);
        mesh.colored_vertex((at + direction * (half + FEATHER)).to_pos2(), Color32::TRANSPARENT);
        if i > 0 {
            let k = base + 1 + i as u32 * 2;
            mesh.add_triangle(base, k - 2, k);
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
}

pub fn stroke(points: &[Point], size: f32, scale: f32, color: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let dots = dots(points, size, scale);
    let Some(first) = dots.first() else { return mesh };
    if dots.len() == 1 {
        fan(&mut mesh, first.at, first.half, 0.0, PI * 2.0, color);
        return mesh;
    }
    let heading = |i: usize| (dots[i + 1].at - dots[i].at).normalized();
    let mut last_ring: Option<u32> = None;
    for (i, dot) in dots.iter().enumerate() {
        let before = (i > 0).then(|| heading(i - 1));
        let after = (i + 1 < dots.len()).then(|| heading(i));
        let corner = matches!((before, after), (Some(a), Some(b)) if a.dot(b) < 0.7);
        if corner {
            fan(&mut mesh, dot.at, dot.half, 0.0, PI * 2.0, color);
        }
        let smooth = match (before, after) {
            (Some(a), Some(b)) => (a + b).normalized(),
            (a, b) => a.or(b).unwrap_or(Vec2::RIGHT),
        };
        let sides = if corner { vec![before.unwrap_or(smooth), after.unwrap_or(smooth)] } else { vec![smooth] };
        for (k, side) in sides.into_iter().enumerate() {
            let normal = side.rot90();
            let base = mesh.vertices.len() as u32;
            let inner = (dot.half - FEATHER).max(0.0);
            let outer = dot.half + FEATHER;
            for (reach, tint) in
                [(-outer, Color32::TRANSPARENT), (-inner, color), (inner, color), (outer, Color32::TRANSPARENT)]
            {
                mesh.colored_vertex((dot.at + normal * reach).to_pos2(), tint);
            }
            if let Some(last) = last_ring.filter(|_| k == 0) {
                for band in 0..3 {
                    mesh.add_triangle(last + band, last + band + 1, base + band);
                    mesh.add_triangle(last + band + 1, base + band, base + band + 1);
                }
            }
            last_ring = Some(base);
        }
    }
    let last = &dots[dots.len() - 1];
    let start = (-heading(0)).angle();
    let end = heading(dots.len() - 2).angle();
    fan(&mut mesh, first.at, first.half, start - PI / 2.0, PI, color);
    fan(&mut mesh, last.at, last.half, end - PI / 2.0, PI, color);
    mesh
}

pub fn dashes(from: Pos2, to: Pos2, gap: f32) -> impl Iterator<Item = Pos2> {
    let count = ((to - from).length() / gap) as usize;
    (0..=count).map(move |i| pos2(from.x, from.y) + (to - from) * (i as f32 / count.max(1) as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_solid_ink() {
        let line = [[0.0, 0.0, 0.55], [100.0, 0.0, 0.55], [100.0, 80.0, 0.55]];
        let mesh = stroke(&line, 10.0, 1.0, Color32::WHITE);
        assert!(mesh.is_valid() && !mesh.is_empty());
        let bounds = mesh.calc_bounds();
        assert!(bounds.right() > 103.0 && bounds.right() < 108.0 && bounds.bottom() < 88.0);
        assert!(!stroke(&[[5.0, 5.0, 0.5]], 6.0, 1.0, Color32::WHITE).is_empty());
        assert!(stroke(&[], 6.0, 1.0, Color32::WHITE).is_empty());
    }
}
