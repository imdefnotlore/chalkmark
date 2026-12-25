use crate::board::layout::{MARGIN, Row, WIDTH};
use crate::board::types::*;
use resvg::{tiny_skia, usvg};
use std::fmt::Write;
use std::sync::{Arc, OnceLock};

pub const KALAM: &[u8] = include_bytes!("../assets/fonts/Kalam-Regular.ttf");
pub const KALAM_BOLD: &[u8] = include_bytes!("../assets/fonts/Kalam-Bold.ttf");
pub const STIX: &[u8] = include_bytes!("../assets/fonts/STIXTwoText.ttf");
pub const HIND: &[u8] = include_bytes!("../assets/fonts/Hind-Medium.ttf");
pub const HIND_BOLD: &[u8] = include_bytes!("../assets/fonts/Hind-SemiBold.ttf");
const MAX_EDGE: f32 = 2400.0;

pub struct Shot {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

pub fn hex(ink: Ink) -> &'static str {
    match ink {
        Ink::White => "#ffffff",
        Ink::Yellow => "#f0b429",
        Ink::Orange => "#e8792b",
        Ink::Pink => "#e84fe0",
        Ink::Green => "#4fe08a",
        Ink::Blue => "#5b86ff",
        Ink::Red => "#ff5148",
    }
}

fn escape(text: &str) -> String {
    let clean: String = text.chars().filter(|c| !c.is_control()).collect();
    clean.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn text(out: &mut String, x: f32, y: f32, size: f32, color: &str, font: &str, content: &str) {
    let _ = write!(
        out,
        r#"<text x="{x}" y="{y}" font-size="{size}" fill="{color}" font-family="{font}" xml:space="preserve">{}</text>"#,
        escape(content)
    );
}

fn row_svg(out: &mut String, row: &Row, board: &Board, teacher: bool) {
    if row.is_question {
        let width = WIDTH - MARGIN * 2.0 + 20.0;
        let _ = write!(
            out,
            r##"<rect x="{}" y="14" width="{width}" height="{}" fill="none" stroke="#fff" stroke-width="2"/>"##,
            MARGIN - 10.0,
            row.header - 16.0
        );
        for (i, line) in row.lines.iter().enumerate() {
            let number = if i == 0 { format!("{}.", row.index + 1) } else { String::new() };
            let y = 51.0 + i as f32 * 40.0;
            text(out, MARGIN + 6.0, y, 29.0, "#fff", "STIX Two Text", &number);
            text(out, MARGIN + 50.0, y, 29.0, "#fff", "STIX Two Text", line);
        }
    }
    for mark in board.marks.iter().filter(|m| m.row == row.id && (teacher || m.author == Author::Student)) {
        match &mark.shape {
            Shape::Stroke { color, points } => {
                let _ = write!(
                    out,
                    r#"<polyline fill="none" stroke-linecap="round" stroke-linejoin="round" stroke="{}" stroke-width="{}" points=""#,
                    hex(*color),
                    mark.size
                );
                for [x, y, _] in points {
                    let _ = write!(out, "{x:.1},{y:.1} ");
                }
                out.push_str(r#""/>"#);
            }
            Shape::Label { color, x, y, text: words } => {
                for (i, line) in words.lines().enumerate() {
                    let baseline = y + mark.size * (0.95 + 1.3 * i as f32);
                    text(out, *x, baseline, mark.size, hex(*color), "Kalam", line);
                }
            }
            Shape::Wipe { .. } => {}
        }
    }
}

fn fonts() -> &'static usvg::FontdbResolver {
    static FONTS: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    FONTS.get_or_init(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            for font in [KALAM, STIX, HIND] {
                db.load_font_source(usvg::fontdb::Source::Binary(Arc::new(font)));
            }
            db
        })
    })
}

fn render(body: &str, height: f32, background: &str) -> Result<Shot, String> {
    let scale = (MAX_EDGE / height).min(1.0);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{height}"><rect width="{WIDTH}" height="{height}" fill="{background}"/>{body}</svg>"#
    );
    let resolvers = usvg::Resolvers { font: fonts(), ..Default::default() };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers).map_err(|e| e.to_string())?;
    let (width, height) = ((WIDTH * scale) as u32, (height * scale) as u32);
    let mut pixels = tiny_skia::Pixmap::new(width, height).ok_or("The picture is too big")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
    let png = pixels.encode_png().map_err(|e| e.to_string())?;
    Ok(Shot { png, width, height, scale })
}

pub fn of_row(board: &Board, row: &Row) -> Result<Shot, String> {
    let mut body = String::new();
    row_svg(&mut body, row, board, true);
    render(&body, row.height, "#08090a")
}

pub fn of_board(board: &Board, rows: &[Row], [r, g, b]: [u8; 3]) -> Result<Shot, String> {
    let mut body = String::new();
    text(&mut body, MARGIN - 10.0, 52.0, 34.0, hex(Ink::Pink), "Kalam", &board.name);
    let mut bottom = 80.0;
    for row in rows {
        let used = board.marks.iter().filter(|m| m.row == row.id).map(|m| match &m.shape {
            Shape::Stroke { points, .. } | Shape::Wipe { points } => points.iter().map(|p| p[1]).fold(0.0, f32::max),
            Shape::Label { y, text, .. } => y + crate::board::erase::label_size(text, m.size).1,
        });
        let height = if row.is_question { row.height } else { used.fold(0.0, f32::max) + 30.0 };
        let _ = write!(body, r#"<g transform="translate(0 {bottom})">"#);
        row_svg(&mut body, row, board, true);
        body.push_str("</g>");
        bottom += height;
    }
    render(&body, bottom, &format!("#{r:02x}{g:02x}{b:02x}"))
}

pub fn mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else { "image/png" }
}

pub fn photo(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let bad = |_| "That picture couldn't be opened. Try a PNG or JPEG.".to_owned();
    let mut reader =
        image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    reader.no_limits();
    let mut decoder = reader.into_decoder().map_err(bad)?;
    let turn = image::ImageDecoder::orientation(&mut decoder).unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = image::DynamicImage::from_decoder(decoder).map_err(bad)?;
    picture.apply_orientation(turn);
    let edge = MAX_EDGE as u32;
    if picture.width().max(picture.height()) > edge {
        picture = picture.resize(edge, edge, image::imageops::FilterType::Lanczos3);
    }
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88);
    picture.to_rgb8().write_with_encoder(encoder).map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{layout::rows, store::Store};

    #[test]
    fn draws_questions_and_working() {
        let mut store = Store::default();
        let id = store.add_questions(["Is 3 < 5 & x² ≥ 0?".to_owned()]).remove(0);
        let shape = Shape::Label { color: Ink::Yellow, x: 60.0, y: 120.0, text: "yes √4".into() };
        let mark = Mark { id: "m".into(), row: id, author: Author::Student, tag: None, size: 34.0, shape };
        store.add_marks(vec![mark]);
        let rows = rows(store.board(), |s| s.len() as f32 * 14.0);
        let shot = of_row(store.board(), &rows[0]).unwrap();
        let picture = image::load_from_memory(&shot.png).unwrap().to_rgb8();
        assert_eq!((picture.width(), picture.height()), (1200, shot.height));
        let yellow = picture.pixels().filter(|p| p.0[0] > 200 && p.0[2] < 90).count();
        assert!(yellow > 150, "{yellow}");
        assert!(of_board(store.board(), &rows, [0, 0, 0]).unwrap().height > shot.height);
    }
}
