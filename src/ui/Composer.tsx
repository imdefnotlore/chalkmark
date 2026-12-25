import { X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useConnected } from "../bridge/bridge";
import { readWorksheet, setQuestions, TeacherError, type Picture } from "../teacher/client";
import type { Settings } from "../teacher/settings";
import { splitQuestions, tidyMaths } from "../tools/tidy";

type Way = "write" | "photo" | "topic";
const WAYS: [Way, string][] = [
  ["write", "Write them"],
  ["photo", "From a photo"],
  ["topic", "Set me some"],
];

async function shrink(file: File): Promise<Picture> {
  const bitmap = await createImageBitmap(file);
  const scale = Math.min(1, 2200 / Math.max(bitmap.width, bitmap.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(bitmap.width * scale);
  canvas.height = Math.round(bitmap.height * scale);
  canvas.getContext("2d")!.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  return { type: "image/jpeg", data: canvas.toDataURL("image/jpeg", 0.9).split(",")[1] };
}

export function Composer({
  first,
  settings,
  onAdd,
  onClose,
  onNeedKey,
}: {
  first: boolean;
  settings: Settings;
  onAdd: (questions: string[]) => void;
  onClose: () => void;
  onNeedKey: () => void;
}) {
  const [way, setWay] = useState<Way>("write");
  const [text, setText] = useState("");
  const [topic, setTopic] = useState("");
  const [count, setCount] = useState(5);
  const [difficulty, setDifficulty] = useState("medium");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<{ text: string; needsKey: boolean } | null>(null);
  const viaDesktop = useConnected() && !settings.key;
  const alive = useRef(true);
  const questions = splitQuestions(text);

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  async function fetchQuestions(work: () => Promise<string[]>, none: string) {
    setBusy(true);
    setProblem(null);
    try {
      const found = (await work()).map((q) => tidyMaths(q).trim()).filter(Boolean);
      if (!alive.current) return;
      if (!found.length) setProblem({ text: none, needsKey: false });
      else {
        setText(found.map((q) => q.replace(/\s*\n\s*/g, " ")).join("\n"));
        setWay("write");
      }
    } catch (error) {
      if (!alive.current) return;
      setProblem(
        error instanceof TeacherError
          ? { text: error.message, needsKey: error.needsKey }
          : { text: "That picture couldn't be opened. Try a JPG or PNG.", needsKey: false },
      );
    } finally {
      if (alive.current) setBusy(false);
    }
  }

  return (
    <section className="composer" aria-label="Add questions" onKeyDown={(event) => event.key === "Escape" && !first && onClose()}>
      <div className="composer-head">
        <h1>{first ? "What are you working on?" : "Add questions"}</h1>
        {!first && (
          <button type="button" className="plain" aria-label="Close" onClick={onClose}>
            <X size={20} />
          </button>
        )}
      </div>
      <div className="ways" role="group" aria-label="How to add questions">
        {WAYS.map(([id, name]) => (
          <button key={id} type="button" aria-pressed={way === id} disabled={busy} onClick={() => { setWay(id); setProblem(null); }}>
            {name}
          </button>
        ))}
      </div>

      {way === "write" && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (questions.length) onAdd(questions);
          }}
        >
          <label className="field">
            One question on each line
            <textarea
              autoFocus
              rows={5}
              value={text}
              placeholder={"Solve 3x + 5 = 20\nWhat is ¾ of 64?\nFind the area of a circle with radius 7 cm"}
              onChange={(event) => setText(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && (event.ctrlKey || event.metaKey) && questions.length) onAdd(questions);
              }}
            />
          </label>
          <button type="submit" className="red" disabled={!questions.length}>
            {questions.length > 1 ? `Put ${questions.length} questions on the board` : "Put it on the board"}
          </button>
        </form>
      )}

      {viaDesktop && way !== "write" && (
        <p className="ask-claude">
          {way === "photo" ? "Attach the photo in your Claude chat and say:" : "Say this in your Claude chat:"}
          <strong>{way === "photo" ? "Put these questions on my Chalkmark board" : "Put 5 questions about adding fractions on my Chalkmark board"}</strong>
          They'll appear here.
        </p>
      )}

      {!viaDesktop && way === "photo" && (
        <div>
          <label className="drop" data-busy={busy}>
            <strong>{busy ? "Reading the page…" : "Choose a photo of your worksheet"}</strong>
            <span>You can check the questions before they go on the board.</span>
            <input
              type="file"
              accept="image/*"
              disabled={busy}
              onChange={(event) => {
                const file = event.target.files?.[0];
                event.target.value = "";
                if (file) {
                  fetchQuestions(
                    async () => readWorksheet(settings, await shrink(file)),
                    "No questions found in that photo. Try a sharper one with the page filling the frame.",
                  );
                }
              }}
            />
          </label>
        </div>
      )}

      {!viaDesktop && way === "topic" && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (topic.trim()) {
              fetchQuestions(() => setQuestions(settings, topic.trim(), count, difficulty), "No questions came back. Try naming the topic another way.");
            }
          }}
        >
          <label className="field">
            Topic
            <input autoFocus value={topic} placeholder="Adding fractions" onChange={(event) => setTopic(event.target.value)} />
          </label>
          <div className="pair">
            <label className="field">
              How many
              <select value={count} onChange={(event) => setCount(Number(event.target.value))}>
                {[3, 5, 8, 10].map((n) => <option key={n}>{n}</option>)}
              </select>
            </label>
            <label className="field">
              How hard
              <select value={difficulty} onChange={(event) => setDifficulty(event.target.value)}>
                <option value="easy">Easy</option>
                <option value="medium">Medium</option>
                <option value="hard">Hard</option>
                <option value="mixed difficulty">Mixed</option>
              </select>
            </label>
          </div>
          <button type="submit" className="red" disabled={busy || !topic.trim()}>
            {busy ? "Writing questions…" : "Write the questions"}
          </button>
        </form>
      )}

      {problem && (
        <p className="problem" role="alert">
          {problem.text}{" "}
          {problem.needsKey && <button type="button" className="link" onClick={onNeedKey}>Open settings</button>}
        </p>
      )}
    </section>
  );
}
