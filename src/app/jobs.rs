use super::column::Speaker;
use super::{App, Panel, Side};
use crate::board::types::ReplyKind;
use crate::claude::desk::{Asked, Job, Outcome};
use crate::claude::talk::{self, Event, Talk};
use crate::link::server::Request;
use crate::link::{FOCUS, NEXT};
use anthropic::types::beta::messages::{BetaContentBlockParam, BetaMessageParam};
use eframe::egui::{Context, ViewportCommand};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

const PAPER_LIMIT: usize = 20 * 1024 * 1024;
const COPY: &str = "Write every question from this paper on the board, in order.";

pub enum News {
    Talk { run: u64, event: Event },
    Done { run: u64, result: Result<Vec<BetaMessageParam>, String> },
    Remote(Request),
    Closed(String),
}

struct Running {
    run: u64,
    board: String,
    question: Option<String>,
    task: Option<AbortHandle>,
}

#[derive(Default)]
pub struct Jobs {
    next: u64,
    running: Vec<Running>,
    queue: VecDeque<Outcome>,
    waiter: Option<oneshot::Sender<Result<Outcome, String>>>,
    polled: Option<Instant>,
}

#[derive(Clone)]
pub struct Paper {
    pub name: String,
    bytes: Arc<Vec<u8>>,
    pdf: bool,
}

pub fn listen(runtime: &tokio::runtime::Runtime, post: Sender<News>, ctx: Context) {
    runtime.spawn(async move {
        let (requests, closing, window) = (post.clone(), post, ctx.clone());
        let send = move |request| {
            let _ = requests.send(News::Remote(request));
            window.request_repaint();
        };
        if let Err(error) = crate::link::server::listen(send).await {
            let _ = closing.send(News::Closed(format!("Claude desktop can't reach the board: {error}")));
            ctx.request_repaint();
        }
    });
}

impl Jobs {
    pub fn desktop_on(&self) -> bool {
        self.waiter.as_ref().is_some_and(|waiter| !waiter.is_closed())
            || self.polled.is_some_and(|at| at.elapsed() < Duration::from_secs(60))
    }

    pub fn busy(&self, question: Option<&str>) -> bool {
        self.running.iter().any(|job| job.question.as_deref() == question)
    }

    fn hand_over(&mut self) {
        while let Some(outcome) = self.queue.pop_front() {
            let Some(waiter) = self.waiter.take() else {
                self.queue.push_front(outcome);
                return;
            };
            if let Err(Ok(outcome)) = waiter.send(Ok(outcome)) {
                self.queue.push_front(outcome);
            }
        }
    }
}

impl App {
    fn begin(&mut self, question: Option<String>) -> u64 {
        self.jobs.next += 1;
        let run = self.jobs.next;
        self.jobs.running.push(Running { run, board: self.store.board().id.clone(), question, task: None });
        run
    }

    pub(super) fn stop(&mut self, question: Option<&str>) {
        self.jobs.running.retain(|job| {
            let ours = job.question.as_deref() == question;
            if let (true, Some(task)) = (ours, &job.task) {
                task.abort();
            }
            !ours
        });
    }

    fn ready(&mut self) -> bool {
        let ready = self.key.is_some() || self.jobs.desktop_on();
        if !ready {
            self.panel = Some(Panel::Claude);
            self.say("Connect Claude first: use the desktop app or add a key.");
        }
        ready
    }

    fn talk(
        &mut self,
        run: u64,
        history: Vec<BetaMessageParam>,
        content: Vec<BetaContentBlockParam>,
        stop: Option<&'static str>,
    ) {
        let talk = Talk {
            model: self.settings.model.clone(),
            level: self.settings.level.clone(),
            history,
            content,
            stop_after: stop,
        };
        let key = self.key.clone().unwrap_or_default();
        let (events, done) = (self.post.clone(), self.post.clone());
        let (window, last) = (self.ctx.clone(), self.ctx.clone());
        let task = self.runtime.spawn(async move {
            let send = move |event| {
                let _ = events.send(News::Talk { run, event });
                window.request_repaint();
            };
            let result = talk::with_key(key, talk, send).await;
            let _ = done.send(News::Done { run, result });
            last.request_repaint();
        });
        if let Some(job) = self.jobs.running.iter_mut().find(|job| job.run == run) {
            job.task = Some(task.abort_handle());
        }
    }

    pub(super) fn ask(&mut self, id: &str, job: Job, words: String, reading: Option<String>) {
        self.commit_typing();
        if self.jobs.busy(Some(id)) || !self.ready() {
            return;
        }
        let Some(at) = self.store.board().questions.iter().position(|question| question.id == id) else { return };
        let number = at + 1;
        let (request, stop) = match job {
            Job::Check => ("mark", "mark_question"),
            Job::Teach(ReplyKind::Hint) => ("hint", "teach_on_board"),
            Job::Teach(ReplyKind::Explain) => ("explain", "teach_on_board"),
            Job::Teach(ReplyKind::Answer) => ("ask", "teach_on_board"),
        };
        self.desk.asked.insert(id.to_owned(), Asked { job, words: words.clone(), reading: reading.clone() });
        if self.key.is_none() {
            let text =
                json!({ "request": request, "question": number, "words": words, "student_says_they_wrote": reading });
            self.jobs.queue.push_back(Outcome { text: text.to_string(), picture: None });
            self.begin(Some(id.to_owned()));
            self.jobs.hand_over();
            return;
        }
        let look = match self.desk.look(&self.store, &super::measure(&self.ctx), number) {
            Ok(look) => look,
            Err(error) => return self.say(error),
        };
        let mut text = match job {
            Job::Check => format!("Mark question {number}."),
            Job::Teach(ReplyKind::Hint) => format!("Give a hint for question {number}."),
            Job::Teach(ReplyKind::Explain) => format!("Show the student on the board how to do question {number}."),
            Job::Teach(ReplyKind::Answer) => {
                format!("The student asks this about question {number}, so answer it on the board: {words}")
            }
        };
        if let Some(reading) = reading {
            text.push_str(&format!(" The student says you misread it and that this is what they wrote: {reading}"));
        }
        let text = format!("{text}\nThis is the last look at it: {}", look.text);
        let picture = look.picture.map(|bytes| talk::image_block(bytes).into());
        let content = picture.into_iter().chain([text.as_str().into()]).collect();
        let run = self.begin(Some(id.to_owned()));
        self.talk(run, Vec::new(), content, Some(stop));
    }

    pub(super) fn attach(&mut self, path: &Path) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let pdf = path.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("pdf"));
        let bytes = std::fs::read(path).map_err(|error| format!("{name} couldn't be opened: {error}"));
        let bytes = bytes.and_then(|bytes| if pdf { Ok(bytes) } else { crate::picture::photo(&bytes) });
        match bytes {
            Ok(bytes) if bytes.len() > PAPER_LIMIT => self.say(format!("{name} is too big. Keep papers under 20 MB.")),
            Ok(bytes) => {
                self.chat.papers.push(Paper { name, bytes: Arc::new(bytes), pdf });
                self.side = Side::Chat;
            }
            Err(error) => self.say(error),
        }
    }

    pub(super) fn send_chat(&mut self) {
        let mut text = self.chat.input.trim().to_owned();
        if self.jobs.busy(None) || (text.is_empty() && self.chat.papers.is_empty()) || !self.ready() {
            return;
        }
        if self.key.is_none() && self.chat.papers.iter().any(|paper| paper.pdf) {
            self.say("Drop the PDF into your Claude desktop chat instead. Photos can be sent from here.");
            return;
        }
        if text.is_empty() {
            text = COPY.into();
        }
        self.commit_typing();
        self.chat.input.clear();
        let papers = std::mem::take(&mut self.chat.papers);
        let names: Vec<_> = papers.iter().map(|paper| paper.name.as_str()).collect();
        let shown = if names.is_empty() { text.clone() } else { format!("{}\n{text}", names.join(", ")) };
        self.chat.add(Speaker::Student, shown);
        let run = self.begin(None);
        if self.key.is_none() {
            for paper in &papers {
                let note = json!({ "request": "paper", "words": text });
                let picture = Some(paper.bytes.to_vec());
                self.jobs.queue.push_back(Outcome { text: note.to_string(), picture });
            }
            if papers.is_empty() {
                let note = json!({ "request": "chat", "words": text });
                self.jobs.queue.push_back(Outcome { text: note.to_string(), picture: None });
            }
            self.jobs.hand_over();
            return;
        }
        let blocks = papers.iter().map(|paper| -> BetaContentBlockParam {
            let bytes = paper.bytes.to_vec();
            if paper.pdf { talk::pdf_block(bytes).into() } else { talk::image_block(bytes).into() }
        });
        let content = blocks.chain([text.as_str().into()]).collect();
        self.chat.sent = Some((text, papers));
        self.talk(run, self.chat.history.clone(), content, None);
    }

    fn run_tool(&mut self, tool: &str, input: Value) -> Result<Outcome, String> {
        let measure = super::measure(&self.ctx);
        let before = self.store.board().questions.len();
        let result = self.desk.run(&mut self.store, measure, tool, input);
        let added = self.store.board().questions.len().saturating_sub(before);
        if added > 0 && result.is_ok() {
            let text = if added == 1 {
                "Wrote 1 question on the board.".into()
            } else {
                format!("Wrote {added} questions on the board.")
            };
            self.chat.add(Speaker::Note, text);
        }
        result
    }

    pub(super) fn hear(&mut self, ctx: &Context) {
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::Talk { run, event } => self.talk_event(run, event),
                News::Done { run, result } => self.talk_done(run, result),
                News::Remote(request) => self.remote(ctx, request),
                News::Closed(error) => self.say(error),
            }
        }
    }

    fn talk_event(&mut self, run: u64, event: Event) {
        let Some(job) = self.jobs.running.iter().find(|job| job.run == run) else { return };
        let (chat, here) = (job.question.is_none(), job.board == self.store.board().id);
        match event {
            Event::Words(words) if chat => self.chat.stream(&words),
            Event::Words(_) => {}
            Event::Tool { name, input, reply } => {
                let result = if here {
                    self.run_tool(&name, input)
                } else {
                    Err("The student has turned to another page. Stop here and tell them.".into())
                };
                let _ = reply.send(result);
            }
        }
    }

    fn talk_done(&mut self, run: u64, result: Result<Vec<BetaMessageParam>, String>) {
        let Some(at) = self.jobs.running.iter().position(|job| job.run == run) else { return };
        let job = self.jobs.running.remove(at);
        let chat = job.question.is_none();
        match result {
            Ok(history) if chat => {
                self.chat.history = history;
                self.chat.sent = None;
            }
            Ok(_) => {}
            Err(error) if chat => {
                self.chat.add(Speaker::Note, error);
                if let Some((text, papers)) = self.chat.sent.take() {
                    self.chat.papers.splice(0..0, papers);
                    if self.chat.input.is_empty() && text != COPY {
                        self.chat.input = text;
                    }
                }
            }
            Err(error) => self.say(error),
        }
    }

    fn remote(&mut self, ctx: &Context, Request { tool, input, reply }: Request) {
        if tool == NEXT {
            self.jobs.polled = Some(Instant::now());
            self.jobs.waiter = Some(reply);
            self.jobs.hand_over();
            return;
        }
        let result = match tool.as_str() {
            FOCUS => {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                Ok(Outcome::default())
            }
            "reply_in_chat" => {
                self.stop(None);
                let text = input["text"].as_str().unwrap_or_default().trim().to_owned();
                self.chat.add(Speaker::Claude, text);
                self.side = Side::Chat;
                Ok(Outcome { text: "Sent.".into(), picture: None })
            }
            _ => {
                self.jobs.polled = self.jobs.polled.map(|_| Instant::now());
                let at = input["question"].as_u64().unwrap_or(0) as usize;
                let id = at.checked_sub(1).and_then(|at| self.store.board().questions.get(at)).map(|q| q.id.clone());
                let result = self.run_tool(&tool, input);
                if result.is_ok() && matches!(tool.as_str(), "mark_question" | "teach_on_board") {
                    self.stop(id.as_deref());
                }
                result
            }
        };
        let _ = reply.send(result);
    }
}
