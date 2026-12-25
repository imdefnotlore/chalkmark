import { ArrowDown, ArrowUp, Check, Eraser, MoreHorizontal, Pencil, Trash2, Volume2, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { Row } from "../board/layout";
import type { View } from "../board/render";
import type { Board, Question, Verdict } from "../board/types";
import { useWatching } from "../bridge/bridge";
import { actions, getState } from "../store";
import type { Teacher } from "../teacher/useTeacher";
import { Popover } from "./Popover";

const VERDICTS: Record<Verdict, string> = {
  correct: "Correct",
  partly: "Nearly",
  wrong: "Not right yet",
  unreadable: "Can't read it",
  blank: "No answer yet",
};

const KEEP_VISIBLE = 170;

const WORKING = {
  check: "Marking your work…",
  hint: "Thinking of a hint…",
  explain: "Writing on the board…",
  answer: "Writing on the board…",
};

interface Props {
  board: Board;
  rows: Row[];
  view: View;
  active: string;
  teacher: Teacher;
  onGo: (id: string) => void;
  onEdit: (id: string) => void;
  onScroll: (by: number) => void;
  onNeedKey: () => void;
}

export function MarkColumn({ board, rows, view, active, teacher, onGo, onEdit, onScroll, onNeedKey }: Props) {
  const track = useRef<HTMLDivElement>(null);
  const marked = board.questions.filter((q) => q.result && !q.result.stale);
  const right = marked.filter((q) => q.result!.verdict === "correct").length;
  const questionRows = rows.filter((row) => row.question);
  const shown = questionRows.some((row) => row.id === active) ? active : questionRows[0]?.id;

  useEffect(() => {
    const element = track.current!;
    const wheel = (event: WheelEvent) => {
      const entry = (event.target as HTMLElement).closest<HTMLElement>(".entry-body");
      if (entry && entry.scrollHeight > entry.clientHeight + 1) {
        const atEnd = event.deltaY > 0 ? entry.scrollTop + entry.clientHeight >= entry.scrollHeight - 1 : entry.scrollTop <= 0;
        if (!atEnd) return;
      }
      event.preventDefault();
      onScroll(event.deltaY * (event.deltaMode === 1 ? 32 : 1));
    };
    element.addEventListener("wheel", wheel, { passive: false });
    return () => element.removeEventListener("wheel", wheel);
  }, [onScroll]);

  return (
    <aside className="marks" aria-label="Marking">
      <div className="marks-head">
        <h2 className="sr">Marking</h2>
        <p className="score" aria-live="polite">
          {marked.length ? `${right} of ${board.questions.length} correct` : "Nothing marked yet"}
        </p>
        <button type="button" className="red" disabled={!board.questions.length} onClick={teacher.checkAll}>
          Mark all
        </button>
      </div>
      {questionRows.length > 1 && (
        <nav className="jump" aria-label="Questions">
          {questionRows.map((row) => (
            <button
              key={row.id}
              type="button"
              data-verdict={row.question!.result?.stale ? undefined : row.question!.result?.verdict}
              aria-current={row.id === shown}
              aria-label={`Question ${row.index + 1}${row.question!.result ? `, ${VERDICTS[row.question!.result.verdict]}` : ""}`}
              onClick={() => onGo(row.id)}
            >
              {row.index + 1}
            </button>
          ))}
        </nav>
      )}
      <div className="track" ref={track}>
        {!questionRows.length && (
          <p className="track-empty">Your marks show up here, beside each question.</p>
        )}
        {questionRows.map((row) => {
          const top = (row.top - view.y) * view.scale;
          const height = row.height * view.scale;
          const pinned = Math.max(top, Math.min(0, top + height - KEEP_VISIBLE));
          return (
          <div
            key={row.id}
            className="entry"
            data-active={row.id === shown}
            style={{ "--top": `${pinned}px`, "--height": `${top + height - pinned}px` } as React.CSSProperties}
            onFocus={(event) => {
              if (!event.currentTarget.matches(":focus-within")) return;
              const box = event.currentTarget.getBoundingClientRect();
              const area = track.current!.getBoundingClientRect();
              track.current!.scrollTop = 0;
              if (box.bottom < area.top + 40 || box.top > area.bottom - 40) onGo(row.id);
            }}
          >
            <Entry row={row} question={row.question!} last={row.index === questionRows.length - 1} teacher={teacher} onEdit={onEdit} onNeedKey={onNeedKey} />
          </div>
          );
        })}
      </div>
    </aside>
  );
}

function speak(text: string) {
  speechSynthesis.cancel();
  speechSynthesis.speak(new SpeechSynthesisUtterance(text));
}

function Entry({
  row,
  question,
  last,
  teacher,
  onEdit,
  onNeedKey,
}: {
  row: Row;
  question: Question;
  last: boolean;
  teacher: Teacher;
  onEdit: (id: string) => void;
  onNeedKey: () => void;
}) {
  const [asking, setAsking] = useState(false);
  const [asked, setAsked] = useState("");
  const [correcting, setCorrecting] = useState<string | null>(null);
  const watching = useWatching();
  const job = teacher.jobs[question.id];
  const problem = teacher.problems[question.id];
  const { result } = question;
  const spoken = [result?.note, question.replies.at(-1)?.text].filter(Boolean).join(" ");

  const setSelf = (verdict: Verdict) =>
    actions.setResult(getState().board.id, question.id, { verdict, reading: "", note: "", by: "self", stale: false });

  return (
    <section className="entry-body" aria-label={`Question ${row.index + 1}`}>
      <div className="entry-head" data-verdict={result?.stale ? "stale" : result?.verdict}>
        <Tick verdict={result && !result.stale ? result.verdict : null} />
        <h3>
          {result ? (result.stale ? "Changed since marking" : VERDICTS[result.verdict]) : `Question ${row.index + 1}`}
          {result?.by === "self" && !result.stale && <small>marked by you</small>}
        </h3>
        {spoken && (
          <button type="button" className="plain" aria-label="Read it aloud" title="Read it aloud" onClick={() => speak(spoken)}>
            <Volume2 size={17} />
          </button>
        )}
        <Popover label={`More for question ${row.index + 1}`} className="right" trigger={<MoreHorizontal size={18} />}>
          {(close) => (
            <div className="menu">
              <button type="button" onClick={() => { close(); onEdit(question.id); }}><Pencil size={16} />Edit the question</button>
              <button type="button" onClick={() => { setSelf("correct"); close(); }}><Check size={16} />I got it right</button>
              <button type="button" onClick={() => { setSelf("wrong"); close(); }}><X size={16} />I got it wrong</button>
              <button type="button" disabled={row.index === 0} onClick={() => { actions.moveQuestion(question.id, -1); close(); }}><ArrowUp size={16} />Move up</button>
              <button type="button" disabled={last} onClick={() => { actions.moveQuestion(question.id, 1); close(); }}><ArrowDown size={16} />Move down</button>
              <button type="button" onClick={() => { actions.clearRow(question.id); close(); }}><Eraser size={16} />Rub out all the working</button>
              <button type="button" onClick={() => { actions.removeQuestion(question.id); close(); }}><Trash2 size={16} />Remove the question</button>
            </div>
          )}
        </Popover>
      </div>

      {result?.reading && correcting === null && (
        <p className="reading">
          I read: <q>{result.reading}</q>{" "}
          <button type="button" className="link" onClick={() => setCorrecting(result.reading)}>
            Not what I wrote
          </button>
        </p>
      )}
      {correcting !== null && (
        <form
          className="ask"
          onSubmit={(event) => {
            event.preventDefault();
            if (!correcting.trim()) return;
            teacher.check(question.id, correcting.trim());
            setCorrecting(null);
          }}
        >
          <label className="field">
            What does it say?
            <textarea autoFocus rows={2} value={correcting} onChange={(event) => setCorrecting(event.target.value)} />
          </label>
          <div className="buttons">
            <button type="submit" className="red">Mark again</button>
            <button type="button" className="quiet" onClick={() => setCorrecting(null)}>Cancel</button>
          </div>
        </form>
      )}
      {result?.note && <p>{result.note}</p>}
      {question.replies.map((reply) => (
        <div key={reply.id} className="reply">
          <h4>{reply.kind === "hint" ? "Hint" : reply.kind === "explain" ? "How it works" : reply.asked}</h4>
          <p>{reply.text}</p>
        </div>
      ))}

      <div aria-live="polite">
        {job && !job.desktop && <p className="working">{WORKING[job.job]}</p>}
        {job?.desktop && (
          <p className={watching ? "working" : "waiting"}>
            {watching ? "Claude has it…" : "Sent. In the Claude app, say “watch my Chalkmark board”."}{" "}
            <button type="button" className="link" onClick={() => teacher.stop(question.id)}>Stop</button>
          </p>
        )}
        {problem && (
          <p className="problem">
            {problem.text}{" "}
            {problem.needsKey && (
              <button type="button" className="link" onClick={onNeedKey}>
                Open settings
              </button>
            )}
          </p>
        )}
      </div>

      {asking ? (
        <form
          className="ask"
          onSubmit={async (event) => {
            event.preventDefault();
            if (!asked.trim()) return;
            setAsking(false);
            if (await teacher.respond(question.id, "answer", asked.trim())) setAsked("");
            else setAsking(true);
          }}
        >
          <label className="field">
            Ask the teacher
            <textarea autoFocus rows={2} value={asked} placeholder="Why do you flip the second fraction?" onChange={(event) => setAsked(event.target.value)} />
          </label>
          <div className="buttons">
            <button type="submit" className="red" disabled={!!job}>Ask</button>
            <button type="button" className="quiet" onClick={() => setAsking(false)}>Cancel</button>
          </div>
        </form>
      ) : (
        <div className="buttons">
          <button type="button" className="red" disabled={!!job} onClick={() => teacher.check(question.id)}>
            {result ? "Mark again" : "Mark it"}
          </button>
          <button type="button" className="quiet" disabled={!!job} onClick={() => teacher.respond(question.id, "hint", "Give me a hint.")}>Hint</button>
          <button type="button" className="quiet" disabled={!!job} onClick={() => teacher.respond(question.id, "explain", "Explain how to do this question, step by step, on the board.")}>Show me</button>
          <button type="button" className="quiet" disabled={!!job} onClick={() => setAsking(true)}>Ask</button>
        </div>
      )}
    </section>
  );
}

function Tick({ verdict }: { verdict: Verdict | null }) {
  if (!verdict || verdict === "blank" || verdict === "unreadable") return null;
  const path =
    verdict === "correct" ? "M4 17l7 8L27 5" : verdict === "wrong" ? "M6 6l19 20M25 5L6 26" : "M3 18c4-8 8-8 12-3s8 5 12-3";
  return (
    <svg className="tick" viewBox="0 0 30 30" width="30" height="30" aria-hidden="true">
      <path key={verdict} d={path} pathLength={1} />
    </svg>
  );
}
