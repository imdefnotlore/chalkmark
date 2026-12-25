import { useSyncExternalStore } from "react";
import { z } from "zod";
import type { Reply } from "../board/types";
import { applyCheck, applyLesson, findQuestion, hasWork, takePicture, typedWork, type Found } from "../teacher/apply";
import { CheckSchema, DrawingSchema } from "../teacher/schemas";
import { loadSettings } from "../teacher/settings";
import { actions, getState } from "../store";
import { tidyMaths } from "../tools/tidy";

type Job = "check" | Reply["kind"];

export interface DesktopRequest {
  id: string;
  job: Job;
  asked: string;
  reading?: string;
}

interface Waiting {
  request: DesktopRequest;
  resolve: () => void;
  reject: (reason: Error) => void;
}

export class Stopped extends Error {}

let connected = false;
let watching = false;
const listeners = new Set<() => void>();
const waiting = new Map<string, Waiting>();
const looks = new Map<string, { seen: Found; scale: number }>();
let lastLesson: { doc: unknown; id: string; seen: Found; scale: number } | null = null;
const client = Math.random().toString(36).slice(2);

const emit = () => listeners.forEach((listener) => listener());
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};

export const useConnected = () => useSyncExternalStore(subscribe, () => connected);
export const useWatching = () => useSyncExternalStore(subscribe, () => watching);
export const isConnected = () => connected;

const post = (path: string, body: unknown) =>
  fetch(`/bridge/${path}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ client, ...(body as object) }),
  });

function byNumber(number: number): Found {
  const question = getState().board.questions[number - 1];
  const found = question && findQuestion(question.id);
  if (!found) throw new Error(`There is no question ${number} on this board.`);
  return found;
}

function look(number: number) {
  const seen = byNumber(number);
  const shot = takePicture(seen, true);
  looks.set(seen.row.id, { seen, scale: shot.scale });
  return {
    question: number,
    text: seen.question.text,
    student_level: loadSettings().level || undefined,
    typed: typedWork(seen.board, seen.row.id),
    hasWork: hasWork(seen.board, seen.row.id),
    width: shot.width,
    height: shot.height,
    image: shot.image.data,
  };
}

function lookedAt(number: number) {
  const current = byNumber(number);
  const past = looks.get(current.row.id);
  if (!past) throw new Error("Look at this question first, so the drawing lands in the right place.");
  return past;
}

function finish(id: string) {
  waiting.get(id)?.resolve();
  waiting.delete(id);
  looks.delete(id);
}

const Numbered = z.object({ question: z.number().int().positive() });
const MarkInput = CheckSchema.extend(Numbered.shape);
const TeachInput = Numbered.extend({
  text: z.string(),
  drawings: z.array(DrawingSchema),
  extra_space: z.number().min(0).max(900),
  replace: z.boolean().default(false),
});
const AddInput = z.object({ questions: z.array(z.string().trim().min(1)).min(1).max(50) });

const tools: Record<string, (input: unknown) => unknown> = {
  read_board() {
    const { board } = getState();
    return {
      board: board.name,
      questions: board.questions.map((question, i) => ({
        question: i + 1,
        text: question.text,
        has_work: hasWork(board, question.id),
        typed: typedWork(board, question.id),
        marking: question.result && {
          verdict: question.result.verdict,
          note: question.result.note,
          changed_since: question.result.stale,
        },
      })),
    };
  },
  look_at_question: (input) => look(Numbered.parse(input).question),
  mark_question(input) {
    const { question, ...check } = MarkInput.parse(input);
    const { seen, scale } = lookedAt(question);
    const asked = waiting.get(seen.row.id)?.request;
    applyCheck(seen, scale, { ...check, reading: asked?.reading ?? check.reading });
    if (asked?.job === "check") finish(seen.row.id);
    else looks.delete(seen.row.id);
    return { done: true };
  },
  teach_on_board(input) {
    const { question, text, drawings, extra_space, replace } = TeachInput.parse(input);
    let spot = lookedAt(question);
    if (replace) {
      if (lastLesson?.doc !== getState().doc || lastLesson.id !== spot.seen.row.id) {
        throw new Error("The board has changed since that explanation, so it was left alone.");
      }
      spot = lastLesson;
      actions.undo();
    }
    const { seen, scale } = spot;
    const request = waiting.get(seen.row.id)?.request;
    const kind = request && request.job !== "check" ? request.job : "explain";
    applyLesson(seen, scale, extra_space / scale, { kind, asked: request?.asked ?? "", text, drawings });
    lastLesson = { doc: getState().doc, id: seen.row.id, seen, scale };
    if (request?.job !== "check") finish(seen.row.id);
    else looks.delete(seen.row.id);
    return look(question);
  },
  add_questions(input) {
    const texts = AddInput.parse(input).questions.map((text) => tidyMaths(text.replace(/\s*\n\s*/g, " ")));
    actions.addQuestions(texts);
    return { added: texts.length, total: getState().board.questions.length };
  },
};

export function askDesktop(request: DesktopRequest): Promise<void> {
  waiting.get(request.id)?.reject(new Stopped());
  const done = new Promise<void>((resolve, reject) => waiting.set(request.id, { request, resolve, reject }));
  send(request);
  return done;
}

function send(request: DesktopRequest) {
  const number = getState().board.questions.findIndex((question) => question.id === request.id) + 1;
  const { id, job, asked, reading } = request;
  post("ask", { request: { id, question: number, job, asked, reading } }).catch(() => undefined);
}

export function stopAsking(id: string) {
  waiting.get(id)?.reject(new Stopped());
  waiting.delete(id);
  post("forget", { id }).catch(() => undefined);
}

export async function connectBridge() {
  if (!["127.0.0.1", "localhost"].includes(location.hostname)) return;
  const probe = await fetch("/bridge/hello").catch(() => null);
  if (!probe?.ok || !probe.headers.get("content-type")?.includes("application/json")) return;
  const events = new EventSource(`/bridge/events?client=${client}`);
  events.onopen = () => {
    connected = true;
    emit();
    waiting.forEach(({ request }) => send(request));
  };
  events.onerror = () => {
    connected = watching = false;
    emit();
  };
  events.addEventListener("watching", (event) => {
    watching = JSON.parse(event.data);
    emit();
  });
  events.addEventListener("call", async (event) => {
    const { id, tool, input } = JSON.parse(event.data);
    let reply: { value?: unknown; error?: string };
    try {
      if (!tools[tool]) throw new Error(`Unknown tool ${tool}`);
      reply = { value: tools[tool](input) };
    } catch (error) {
      reply = { error: error instanceof Error ? error.message : "The board couldn't do that." };
    }
    await post("result", { id, ...reply }).catch(() => undefined);
  });
  window.addEventListener("focus", () => post("focus", {}).catch(() => undefined));
}
