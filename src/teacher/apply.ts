import { layoutRows, SCRATCH, type Row } from "../board/layout";
import { measureQuestion, renderRow } from "../board/render";
import type { Board, Reply } from "../board/types";
import { actions, getState, uid } from "../store";
import type { Picture } from "./client";
import { drawingMarks, verdictMarks } from "./drawings";
import type { Check, Drawing } from "./schemas";

const MAX_EDGE = 2400;

export interface Shot {
  image: Picture;
  scale: number;
  width: number;
  height: number;
}

export interface Found {
  board: Board;
  row: Row;
  question: NonNullable<Row["question"]>;
}

export function takePicture({ row, board }: Found, includeTeacher: boolean, extra = 0): Shot {
  const tall = { ...row, height: row.height + extra };
  const width = Math.min(1200, Math.floor((1200 * MAX_EDGE) / tall.height));
  const canvas = renderRow(tall, board.marks, width, includeTeacher);
  return {
    image: { data: canvas.toDataURL("image/png").split(",")[1], type: "image/png" },
    scale: width / 1200,
    width,
    height: canvas.height,
  };
}

export function findQuestion(id: string): Found | null {
  const { board } = getState();
  const row = layoutRows(board, measureQuestion).find((item) => item.id === id);
  if (!row?.question || row.id === SCRATCH) return null;
  return { board, row, question: row.question };
}

export const hasWork = (board: Board, id: string) =>
  board.marks.some((mark) => mark.row === id && mark.author === "student" && mark.kind !== "wipe");

export const typedWork = (board: Board, id: string) =>
  board.marks.flatMap((mark) =>
    mark.row === id && mark.kind === "label" && mark.author === "student" ? [mark.text] : [],
  );

export function applyCheck(seen: Found, scale: number, reply: Check) {
  const { board, row } = seen;
  const latest = getState().doc.boards.find((item) => item.id === board.id);
  if (!latest?.questions.some((item) => item.id === row.id)) return;
  const own = (source: Board) => source.marks.filter((mark) => mark.row === row.id && mark.author === "student");
  const before = own(board);
  const after = own(latest);
  const stale = before.length !== after.length || before.some((mark, i) => mark !== after[i]);
  actions.setResult(
    board.id,
    row.id,
    { verdict: reply.verdict, reading: reply.reading, note: reply.note, by: "teacher", stale },
    [
      ...verdictMarks(reply.verdict, row, uid),
      ...(stale ? [] : drawingMarks(reply.drawings, row, scale, "check", uid)),
    ],
  );
}

export function applyLesson(
  seen: Found,
  scale: number,
  extra: number,
  reply: { kind: Reply["kind"]; asked: string; text: string; drawings: Drawing[] },
) {
  const { board, row, question } = seen;
  const marks = drawingMarks(reply.drawings, { id: row.id, height: row.height + extra }, scale, "lesson", uid);
  const now = getState()
    .doc.boards.find((item) => item.id === board.id)
    ?.questions.find((item) => item.id === row.id);
  if (!now) return;
  const shift = extra ? now.height - question.height : 0;
  const placed = marks.map((mark) =>
    mark.kind === "label"
      ? { ...mark, y: mark.y + shift }
      : { ...mark, points: mark.points.map(([x, y, p]): [number, number, number] => [x, y + shift, p]) },
  );
  actions.addReply(
    board.id,
    row.id,
    { id: uid(), kind: reply.kind, asked: reply.asked, text: reply.text },
    placed,
    marks.length ? extra : 0,
  );
}
