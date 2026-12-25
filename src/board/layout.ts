import type { Board, Question } from "./types";

export const BOARD_WIDTH = 1200;
export const MARGIN = 88;
export const QUESTION_SIZE = 34;
export const LINE_HEIGHT = 46;
export const HEADER_TOP = 30;
export const MIN_WORK = 200;
export const DEFAULT_WORK = 280;
export const SCRATCH = "scratch";
export const SIZES = [4, 7, 12];
export const SCRATCH_HEIGHT = 900;
export const BOARD_FONT = '"Edu AU VIC WA NT Hand Variable", "Segoe Print", cursive';

export interface Row {
  id: string;
  index: number;
  top: number;
  header: number;
  height: number;
  lines: string[];
  question: Question | null;
}

export type Measure = (text: string) => number;

export function wrap(text: string, width: number, measure: Measure): string[] {
  const out: string[] = [];
  for (const paragraph of text.split("\n")) {
    let line = "";
    for (const word of paragraph.split(/\s+/)) {
      const next = line ? `${line} ${word}` : word;
      if (line && measure(next) > width) {
        out.push(line);
        line = word;
      } else {
        line = next;
      }
      while (measure(line) > width && line.length > 1) {
        let cut = line.length - 1;
        while (cut > 1 && measure(line.slice(0, cut)) > width) cut--;
        out.push(line.slice(0, cut));
        line = line.slice(cut);
      }
    }
    out.push(line);
  }
  return out;
}

export function layoutRows(board: Board, measure: Measure): Row[] {
  const rows: Row[] = [];
  let top = 0;
  board.questions.forEach((question, index) => {
    const lines = wrap(question.text, BOARD_WIDTH - MARGIN - 60, measure);
    const header = HEADER_TOP + lines.length * LINE_HEIGHT;
    const height = header + question.height;
    rows.push({ id: question.id, index, top, header, height, lines, question });
    top += height;
  });
  rows.push({
    id: SCRATCH,
    index: rows.length,
    top,
    header: 0,
    height: SCRATCH_HEIGHT,
    lines: [],
    question: null,
  });
  return rows;
}

export function rowAt(rows: Row[], y: number): Row {
  for (const row of rows) if (y < row.top + row.height) return row;
  return rows[rows.length - 1];
}

export function boardHeight(rows: Row[]): number {
  const last = rows[rows.length - 1];
  return last.top + last.height;
}
