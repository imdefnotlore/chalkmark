import { X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { BOARD_WIDTH, MARGIN, type Row } from "../board/layout";
import { labelBox } from "../board/render";
import type { ChalkColor, Mark } from "../board/types";
import { actions, getState, uid } from "../store";
import { evaluate, ExpressionError, format } from "../tools/expression";
import { FORMULAS } from "../tools/formulas";
import { GRAPH_HEIGHT, graphMarks, sample } from "../tools/graph";
import { convert, UNITS } from "../tools/units";

type Name = "calculator" | "graph" | "timer" | "units" | "formulas" | "picker";
const TABS: [Name, string][] = [
  ["calculator", "Calculator"],
  ["graph", "Graph"],
  ["timer", "Timer"],
  ["units", "Units"],
  ["formulas", "Formulas"],
  ["picker", "Random"],
];

function bottomOf(marks: Mark[], row: Row): number {
  let bottom = row.header;
  for (const mark of marks) {
    if (mark.row !== row.id || mark.kind === "wipe") continue;
    if (mark.kind === "label") {
      const box = labelBox(mark);
      bottom = Math.max(bottom, box.y + box.height);
    } else for (const [, y] of mark.points) bottom = Math.max(bottom, y);
  }
  return bottom + 24;
}

function room(row: Row, needed: number): number {
  const y = bottomOf(getState().board.marks, row);
  const short = y + needed + 24 - row.height;
  if (short > 0 && row.question) actions.resizeQuestion(row.id, row.question.height + short, true);
  return y;
}

interface Props {
  rows: Row[];
  current: Row;
  color: ChalkColor;
  onClose: () => void;
}

export function Utilities({ rows, current, color, onClose }: Props) {
  const [tab, setTab] = useState<Name>("calculator");
  const place = current.question ? `question ${current.index + 1}` : "the spare board";

  const write = (text: string) => {
    const y = room(current, 50);
    actions.addMarks([
      { kind: "label", id: uid(), row: current.id, author: "student", color, size: 32, x: MARGIN, y, text },
    ]);
  };

  return (
    <section className="utilities" aria-label="Tools" onKeyDown={(event) => event.key === "Escape" && onClose()}>
      <div className="utility-tabs">
        <div role="tablist" aria-label="Tools">
          {TABS.map(([id, name]) => (
            <button key={id} type="button" role="tab" id={`tab-${id}`} aria-controls="tool-panel" aria-selected={tab === id} onClick={() => setTab(id)}>
              {name}
            </button>
          ))}
        </div>
        <button type="button" className="plain" aria-label="Close tools" onClick={onClose}>
          <X size={18} />
        </button>
      </div>
      <div className="utility" role="tabpanel" id="tool-panel" aria-labelledby={`tab-${tab}`}>
        {tab === "calculator" && <Calculator place={place} onWrite={write} />}
        {tab === "graph" && (
          <Graph
            place={place}
            onDraw={(plot) => {
              const top = room(current, GRAPH_HEIGHT);
              const left = Math.min(MARGIN, BOARD_WIDTH);
              actions.addMarks(graphMarks(plot, current.id, left, top, color === "white" ? "yellow" : color, uid));
            }}
          />
        )}
        <div hidden={tab !== "timer"}><Timer /></div>
        {tab === "units" && <Units place={place} onWrite={write} />}
        {tab === "formulas" && <Formulas place={place} onWrite={write} />}
        {tab === "picker" && <Picker questions={rows.filter((row) => row.question).length} />}
      </div>
    </section>
  );
}

const PAD = ["7", "8", "9", "÷", "(", "4", "5", "6", "×", ")", "1", "2", "3", "−", "^", "0", ".", "π", "+", "√("];

function Calculator({ place, onWrite }: { place: string; onWrite: (text: string) => void }) {
  const [text, setText] = useState("");
  const [degrees, setDegrees] = useState(true);
  const input = useRef<HTMLInputElement>(null);
  const answer = useMemo(() => {
    if (!text.trim()) return { value: "", problem: "" };
    try {
      return { value: format(evaluate(text, degrees)), problem: "" };
    } catch (error) {
      return { value: "", problem: error instanceof ExpressionError ? error.message : "That doesn't work out" };
    }
  }, [text, degrees]);

  const insert = (value: string) => {
    const element = input.current!;
    element.setRangeText(value, element.selectionStart ?? text.length, element.selectionEnd ?? text.length, "end");
    setText(element.value);
    element.focus();
  };

  return (
    <>
      <label className="field">
        Sum
        <input ref={input} value={text} autoFocus spellCheck={false} autoComplete="off" placeholder="sin(30) + 2^3" onChange={(event) => setText(event.target.value)} />
      </label>
      <output className="answer" data-problem={!!answer.problem}>{answer.value ? `= ${answer.value}` : answer.problem || "="}</output>
      <div className="pad">
        {PAD.map((key) => <button key={key} type="button" onClick={() => insert(key)}>{key}</button>)}
      </div>
      <div className="buttons">
        <button type="button" className="quiet" onClick={() => setText("")}>Clear</button>
        <button type="button" className="quiet" aria-pressed={degrees} onClick={() => setDegrees(!degrees)}>{degrees ? "Degrees" : "Radians"}</button>
        <button type="button" className="quiet" disabled={!answer.value} onClick={() => onWrite(`${text.trim()} = ${answer.value}`)}>Write under {place}</button>
      </div>
    </>
  );
}

function Graph({ place, onDraw }: { place: string; onDraw: (plot: { expression: string; from: number; to: number }) => void }) {
  const [expression, setExpression] = useState("x^2 - 4");
  const [from, setFrom] = useState("-5");
  const [to, setTo] = useState("5");
  const [problem, setProblem] = useState("");
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const plot = { expression: expression.trim(), from: Number(from), to: Number(to) };
        if (!(plot.from < plot.to)) return setProblem("The first x value needs to be smaller than the second.");
        try {
          if (!sample(plot).some(([, y]) => Number.isFinite(y))) return setProblem("That has no values between those x values.");
          onDraw(plot);
          setProblem("");
        } catch (error) {
          setProblem(error instanceof ExpressionError ? error.message : "That can't be drawn");
        }
      }}
    >
      <label className="field">
        y =
        <input value={expression} spellCheck={false} autoComplete="off" onChange={(event) => setExpression(event.target.value)} />
      </label>
      <div className="pair">
        <label className="field">x from<input type="number" step="any" required value={from} onChange={(event) => setFrom(event.target.value)} /></label>
        <label className="field">x to<input type="number" step="any" required value={to} onChange={(event) => setTo(event.target.value)} /></label>
      </div>
      {problem && <p className="problem" role="alert">{problem}</p>}
      <div className="buttons"><button type="submit" className="quiet">Draw under {place}</button></div>
    </form>
  );
}

function chime() {
  const audio = new AudioContext();
  [0, 0.35, 0.7].forEach((at) => {
    const tone = audio.createOscillator();
    const volume = audio.createGain();
    tone.frequency.value = 880;
    volume.gain.setValueAtTime(0.18, audio.currentTime + at);
    volume.gain.exponentialRampToValueAtTime(0.001, audio.currentTime + at + 0.3);
    tone.connect(volume).connect(audio.destination);
    tone.start(audio.currentTime + at);
    tone.stop(audio.currentTime + at + 0.32);
  });
  setTimeout(() => audio.close(), 1500);
}

function Timer() {
  const [minutes, setMinutes] = useState(10);
  const [left, setLeft] = useState(600_000);
  const [end, setEnd] = useState<number | null>(null);

  useEffect(() => {
    if (end === null) return;
    const id = setInterval(() => {
      const remaining = Math.max(0, end - Date.now());
      setLeft(remaining);
      if (!remaining) {
        setEnd(null);
        chime();
      }
    }, 200);
    return () => clearInterval(id);
  }, [end]);

  const seconds = Math.ceil(left / 1000);
  const choose = (value: number) => {
    setMinutes(value);
    setLeft(value * 60_000);
    setEnd(null);
  };
  return (
    <>
      <output className="clock" role="timer">{`${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`}</output>
      <div className="buttons centre">
        {[5, 10, 25, 45].map((value) => <button key={value} type="button" className="quiet" aria-pressed={minutes === value} onClick={() => choose(value)}>{value} min</button>)}
      </div>
      <div className="buttons centre">
        <button
          type="button"
          className="quiet"
          onClick={() => {
            if (end !== null) return setEnd(null);
            const start = left || minutes * 60_000;
            setLeft(start);
            setEnd(Date.now() + start);
          }}
        >
          {end !== null ? "Pause" : left && left < minutes * 60_000 ? "Carry on" : "Start"}
        </button>
        <button type="button" className="quiet" onClick={() => choose(minutes)}>Reset</button>
      </div>
      <p className="help">Closing Tools stops the timer. Switching tabs doesn't.</p>
    </>
  );
}

function Units({ place, onWrite }: { place: string; onWrite: (text: string) => void }) {
  const [kind, setKind] = useState("Length");
  const [amount, setAmount] = useState("1");
  const [from, setFrom] = useState(3);
  const [to, setTo] = useState(7);
  const units = UNITS[kind];
  const valid = amount.trim() !== "" && Number.isFinite(Number(amount));
  const value = valid ? format(Number(convert(Number(amount), units[from], units[to]).toPrecision(8))) : "";
  return (
    <>
      <label className="field">
        Measure
        <select value={kind} onChange={(event) => { setKind(event.target.value); setFrom(0); setTo(1); }}>
          {Object.keys(UNITS).map((name) => <option key={name}>{name}</option>)}
        </select>
      </label>
      <div className="pair three">
        <label className="field">Amount<input type="number" step="any" value={amount} onChange={(event) => setAmount(event.target.value)} /></label>
        <label className="field">From<select value={from} onChange={(event) => setFrom(Number(event.target.value))}>{units.map((unit, i) => <option key={unit.name} value={i}>{unit.name}</option>)}</select></label>
        <label className="field">To<select value={to} onChange={(event) => setTo(Number(event.target.value))}>{units.map((unit, i) => <option key={unit.name} value={i}>{unit.name}</option>)}</select></label>
      </div>
      <output className="answer">{valid ? `= ${value} ${units[to].name}` : "Enter an amount"}</output>
      <div className="buttons"><button type="button" className="quiet" disabled={!valid} onClick={() => onWrite(`${amount} ${units[from].name} = ${value} ${units[to].name}`)}>Write under {place}</button></div>
    </>
  );
}

function Formulas({ place, onWrite }: { place: string; onWrite: (text: string) => void }) {
  const [subject, setSubject] = useState("Algebra");
  return (
    <>
      <label className="field">
        Subject
        <select value={subject} onChange={(event) => setSubject(event.target.value)}>
          {Object.keys(FORMULAS).map((name) => <option key={name}>{name}</option>)}
        </select>
      </label>
      <ul className="formulas">
        {FORMULAS[subject].map(([name, formula]) => (
          <li key={name}>
            <button type="button" title={`Write under ${place}`} onClick={() => onWrite(formula)}>
              <span>{name}</span>
              {formula}
            </button>
          </li>
        ))}
      </ul>
      <p className="help">Choose one to write it under {place}.</p>
    </>
  );
}

const random = (max: number) => crypto.getRandomValues(new Uint32Array(1))[0] % max;

function Picker({ questions }: { questions: number }) {
  const [names, setNames] = useState("");
  const [picked, setPicked] = useState("");
  const list = names.split(/[\n,]/).map((name) => name.trim()).filter(Boolean);
  return (
    <>
      <output className="answer" aria-live="polite">{picked || "Pick something"}</output>
      <div className="buttons">
        <button type="button" className="quiet" onClick={() => setPicked(`Rolled ${random(6) + 1}`)}>Roll a dice</button>
        <button type="button" className="quiet" onClick={() => setPicked(random(2) ? "Heads" : "Tails")}>Flip a coin</button>
        <button type="button" className="quiet" disabled={!questions} onClick={() => setPicked(`Question ${random(questions) + 1}`)}>Pick a question</button>
      </div>
      <label className="field">
        Names, separated by commas
        <textarea rows={2} value={names} placeholder="Amira, Tom, Jae" onChange={(event) => setNames(event.target.value)} />
      </label>
      <div className="buttons"><button type="button" className="quiet" disabled={!list.length} onClick={() => setPicked(list[random(list.length)])}>Pick a name</button></div>
    </>
  );
}
