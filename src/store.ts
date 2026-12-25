import { useSyncExternalStore } from "react";
import { DEFAULT_WORK, MIN_WORK, SCRATCH } from "./board/layout";
import type { Backing, Board, Mark, Question, Reply, Result, Tag } from "./board/types";
import { load, save } from "./storage";

export interface Doc {
  boards: Board[];
  active: string;
}

export const uid = () => Math.random().toString(36).slice(2, 10) + Date.now().toString(36).slice(-4);

export const newBoard = (name: string): Board => ({
  id: uid(),
  name,
  backing: "plain",
  questions: [],
  marks: [],
});

const first = newBoard("Board 1");
let doc: Doc = { boards: [first], active: first.id };
let past: Doc[] = [];
let future: Doc[] = [];
let timer: ReturnType<typeof setTimeout> | undefined;
let saveFailed = false;
const listeners = new Set<() => void>();

interface Snapshot {
  doc: Doc;
  board: Board;
  canUndo: boolean;
  canRedo: boolean;
  saveFailed: boolean;
}

const snapshot = (): Snapshot => ({
  doc,
  board: doc.boards.find((board) => board.id === doc.active) ?? doc.boards[0],
  canUndo: past.length > 0,
  canRedo: future.length > 0,
  saveFailed,
});

let current = snapshot();

function emit() {
  current = snapshot();
  listeners.forEach((listener) => listener());
}

function flush() {
  clearTimeout(timer);
  timer = undefined;
  save("doc", doc).then(
    () => {
      if (saveFailed) {
        saveFailed = false;
        emit();
      }
    },
    () => {
      saveFailed = true;
      emit();
    },
  );
}

function commit(next: Doc, undoable: boolean) {
  if (next === doc) return;
  if (undoable) {
    past = [...past.slice(-99), doc];
    future = [];
  }
  doc = next;
  clearTimeout(timer);
  timer = setTimeout(flush, 400);
  emit();
}

export function getState(): Snapshot {
  return current;
}

export function useStore(): Snapshot {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    getState,
  );
}

export async function hydrate() {
  try {
    const saved = await load<Doc>("doc");
    if (saved?.boards?.length) doc = saved;
  } catch {
    saveFailed = true;
  }
  window.addEventListener("pagehide", () => timer && flush());
  emit();
}

function editBoard(id: string, change: (board: Board) => Board, undoable = true) {
  commit({ ...doc, boards: doc.boards.map((board) => (board.id === id ? change(board) : board)) }, undoable);
}

const here = () => current.board.id;

function touch(board: Board, rows: Set<string>): Board {
  return {
    ...board,
    questions: board.questions.map((question) =>
      question.result && !question.result.stale && rows.has(question.id)
        ? { ...question, result: { ...question.result, stale: true } }
        : question,
    ),
  };
}

export const actions = {
  undo() {
    const previous = past.at(-1);
    if (!previous) return;
    past = past.slice(0, -1);
    future = [doc, ...future];
    commit(previous, false);
  },
  redo() {
    const next = future[0];
    if (!next) return;
    future = future.slice(1);
    past = [...past, doc];
    commit(next, false);
  },
  addMarks(marks: Mark[], boardId = here()) {
    if (!marks.length) return;
    editBoard(boardId, (board) => {
      const next = { ...board, marks: [...board.marks, ...marks] };
      const rows = marks.filter((mark) => mark.author === "student").map((mark) => mark.row);
      return touch(next, new Set(rows));
    });
  },
  replaceMark(id: string, mark: Mark | null) {
    editBoard(here(), (board) => {
      const old = board.marks.find((item) => item.id === id);
      if (!old) return board;
      const marks = mark
        ? board.marks.map((item) => (item.id === id ? mark : item))
        : board.marks.filter((item) => item.id !== id);
      return touch({ ...board, marks }, old.author === "student" ? new Set([old.row]) : new Set());
    });
  },
  wipe(marks: Mark[], removed: string[]) {
    editBoard(here(), (board) => {
      const gone = new Set(removed);
      const rows = new Set(marks.map((mark) => mark.row));
      board.marks.forEach((mark) => gone.has(mark.id) && rows.add(mark.row));
      return touch({ ...board, marks: [...board.marks.filter((mark) => !gone.has(mark.id)), ...marks] }, rows);
    });
  },
  clearRow(row: string) {
    editBoard(here(), (board) => {
      const next = { ...board, marks: board.marks.filter((mark) => mark.row !== row) };
      return {
        ...next,
        questions: next.questions.map((question) => (question.id === row ? { ...question, result: null } : question)),
      };
    });
  },
  clearTeacher() {
    editBoard(here(), (board) => ({ ...board, marks: board.marks.filter((mark) => mark.author !== "teacher") }));
  },
  addQuestions(texts: string[]) {
    const questions: Question[] = texts.map((text) => ({
      id: uid(),
      text,
      height: DEFAULT_WORK,
      result: null,
      replies: [],
    }));
    editBoard(here(), (board) => ({ ...board, questions: [...board.questions, ...questions] }));
    return questions;
  },
  editQuestion(id: string, text: string) {
    editBoard(here(), (board) =>
      touch(
        { ...board, questions: board.questions.map((q) => (q.id === id ? { ...q, text } : q)) },
        new Set([id]),
      ),
    );
  },
  removeQuestion(id: string) {
    editBoard(here(), (board) => ({
      ...board,
      questions: board.questions.filter((q) => q.id !== id),
      marks: board.marks.filter((mark) => mark.row !== id),
    }));
  },
  moveQuestion(id: string, by: -1 | 1) {
    editBoard(here(), (board) => {
      const from = board.questions.findIndex((q) => q.id === id);
      const to = from + by;
      if (from < 0 || to < 0 || to >= board.questions.length) return board;
      const questions = [...board.questions];
      [questions[from], questions[to]] = [questions[to], questions[from]];
      return { ...board, questions };
    });
  },
  resizeQuestion(id: string, height: number, undoable: boolean) {
    editBoard(
      here(),
      (board) => ({
        ...board,
        questions: board.questions.map((q) => (q.id === id ? { ...q, height: Math.max(MIN_WORK, height) } : q)),
      }),
      undoable,
    );
  },
  setResult(boardId: string, id: string, result: Result | null, marks: Mark[] = []) {
    editBoard(boardId, (board) => ({
      ...board,
      questions: board.questions.map((q) => (q.id === id ? { ...q, result } : q)),
      marks: [...board.marks.filter((mark) => !(mark.row === id && mark.tag === "check")), ...marks],
    }));
  },
  addReply(boardId: string, id: string, reply: Reply, marks: Mark[], extraHeight: number) {
    editBoard(boardId, (board) => ({
      ...board,
      questions: board.questions.map((q) =>
        q.id === id ? { ...q, height: q.height + extraHeight, replies: [...q.replies, reply] } : q,
      ),
      marks: [...board.marks, ...marks],
    }));
  },
  setBacking(backing: Backing) {
    editBoard(here(), (board) => ({ ...board, backing }));
  },
  addBoard() {
    const board = newBoard(`Board ${doc.boards.length + 1}`);
    commit({ boards: [...doc.boards, board], active: board.id }, true);
  },
  importBoard(board: Board) {
    commit({ boards: [...doc.boards, board], active: board.id }, true);
  },
  renameBoard(id: string, name: string) {
    editBoard(id, (board) => ({ ...board, name: name.trim() || board.name }));
  },
  removeBoard(id: string) {
    const rest = doc.boards.filter((board) => board.id !== id);
    const boards = rest.length ? rest : [newBoard("Board 1")];
    commit({ boards, active: doc.active === id ? boards[0].id : doc.active }, true);
  },
  openBoard(id: string) {
    commit({ ...doc, active: id }, false);
  },
};

export function parseBoard(raw: string): Board {
  const data = JSON.parse(raw) as Partial<Board>;
  if (!Array.isArray(data.questions) || !Array.isArray(data.marks)) throw new Error("not a board");
  const ids = new Set([SCRATCH, ...data.questions.map((q) => q.id)]);
  const point = (p: unknown) => Array.isArray(p) && p.length >= 2 && p.every(Number.isFinite);
  return {
    id: uid(),
    name: typeof data.name === "string" ? data.name : "Imported board",
    backing: ["plain", "squared", "lined", "dots"].includes(data.backing ?? "") ? data.backing! : "plain",
    questions: data.questions
      .filter((q) => typeof q.id === "string" && typeof q.text === "string")
      .map((q) => ({
        id: q.id,
        text: q.text,
        height: Number.isFinite(q.height) ? Math.max(MIN_WORK, q.height) : DEFAULT_WORK,
        result: q.result ?? null,
        replies: Array.isArray(q.replies) ? q.replies : [],
      })),
    marks: data.marks.filter(
      (mark) =>
        ids.has(mark.row) &&
        Number.isFinite(mark.size) &&
        (mark.kind === "label"
          ? typeof mark.text === "string" && Number.isFinite(mark.x) && Number.isFinite(mark.y)
          : Array.isArray(mark.points) && mark.points.length > 0 && mark.points.every(point)),
    ),
  };
}

export type { Tag };
