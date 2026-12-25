use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub type Point = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ink {
    White,
    Yellow,
    Orange,
    Pink,
    Green,
    Blue,
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Author {
    Student,
    Teacher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tag {
    Check,
    Lesson,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backing {
    #[default]
    Plain,
    Squared,
    Lined,
    Dots,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    Stroke { color: Ink, points: Vec<Point> },
    Wipe { points: Vec<Point> },
    Label { color: Ink, x: f32, y: f32, text: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub id: String,
    pub row: String,
    pub author: Author,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<Tag>,
    pub size: f32,
    #[serde(flatten)]
    pub shape: Shape,
}

impl Mark {
    pub fn is_valid(&self) -> bool {
        let finite = |points: &[Point]| !points.is_empty() && points.iter().flatten().all(|v| v.is_finite());
        self.size.is_finite()
            && match &self.shape {
                Shape::Stroke { points, .. } | Shape::Wipe { points } => finite(points),
                Shape::Label { x, y, .. } => x.is_finite() && y.is_finite(),
            }
    }

    pub fn shifted(mut self, dy: f32) -> Self {
        match &mut self.shape {
            Shape::Stroke { points, .. } | Shape::Wipe { points } => points.iter_mut().for_each(|p| p[1] += dy),
            Shape::Label { y, .. } => *y += dy,
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Correct,
    Partly,
    Wrong,
    Unreadable,
    Blank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkedBy {
    Teacher,
    #[serde(rename = "self")]
    Student,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marking {
    pub verdict: Verdict,
    pub reading: String,
    pub note: String,
    pub by: MarkedBy,
    pub stale: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReplyKind {
    Hint,
    Explain,
    Answer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub id: String,
    pub kind: ReplyKind,
    pub asked: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub text: String,
    pub height: f32,
    #[serde(rename = "result")]
    pub marking: Option<Marking>,
    pub replies: Vec<Reply>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub id: String,
    pub name: String,
    pub backing: Backing,
    pub questions: Vec<Question>,
    pub marks: Vec<Arc<Mark>>,
}

impl Board {
    pub fn question(&self, id: &str) -> Option<&Question> {
        self.questions.iter().find(|q| q.id == id)
    }

    pub fn student_marks<'a>(&'a self, row: &'a str) -> impl Iterator<Item = &'a Arc<Mark>> {
        self.marks.iter().filter(move |m| m.row == row && m.author == Author::Student)
    }

    pub fn has_work(&self, row: &str) -> bool {
        self.student_marks(row).any(|m| !matches!(m.shape, Shape::Wipe { .. }))
    }

    pub fn typed_work(&self, row: &str) -> Vec<String> {
        self.student_marks(row)
            .filter_map(|m| match &m.shape {
                Shape::Label { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
}
