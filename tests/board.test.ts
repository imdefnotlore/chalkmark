import { beforeEach, describe, expect, it } from "vitest";
import { layoutRows, rowAt, wrap } from "../src/board/layout";
import type { Mark } from "../src/board/types";
import { actions, getState, parseBoard } from "../src/store";
import { drawingMarks } from "../src/teacher/drawings";

const measure = (text: string) => text.length * 10;
const stroke = (row: string, id: string, author: "student" | "teacher" = "student"): Mark => ({
  kind: "stroke", id, row, author, color: "white", size: 4, points: [[0, 0, 0.5], [10, 10, 0.5]],
});

beforeEach(() => actions.addBoard());

describe("layout", () => {
  it("wraps words and splits ones that are too long", () => {
    expect(wrap("aa bb cc", 50, measure)).toEqual(["aa bb", "cc"]);
    expect(wrap("abcdefgh", 30, measure)).toEqual(["abc", "def", "gh"]);
  });

  it("stacks rows and ends with spare board", () => {
    actions.addQuestions(["one", "two"]);
    const rows = layoutRows(getState().board, measure);
    expect(rows).toHaveLength(3);
    expect(rows[1].top).toBe(rows[0].height);
    expect(rowAt(rows, rows[1].top + 5).id).toBe(rows[1].id);
    expect(rowAt(rows, 1e9).question).toBeNull();
  });
});

describe("marking", () => {
  const result = { verdict: "wrong" as const, reading: "4", note: "", by: "teacher" as const, stale: false };

  it("goes stale when the student writes again, not when the teacher does", () => {
    const [q] = actions.addQuestions(["one"]);
    actions.setResult(getState().board.id, q.id, result, [{ ...stroke(q.id, "t1", "teacher"), tag: "check" }]);
    actions.addMarks([stroke(q.id, "t2", "teacher")]);
    expect(getState().board.questions[0].result?.stale).toBe(false);
    actions.addMarks([stroke(q.id, "s1")]);
    expect(getState().board.questions[0].result?.stale).toBe(true);
  });

  it("replaces the last marking but keeps lessons", () => {
    const [q] = actions.addQuestions(["one"]);
    const id = getState().board.id;
    actions.addReply(id, q.id, { id: "r", kind: "explain", asked: "", text: "" }, [{ ...stroke(q.id, "lesson", "teacher"), tag: "lesson" }], 100);
    actions.setResult(id, q.id, result, [{ ...stroke(q.id, "a", "teacher"), tag: "check" }]);
    actions.setResult(id, q.id, result, [{ ...stroke(q.id, "b", "teacher"), tag: "check" }]);
    expect(getState().board.marks.map((mark) => mark.id)).toEqual(["lesson", "b"]);
  });

  it("undoes and redoes", () => {
    const [q] = actions.addQuestions(["one"]);
    actions.removeQuestion(q.id);
    actions.undo();
    expect(getState().board.questions).toHaveLength(1);
    actions.redo();
    expect(getState().board.questions).toHaveLength(0);
  });
});

describe("teacher drawings", () => {
  it("scales to the board and stays inside the row", () => {
    let n = 0;
    const marks = drawingMarks(
      [
        { shape: "line", x1: 50, y1: 50, x2: 5000, y2: 5000, color: "pink" },
        { shape: "text", x: 100, y: 100, size: 26, text: "here", color: "yellow" },
      ],
      { id: "r", height: 400 },
      0.5,
      "check",
      () => String(n++),
    );
    const [line, text] = marks;
    if (line.kind !== "stroke" || text.kind !== "label") throw new Error("wrong kinds");
    expect(line.points[0].slice(0, 2)).toEqual([100, 100]);
    expect(line.points.at(-1)!.slice(0, 2)).toEqual([1200, 400]);
    expect([text.x, text.y, text.size]).toEqual([200, 200, 48]);
  });
});

describe("saved copies", () => {
  it("survives a round trip", () => {
    const [q] = actions.addQuestions(["one"]);
    actions.addMarks([stroke(q.id, "s1")]);
    const copy = parseBoard(JSON.stringify(getState().board));
    expect(copy.questions[0].text).toBe("one");
    expect(copy.marks).toHaveLength(1);
    expect(copy.id).not.toBe(getState().board.id);
  });

  it("rejects other files and drops broken marks", () => {
    expect(() => parseBoard("{}")).toThrow();
    expect(() => parseBoard("nope")).toThrow();
    const board = parseBoard(JSON.stringify({ questions: [], marks: [{ kind: "stroke", row: "scratch", size: 4, points: [["a", 1]] }] }));
    expect(board.marks).toEqual([]);
  });
});
