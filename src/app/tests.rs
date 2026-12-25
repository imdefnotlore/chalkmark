use super::jobs::News;
use super::*;
use crate::board::store::parse_board;
use crate::board::types::{Shape, Verdict};
use crate::link::server::Request;
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::{Value, json};
use tokio::sync::oneshot;

const SAMPLE: &str = include_str!("../../assets/sample.json");

fn open(store: Store) -> Harness<'static, App> {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let mut harness = Harness::builder()
        .with_size(vec2(1440.0, 810.0))
        .with_pixels_per_point(1.25)
        .with_max_steps(40)
        .build_eframe(|cc| App::new(&cc.egui_ctx, runtime, store, Settings::default()));
    harness.run_steps(2);
    harness
}

fn sample() -> Store {
    let mut store = Store::default();
    store.insert_board(parse_board(SAMPLE).unwrap());
    store
}

fn picture(harness: &mut Harness<'static, App>, name: &str) {
    if let Some(folder) = std::env::var_os("CHALKMARK_SHOTS") {
        harness.run_steps(12);
        harness.render().unwrap().save(PathBuf::from(folder).join(format!("{name}.png"))).unwrap();
    }
}

fn drag(harness: &mut Harness<'static, App>, points: &[[f32; 2]]) {
    let at = |[x, y]: [f32; 2]| pos2(x, y);
    harness.hover_at(at(points[0]));
    harness.step();
    harness.drag_at(at(points[0]));
    harness.step();
    for pair in points.windows(2) {
        for i in 1..=8 {
            harness.hover_at(at(pair[0]).lerp(at(pair[1]), i as f32 / 8.0));
            harness.step();
        }
    }
    harness.drop_at(at(points[points.len() - 1]));
    harness.run_steps(2);
}

fn remote(
    harness: &mut Harness<'static, App>,
    tool: &str,
    input: Value,
) -> oneshot::Receiver<Result<crate::claude::desk::Outcome, String>> {
    let (reply, answer) = oneshot::channel();
    harness.state().post.send(News::Remote(Request { tool: tool.into(), input, reply })).unwrap();
    harness.run_steps(2);
    answer
}

#[test]
fn draws_undoes_and_rubs_out() {
    let mut harness = open(Store::default());
    drag(&mut harness, &[[300.0, 420.0], [400.0, 420.0], [400.0, 500.0]]);
    let marks = harness.state().store.board().marks.clone();
    let Shape::Stroke { points, .. } = &marks[0].shape else { panic!() };
    assert_eq!(marks.len(), 1);
    assert!(points.len() > 10);
    picture(&mut harness, "drawn");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run_steps(2);
    assert!(harness.state().store.board().marks.is_empty());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    harness.key_press(Key::E);
    harness.run_steps(2);
    drag(&mut harness, &[[350.0, 380.0], [350.0, 460.0]]);
    assert_eq!(harness.state().store.board().marks.len(), 2);
}

#[test]
fn writes_questions_and_types_working() {
    let mut harness = open(Store::default());
    harness.state().ctx.memory_mut(|m| m.request_focus(Id::unique("add question")));
    harness.run_steps(2);
    harness.event(Event::Text("Solve x^2 = 9".into()));
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert_eq!(harness.state().store.board().questions[0].text, "Solve x² = 9");
    harness.state_mut().tool = Tool::Text;
    drag(&mut harness, &[[120.0, 220.0], [121.0, 220.0]]);
    harness.event(Event::Text("x = 3".into()));
    harness.run_steps(2);
    picture(&mut harness, "typing");
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    let board = harness.state().store.board().clone();
    assert_eq!(board.typed_work(&board.questions[0].id), ["x = 3"]);
}

#[test]
fn opens_every_panel() {
    let mut harness = open(sample());
    picture(&mut harness, "board");
    for (name, panel) in [
        ("Maths", Panel::Maths),
        ("Graph", Panel::Graph),
        ("Timer", Panel::Timer),
        ("Board", Panel::Board),
        ("Save", Panel::Save),
        ("All pages", Panel::Pages),
    ] {
        harness.get_by_label(name).click();
        harness.run_steps(4);
        assert!(harness.state().panel == Some(panel), "{name}");
        picture(&mut harness, name);
    }
    harness.state_mut().panel = Some(Panel::Claude);
    harness.run_steps(4);
    picture(&mut harness, "Connect");
}

#[test]
fn draws_a_graph() {
    let mut harness = open(Store::default());
    harness.get_by_label("Graph").click();
    harness.run_steps(4);
    harness.get_by_label("Draw it on the board").click();
    harness.run_steps(3);
    assert!(harness.state().store.board().marks.len() > 4);
    picture(&mut harness, "graph drawn");
}

#[test]
fn hands_requests_to_claude_desktop() {
    let mut harness = open(sample());
    let mut waiting = remote(&mut harness, "next_request", json!({}));
    assert!(waiting.try_recv().is_err());
    let question = harness.state().store.board().questions[2].id.clone();
    harness.state_mut().ask(&question, crate::claude::desk::Job::Check, String::new(), None);
    let request: Value = serde_json::from_str(&waiting.try_recv().unwrap().unwrap().text).unwrap();
    assert_eq!((request["request"].as_str(), request["question"].as_u64()), (Some("mark"), Some(3)));
    harness.run_steps(3);
    picture(&mut harness, "looking");
    let mut look = remote(&mut harness, "look_at_question", json!({ "question": 3 }));
    assert!(look.try_recv().unwrap().unwrap().picture.is_some());
    let input = json!({ "question": 3, "reading": "F = 12 N", "verdict": "partly", "note": "Check the units.", "drawings": [] });
    let mut marked = remote(&mut harness, "mark_question", input);
    assert!(marked.try_recv().unwrap().is_ok());
    assert!(!harness.state().jobs.busy(Some(&question)));
    let marking = harness.state().store.board().question(&question).unwrap().marking.clone().unwrap();
    assert_eq!(marking.verdict, Verdict::Partly);
}

#[test]
fn chats_through_claude_desktop() {
    let mut harness = open(Store::default());
    let mut waiting = remote(&mut harness, "next_request", json!({}));
    harness.state_mut().side = Side::Chat;
    harness.run_steps(3);
    picture(&mut harness, "chat empty");
    harness.state_mut().chat.input = "Give me 2 questions on gravitation".into();
    harness.state_mut().send_chat();
    assert!(waiting.try_recv().unwrap().unwrap().text.contains("gravitation"));
    let questions = json!({ "questions": [
        "Find the force between two 5 kg masses 2 m apart. (G = 6.67 × 10⁻¹¹ N m² kg⁻²)",
        "At what height above the Earth is g half of its value at the surface? Take R = 6400 km.",
    ] });
    assert!(remote(&mut harness, "add_questions", questions).try_recv().unwrap().is_ok());
    remote(
        &mut harness,
        "reply_in_chat",
        json!({ "text": "Two questions are up. Start with the first one: write down what you know." }),
    );
    assert!(!harness.state().jobs.busy(None));
    assert_eq!(harness.state().store.board().questions.len(), 2);
    picture(&mut harness, "chat");
}

fn set_backdrop(harness: &mut Harness<'static, App>, path: PathBuf) -> bool {
    harness.state_mut().settings.picture = Some(path);
    harness.state_mut().toast = None;
    harness.state_mut().load_backdrop();
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        harness.step();
        if harness.state().toast.is_some() {
            return false;
        }
        if harness.state().backdrop.as_ref().is_some_and(Backdrop::showing) {
            return true;
        }
    }
    false
}

#[test]
fn shows_your_own_background() {
    let folder = std::env::temp_dir().join(format!("chalkmark-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let paint = |color| image::RgbaImage::from_pixel(64, 36, image::Rgba(color));
    let (still, moving, broken) = (folder.join("still.png"), folder.join("moving.gif"), folder.join("broken.png"));
    paint([30, 90, 70, 255]).save(&still).unwrap();
    let mut gif = image::codecs::gif::GifEncoder::new(std::fs::File::create(&moving).unwrap());
    let frames = [[30, 90, 70, 255], [90, 30, 70, 255]].map(|color| image::Frame::new(paint(color)));
    gif.encode_frames(frames).unwrap();
    drop(gif);
    std::fs::write(&broken, "not a picture").unwrap();
    let mut harness = open(sample());
    assert!(set_backdrop(&mut harness, still));
    assert!(set_backdrop(&mut harness, moving));
    assert!(!set_backdrop(&mut harness, broken));
    assert!(!set_backdrop(&mut harness, folder.join("missing.png")));
    harness.state_mut().backdrop = None;
    if let Some(own) = std::env::var_os("CHALKMARK_BACKDROPS") {
        for path in std::env::split_paths(&own) {
            assert!(set_backdrop(&mut harness, path.clone()), "{}", path.display());
            picture(&mut harness, &format!("on {}", path.extension().unwrap().to_string_lossy()));
        }
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn scrolls_the_board() {
    let mut harness = open(sample());
    harness.hover_at(pos2(500.0, 400.0));
    harness.step();
    harness.key_press(Key::PageDown);
    harness.run_steps(2);
    let lower = harness.state().scroll;
    assert!(lower > 100.0);
    harness.event(Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: vec2(0.0, 200.0),
        phase: eframe::egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: eframe::egui::MouseWheelSource::Unknown,
    });
    harness.run_steps(20);
    assert!(harness.state().scroll < lower);
    harness.state_mut().scroll = 1e9;
    harness.run_steps(2);
    assert!(harness.state().scroll < 3000.0);
}

#[test]
fn opens_a_saved_copy() {
    let mut harness = open(sample());
    let path = std::env::temp_dir().join(format!("chalkmark-copy-{}.json", std::process::id()));
    let before = harness.state().store.board().clone();
    std::fs::write(&path, serde_json::to_vec(before.as_ref()).unwrap()).unwrap();
    harness.state_mut().store = Store::default();
    harness.state_mut().open_copy(&path);
    harness.run_steps(2);
    let after = harness.state().store.board().clone();
    assert_eq!((after.questions.len(), after.marks.len()), (before.questions.len(), before.marks.len()));
    std::fs::write(&path, "nope").unwrap();
    harness.state_mut().open_copy(&path);
    assert!(harness.state().toast.is_some());
    let _ = std::fs::remove_file(path);
}
