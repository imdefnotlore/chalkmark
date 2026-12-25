use super::erase::{erase, settle};
use super::layout::{DEFAULT_WORK, MIN_WORK, SCRATCH};
use super::types::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const HISTORY: usize = 100;

pub fn uid() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_micros();
    format!("{time:x}-{:x}", NEXT.fetch_add(1, Ordering::Relaxed))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    pub boards: Vec<Arc<Board>>,
    pub active: String,
}

fn new_board(number: usize) -> Board {
    Board {
        id: uid(),
        name: format!("Board {number}"),
        backing: Backing::Plain,
        questions: Vec::new(),
        marks: Vec::new(),
    }
}

impl Default for Doc {
    fn default() -> Self {
        let board = new_board(1);
        Self { active: board.id.clone(), boards: vec![Arc::new(board)] }
    }
}

#[derive(Default)]
pub struct Store {
    doc: Doc,
    past: Vec<Doc>,
    future: Vec<Doc>,
    revision: u64,
}

fn outdate(board: &mut Board, rows: &HashSet<String>) {
    for question in board.questions.iter_mut().filter(|q| rows.contains(&q.id)) {
        if let Some(marking) = &mut question.marking {
            marking.stale = true;
        }
    }
}

impl Store {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let raw = match std::fs::read(path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let doc: Doc = serde_json::from_slice(&raw)?;
        Ok(if doc.boards.is_empty() { Self::default() } else { Self { doc, ..Self::default() } })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let draft = path.with_extension("saving");
        let mut file = std::fs::File::create(&draft)?;
        file.write_all(&serde_json::to_vec(&self.doc)?)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(draft, path)
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn board(&self) -> &Arc<Board> {
        self.find(&self.doc.active).unwrap_or(&self.doc.boards[0])
    }

    pub fn find(&self, id: &str) -> Option<&Arc<Board>> {
        self.doc.boards.iter().find(|b| b.id == id)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    fn remember(&mut self) {
        if self.past.len() == HISTORY {
            self.past.remove(0);
        }
        self.past.push(self.doc.clone());
        self.future.clear();
    }

    fn edit(&mut self, id: &str, undoable: bool, change: impl FnOnce(&mut Board)) {
        let Some(at) = self.doc.boards.iter().position(|b| b.id == id) else { return };
        if undoable {
            self.remember();
        }
        change(Arc::make_mut(&mut self.doc.boards[at]));
        self.revision += 1;
    }

    fn edit_here(&mut self, change: impl FnOnce(&mut Board)) {
        self.edit(&self.board().id.clone(), true, change);
    }

    pub fn undo(&mut self) {
        if let Some(doc) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.doc, doc));
            self.revision += 1;
        }
    }

    pub fn redo(&mut self) {
        if let Some(doc) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.doc, doc));
            self.revision += 1;
        }
    }

    pub fn add_marks(&mut self, marks: Vec<Mark>) {
        if marks.is_empty() {
            return;
        }
        let rows = marks.iter().filter(|m| m.author == Author::Student).map(|m| m.row.clone()).collect();
        self.edit_here(|board| {
            board.marks.extend(marks.into_iter().map(Arc::new));
            outdate(board, &rows);
        });
    }

    pub fn replace_mark(&mut self, id: &str, mark: Option<Mark>) {
        let Some(old) = self.board().marks.iter().find(|m| m.id == id).cloned() else { return };
        self.edit_here(|board| {
            match mark {
                Some(mark) => board.marks.iter_mut().filter(|m| m.id == id).for_each(|m| *m = Arc::new(mark.clone())),
                None => board.marks.retain(|m| m.id != id),
            }
            if old.author == Author::Student {
                outdate(board, &HashSet::from([old.row.clone()]));
            }
        });
    }

    pub fn erase(&mut self, paths: &[(String, Vec<[f32; 2]>)], radius: f32, undoable: bool) -> bool {
        let mut rows = HashSet::new();
        let mut changed = false;
        let mut left: Vec<Arc<Mark>> = Vec::with_capacity(self.board().marks.len());
        for mark in &self.board().marks {
            let path = paths.iter().find(|(row, _)| *row == mark.row);
            match path.and_then(|(_, path)| erase(mark, path, radius)) {
                Some(rest) => {
                    changed = true;
                    if mark.author == Author::Student {
                        rows.insert(mark.row.clone());
                    }
                    left.extend(rest.into_iter().map(Arc::new));
                }
                None => left.push(mark.clone()),
            }
        }
        if changed {
            self.edit(&self.board().id.clone(), undoable, |board| {
                board.marks = left;
                outdate(board, &rows);
            });
        }
        changed
    }

    pub fn clear_row(&mut self, row: &str) {
        self.edit_here(|board| {
            board.marks.retain(|m| m.row != row);
            board.questions.iter_mut().filter(|q| q.id == row).for_each(|q| q.marking = None);
        });
    }

    pub fn add_questions(&mut self, texts: impl IntoIterator<Item = String>) -> Vec<String> {
        let questions: Vec<Question> = texts
            .into_iter()
            .map(|text| Question { id: uid(), text, height: DEFAULT_WORK, marking: None, replies: Vec::new() })
            .collect();
        let ids = questions.iter().map(|q| q.id.clone()).collect::<Vec<_>>();
        if !ids.is_empty() {
            self.edit_here(|board| board.questions.extend(questions));
        }
        ids
    }

    pub fn edit_question(&mut self, id: &str, text: String) {
        self.edit_here(|board| {
            board.questions.iter_mut().filter(|q| q.id == id).for_each(|q| q.text = text.clone());
            outdate(board, &HashSet::from([id.to_owned()]));
        });
    }

    pub fn remove_question(&mut self, id: &str) {
        self.edit_here(|board| {
            board.questions.retain(|q| q.id != id);
            board.marks.retain(|m| m.row != id);
        });
    }

    pub fn move_question(&mut self, id: &str, by: isize) {
        let board = self.board();
        let Some(from) = board.questions.iter().position(|q| q.id == id) else { return };
        let Some(to) = from.checked_add_signed(by).filter(|to| *to < board.questions.len()) else { return };
        self.edit_here(|board| board.questions.swap(from, to));
    }

    pub fn resize_question(&mut self, id: &str, height: f32, undoable: bool) {
        self.edit(&self.board().id.clone(), undoable, |board| {
            board.questions.iter_mut().filter(|q| q.id == id).for_each(|q| q.height = height.max(MIN_WORK));
        });
    }

    pub fn set_marking(&mut self, board: &str, id: &str, marking: Option<Marking>, marks: Vec<Mark>) {
        self.edit(board, true, |board| {
            board.questions.iter_mut().filter(|q| q.id == id).for_each(|q| q.marking = marking.clone());
            board.marks.retain(|m| m.row != id || m.tag != Some(Tag::Check));
            board.marks.extend(marks.into_iter().map(Arc::new));
        });
    }

    pub fn add_reply(&mut self, board: &str, id: &str, reply: Reply, marks: Vec<Mark>, extra: f32) {
        self.edit(board, true, |board| {
            if let Some(question) = board.questions.iter_mut().find(|q| q.id == id) {
                question.height += extra;
                question.replies.push(reply);
                board.marks.extend(marks.into_iter().map(Arc::new));
            }
        });
    }

    pub fn remove_reply(&mut self, board: &str, id: &str, reply: &str, marks: &[String], extra: f32) {
        self.edit(board, true, |board| {
            if let Some(question) = board.questions.iter_mut().find(|q| q.id == id) {
                question.height = (question.height - extra).max(MIN_WORK);
                question.replies.retain(|r| r.id != reply);
                board.marks.retain(|m| !marks.contains(&m.id));
            }
        });
    }

    pub fn set_backing(&mut self, backing: Backing) {
        self.edit_here(|board| board.backing = backing);
    }

    pub fn add_board(&mut self) {
        self.insert_board(new_board(self.doc.boards.len() + 1));
    }

    pub fn insert_board(&mut self, board: Board) {
        self.remember();
        self.doc.active = board.id.clone();
        self.doc.boards.push(Arc::new(board));
        self.revision += 1;
    }

    pub fn rename_board(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if !name.is_empty() {
            self.edit(id, true, |board| board.name = name.to_owned());
        }
    }

    pub fn remove_board(&mut self, id: &str) {
        self.remember();
        self.doc.boards.retain(|b| b.id != id);
        if self.doc.boards.is_empty() {
            self.doc = Doc::default();
        } else if self.doc.active == id {
            self.doc.active = self.doc.boards[0].id.clone();
        }
        self.revision += 1;
    }

    pub fn open_board(&mut self, id: &str) {
        if self.find(id).is_some() {
            self.doc.active = id.to_owned();
            self.revision += 1;
        }
    }
}

pub fn parse_board(raw: &str) -> Option<Board> {
    let data: Value = serde_json::from_str(raw).ok()?;
    let list = |key: &str| data.get(key)?.as_array().cloned();
    let questions: Vec<Question> = list("questions")?
        .into_iter()
        .filter_map(|q| {
            let field = |key: &str| q.get(key).cloned().unwrap_or_default();
            Some(Question {
                id: q.get("id")?.as_str()?.to_owned(),
                text: q.get("text")?.as_str()?.to_owned(),
                height: field("height").as_f64().map_or(DEFAULT_WORK, |h| (h as f32).max(MIN_WORK)),
                marking: serde_json::from_value(field("result")).ok(),
                replies: serde_json::from_value(field("replies")).unwrap_or_default(),
            })
        })
        .collect();
    let marks = list("marks")?
        .into_iter()
        .filter_map(|m| serde_json::from_value::<Mark>(m).ok())
        .filter(|m| m.is_valid() && (m.row == SCRATCH || questions.iter().any(|q| q.id == m.row)))
        .collect();
    Some(Board {
        id: uid(),
        name: data["name"].as_str().unwrap_or("Imported board").to_owned(),
        backing: serde_json::from_value(data["backing"].clone()).unwrap_or_default(),
        questions,
        marks: settle(marks),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(row: &str, id: &str, author: Author, tag: Option<Tag>) -> Mark {
        let shape = Shape::Stroke { color: Ink::White, points: vec![[0.0, 0.0, 0.5], [10.0, 10.0, 0.5]] };
        Mark { id: id.into(), row: row.into(), author, tag, size: 4.0, shape }
    }

    fn wrong() -> Option<Marking> {
        Some(Marking {
            verdict: Verdict::Wrong,
            reading: "4".into(),
            note: String::new(),
            by: MarkedBy::Teacher,
            stale: false,
        })
    }

    fn with_question() -> (Store, String, String) {
        let mut store = Store::default();
        let id = store.add_questions(["one".to_owned()]).remove(0);
        let board = store.board().id.clone();
        (store, board, id)
    }

    #[test]
    fn marking_goes_stale_only_when_the_student_writes() {
        let (mut store, board, q) = with_question();
        store.set_marking(&board, &q, wrong(), vec![]);
        store.add_marks(vec![stroke(&q, "t", Author::Teacher, None)]);
        assert!(!store.board().questions[0].marking.as_ref().unwrap().stale);
        store.add_marks(vec![stroke(&q, "s", Author::Student, None)]);
        assert!(store.board().questions[0].marking.as_ref().unwrap().stale);
    }

    #[test]
    fn marking_again_keeps_lessons() {
        let (mut store, board, q) = with_question();
        let reply = Reply { id: "r".into(), kind: ReplyKind::Explain, asked: String::new(), text: String::new() };
        store.add_reply(&board, &q, reply, vec![stroke(&q, "lesson", Author::Teacher, Some(Tag::Lesson))], 100.0);
        store.set_marking(&board, &q, wrong(), vec![stroke(&q, "a", Author::Teacher, Some(Tag::Check))]);
        store.set_marking(&board, &q, wrong(), vec![stroke(&q, "b", Author::Teacher, Some(Tag::Check))]);
        let ids: Vec<_> = store.board().marks.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["lesson", "b"]);
    }

    #[test]
    fn undoes_and_redoes() {
        let (mut store, _, q) = with_question();
        store.remove_question(&q);
        store.undo();
        assert_eq!(store.board().questions.len(), 1);
        store.redo();
        assert!(store.board().questions.is_empty());
    }

    #[test]
    fn saves_and_reopens() {
        let (mut store, _, q) = with_question();
        store.add_marks(vec![stroke(&q, "s", Author::Student, None)]);
        let path = std::env::temp_dir().join(format!("chalkmark-{}.json", uid()));
        store.save(&path).unwrap();
        store.save(&path).unwrap();
        assert_eq!(Store::open(&path).unwrap().doc(), store.doc());
        std::fs::write(&path, "broken").unwrap();
        assert!(Store::open(&path).is_err());
        std::fs::remove_file(path).unwrap();
        assert!(Store::open(Path::new("no-such-file")).is_ok());
    }

    #[test]
    fn reads_saved_copies() {
        let (mut store, _, q) = with_question();
        store.add_marks(vec![stroke(&q, "s", Author::Student, None)]);
        let copy = parse_board(&serde_json::to_string(store.board().as_ref()).unwrap()).unwrap();
        assert_eq!((copy.questions[0].text.as_str(), copy.marks.len()), ("one", 1));
        assert_ne!(copy.id, store.board().id);
        assert!(parse_board("{}").is_none() && parse_board("nope").is_none());
    }

    #[test]
    fn opens_boards_from_the_web_version() {
        let raw = r#"{"name":"Old","backing":"squared","questions":[{"id":"q","text":"1+1","height":280,"result":{"verdict":"correct","reading":"2","note":"","by":"self","stale":false},"replies":[]}],
            "marks":[{"kind":"stroke","id":"a","row":"q","author":"student","color":"pink","size":4,"points":[[1,2,0.5]]},
            {"kind":"label","id":"b","row":"q","author":"teacher","tag":"check","color":"white","size":30,"x":1,"y":2,"text":"hi"},
            {"kind":"stroke","row":"q","size":4,"points":[["a",1]]},
            {"kind":"wipe","id":"c","row":"gone","author":"student","size":40,"points":[[1,2,0.5]]}]}"#;
        let board = parse_board(raw).unwrap();
        assert_eq!((board.backing, board.marks.len()), (Backing::Squared, 2));
        assert_eq!(board.questions[0].marking.as_ref().unwrap().by, MarkedBy::Student);
    }
}
