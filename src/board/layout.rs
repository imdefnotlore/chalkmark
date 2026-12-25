use super::types::Board;

pub const WIDTH: f32 = 1200.0;
pub const MARGIN: f32 = 44.0;
pub const LINE_HEIGHT: f32 = 40.0;
pub const HEADER_TOP: f32 = 30.0;
pub const MIN_WORK: f32 = 200.0;
pub const DEFAULT_WORK: f32 = 280.0;
pub const SCRATCH: &str = "scratch";
pub const ADD_HEIGHT: f32 = 100.0;
const SCRATCH_HEIGHT: f32 = 900.0;

#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub index: usize,
    pub top: f32,
    pub header: f32,
    pub height: f32,
    pub lines: Vec<String>,
    pub is_question: bool,
}

pub fn wrap(text: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let next = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if !line.is_empty() && measure(&next) > width {
                out.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = next;
            }
            while line.chars().count() > 1 && measure(&line) > width {
                let mut chars: Vec<char> = line.chars().collect();
                let mut cut = chars.len() - 1;
                while cut > 1 && measure(&chars[..cut].iter().collect::<String>()) > width {
                    cut -= 1;
                }
                let rest = chars.split_off(cut);
                out.push(chars.into_iter().collect());
                line = rest.into_iter().collect();
            }
        }
        out.push(line);
    }
    out
}

pub fn rows(board: &Board, mut measure: impl FnMut(&str) -> f32) -> Vec<Row> {
    let mut top = 0.0;
    let mut out: Vec<Row> = Vec::with_capacity(board.questions.len() + 1);
    for (index, question) in board.questions.iter().enumerate() {
        let lines = wrap(&question.text, WIDTH - MARGIN * 2.0 - 60.0, &mut measure);
        let header = HEADER_TOP + lines.len() as f32 * LINE_HEIGHT;
        let height = header + question.height;
        out.push(Row { id: question.id.clone(), index, top, header, height, lines, is_question: true });
        top += height;
    }
    out.push(Row {
        id: SCRATCH.into(),
        index: out.len(),
        top,
        header: ADD_HEIGHT,
        height: SCRATCH_HEIGHT,
        lines: Vec::new(),
        is_question: false,
    });
    out
}

pub fn row_at(rows: &[Row], y: f32) -> &Row {
    rows.iter().find(|row| y < row.top + row.height).unwrap_or(&rows[rows.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_words_and_splits_long_ones() {
        let measure = |s: &str| s.chars().count() as f32 * 10.0;
        assert_eq!(wrap("aa bb cc", 50.0, measure), ["aa bb", "cc"]);
        assert_eq!(wrap("abcdefgh", 30.0, measure), ["abc", "def", "gh"]);
        assert_eq!(wrap("²³²³", 20.0, measure), ["²³", "²³"]);
    }
}
