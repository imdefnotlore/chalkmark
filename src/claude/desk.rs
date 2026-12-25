use super::drawings::{Drawing, drawing_marks, verdict_marks};
use crate::board::layout::{Row, rows};
use crate::board::store::{Store, uid};
use crate::board::types::*;
use crate::picture;
use crate::tools::tidy::tidy_maths;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

const MAX_STRIP: f32 = 900.0;
const MAX_QUESTIONS: usize = 100;

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub text: String,
    pub picture: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Check,
    Teach(ReplyKind),
}

#[derive(Clone, Debug)]
pub struct Asked {
    pub job: Job,
    pub words: String,
    pub reading: Option<String>,
}

#[derive(Clone)]
struct Seen {
    board: Arc<Board>,
    row: Row,
    height: f32,
    scale: f32,
}

struct Lesson {
    before: Seen,
    reply: String,
    marks: Vec<String>,
    extra: f32,
}

#[derive(Default)]
pub struct Desk {
    pub asked: HashMap<String, Asked>,
    seen: HashMap<String, Seen>,
    lessons: HashMap<String, Lesson>,
}

#[derive(Deserialize)]
struct Numbered {
    question: usize,
}

#[derive(Deserialize)]
struct MarkInput {
    question: usize,
    reading: String,
    verdict: Verdict,
    note: String,
    #[serde(default)]
    drawings: Vec<Drawing>,
}

#[derive(Deserialize)]
struct TeachInput {
    question: usize,
    text: String,
    #[serde(default)]
    drawings: Vec<Drawing>,
    #[serde(default)]
    extra_space: f32,
    #[serde(default)]
    replace: bool,
}

#[derive(Deserialize)]
struct AddInput {
    questions: Vec<String>,
}

fn read<T: DeserializeOwned>(input: Value) -> Result<T, String> {
    serde_json::from_value(input).map_err(|error| format!("That input doesn't fit: {error}"))
}

impl Desk {
    pub fn run(
        &mut self,
        store: &mut Store,
        measure: impl Fn(&str) -> f32,
        tool: &str,
        input: Value,
    ) -> Result<Outcome, String> {
        match tool {
            "read_board" => Ok(Outcome { text: summary(store.board()).to_string(), picture: None }),
            "look_at_question" => self.look(store, &measure, read::<Numbered>(input)?.question),
            "mark_question" => self.mark(store, read(input)?),
            "teach_on_board" => self.teach(store, &measure, read(input)?),
            "add_questions" => add(store, read(input)?),
            _ => Err(format!("There is no tool called {tool}")),
        }
    }

    pub fn look(&mut self, store: &Store, measure: &impl Fn(&str) -> f32, number: usize) -> Result<Outcome, String> {
        let board = store.board().clone();
        let question = numbered(&board, number)?.clone();
        let row = rows(&board, measure).swap_remove(number - 1);
        let shot = picture::of_row(&board, &row)?;
        let details = json!({
            "question": number,
            "text": question.text,
            "typed": board.typed_work(&question.id),
            "has_work": board.has_work(&question.id),
            "width": shot.width,
            "height": shot.height,
        });
        let seen = Seen { board, row, height: question.height, scale: shot.scale };
        self.seen.insert(question.id, seen);
        Ok(Outcome { text: details.to_string(), picture: Some(shot.png) })
    }

    fn seen(&self, store: &Store, number: usize) -> Result<(String, Seen), String> {
        let id = &numbered(store.board(), number)?.id;
        let seen = self.seen.get(id).ok_or("Call look_at_question first, so this lands in the right place.")?;
        Ok((id.clone(), seen.clone()))
    }

    fn mark(&mut self, store: &mut Store, input: MarkInput) -> Result<Outcome, String> {
        let (id, seen) = self.seen(store, input.question)?;
        let stale = !seen.board.student_marks(&id).eq(store.board().student_marks(&id));
        let asked = self.asked.get(&id).filter(|asked| asked.job == Job::Check).cloned();
        let mut marks = verdict_marks(input.verdict, &seen.row);
        if !stale {
            marks.extend(drawing_marks(&input.drawings, &id, seen.row.height, seen.scale, Tag::Check));
        }
        let marking = Marking {
            verdict: input.verdict,
            reading: asked.and_then(|asked| asked.reading).unwrap_or(input.reading),
            note: input.note,
            by: MarkedBy::Teacher,
            stale,
        };
        store.set_marking(&seen.board.id, &id, Some(marking), marks);
        Ok(Outcome { text: "Marked.".into(), picture: None })
    }

    fn teach(
        &mut self,
        store: &mut Store,
        measure: &impl Fn(&str) -> f32,
        input: TeachInput,
    ) -> Result<Outcome, String> {
        let (id, mut seen) = self.seen(store, input.question)?;
        if input.replace {
            let lesson =
                self.lessons.remove(&id).ok_or("There is no explanation to replace. Send it with replace false.")?;
            store.remove_reply(&seen.board.id, &id, &lesson.reply, &lesson.marks, lesson.extra);
            seen = lesson.before;
        }
        let extra = (input.extra_space / seen.scale).clamp(0.0, MAX_STRIP);
        let marks = drawing_marks(&input.drawings, &id, seen.row.height + extra, seen.scale, Tag::Lesson);
        let extra = if marks.is_empty() { 0.0 } else { extra };
        let grown = numbered(store.board(), input.question)?.height - seen.height;
        let shift = if extra > 0.0 { grown } else { 0.0 };
        let marks: Vec<Mark> = marks.into_iter().map(|mark| mark.shifted(shift)).collect();
        let (kind, words) = match self.asked.get(&id) {
            Some(Asked { job: Job::Teach(kind), words, .. }) => (*kind, words.clone()),
            _ => (ReplyKind::Explain, String::new()),
        };
        let reply = Reply { id: uid(), kind, asked: words, text: input.text };
        let lesson = Lesson {
            before: seen.clone(),
            reply: reply.id.clone(),
            marks: marks.iter().map(|mark| mark.id.clone()).collect(),
            extra,
        };
        store.add_reply(&seen.board.id, &id, reply, marks, extra);
        self.lessons.insert(id, lesson);
        self.look(store, measure, input.question)
    }
}

fn numbered(board: &Board, number: usize) -> Result<&Question, String> {
    let found = number.checked_sub(1).and_then(|at| board.questions.get(at));
    found.ok_or_else(|| format!("There is no question {number} on this board."))
}

fn add(store: &mut Store, input: AddInput) -> Result<Outcome, String> {
    let words = |text: &String| tidy_maths(&text.split_whitespace().collect::<Vec<_>>().join(" "));
    let texts: Vec<String> = input.questions.iter().map(words).filter(|text| !text.is_empty()).collect();
    if texts.is_empty() || texts.len() > MAX_QUESTIONS {
        return Err(format!("Send between 1 and {MAX_QUESTIONS} questions."));
    }
    let added = store.add_questions(texts).len();
    Ok(Outcome { text: format!("Added {added}. The board has {}.", store.board().questions.len()), picture: None })
}

fn summary(board: &Board) -> Value {
    let questions = board.questions.iter().enumerate().map(|(i, question)| {
        json!({
            "question": i + 1,
            "text": question.text,
            "has_work": board.has_work(&question.id),
            "typed": board.typed_work(&question.id),
            "marking": question.marking.as_ref().map(|marking| json!({
                "verdict": marking.verdict, "reading": marking.reading, "note": marking.note, "changed_since": marking.stale,
            })),
        })
    });
    json!({ "board": board.name, "questions": questions.collect::<Vec<_>>() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> f32 {
        text.chars().count() as f32 * 14.0
    }

    fn start() -> (Store, Desk) {
        let mut store = Store::default();
        let mut desk = Desk::default();
        desk.run(&mut store, wide, "add_questions", json!({ "questions": ["2^2 = ?", " ", "sqrt(9)"] })).unwrap();
        (store, desk)
    }

    fn run(desk: &mut Desk, store: &mut Store, tool: &str, input: Value) -> Result<Outcome, String> {
        desk.run(store, wide, tool, input)
    }

    #[test]
    fn adds_a_paper_in_order() {
        let (store, _) = start();
        let texts: Vec<_> = store.board().questions.iter().map(|q| q.text.as_str()).collect();
        assert_eq!(texts, ["2² = ?", "√(9)"]);
    }

    #[test]
    fn marks_only_after_looking() {
        let (mut store, mut desk) = start();
        let circle = json!({ "shape": "circle", "x1": 80, "y1": 100, "x2": 160, "y2": 140, "color": "red" });
        let input = json!({ "question": 1, "reading": "5", "verdict": "wrong", "note": "No", "drawings": [circle] });
        assert!(run(&mut desk, &mut store, "mark_question", input.clone()).is_err());
        let look = run(&mut desk, &mut store, "look_at_question", json!({ "question": 1 })).unwrap();
        assert!(look.picture.is_some());
        run(&mut desk, &mut store, "mark_question", input).unwrap();
        assert_eq!(store.board().questions[0].marking.as_ref().unwrap().verdict, Verdict::Wrong);
        assert_eq!(store.board().marks.len(), 3);
        assert!(run(&mut desk, &mut store, "look_at_question", json!({ "question": 3 })).is_err());
        assert!(run(&mut desk, &mut store, "look_at_question", json!({ "question": 0 })).is_err());
    }

    #[test]
    fn redoes_an_explanation_in_the_same_place() {
        let (mut store, mut desk) = start();
        let before = store.board().questions[0].height;
        run(&mut desk, &mut store, "look_at_question", json!({ "question": 1 })).unwrap();
        let lesson = |replace: bool| {
            let line = json!({ "shape": "line", "x1": 50, "y1": 400, "x2": 200, "y2": 400, "color": "white" });
            json!({ "question": 1, "text": "See", "drawings": [line], "extra_space": 200, "replace": replace })
        };
        run(&mut desk, &mut store, "teach_on_board", lesson(false)).unwrap();
        let first = store.board().marks[0].shape.clone();
        run(&mut desk, &mut store, "teach_on_board", lesson(true)).unwrap();
        assert_eq!(store.board().marks.len(), 1);
        assert_eq!(store.board().marks[0].shape, first);
        assert_eq!(store.board().questions[0].height, before + 200.0);
        assert_eq!(store.board().questions[0].replies.len(), 1);
    }
}
