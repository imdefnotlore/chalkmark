import { arrow, ellipse, polyline } from "../board/shapes";
import type { Mark, Point, Tag, Verdict } from "../board/types";
import { BOARD_WIDTH, HEADER_TOP, type Row } from "../board/layout";
import type { Drawing } from "./schemas";

const SIZE = 4.5;

export function drawingMarks(
  drawings: Drawing[],
  row: { id: string; height: number },
  scale: number,
  tag: Tag,
  id: () => string,
): Mark[] {
  const x = (value: number) => Math.min(BOARD_WIDTH, Math.max(0, value / scale));
  const y = (value: number) => Math.min(row.height, Math.max(0, value / scale));
  return drawings.slice(0, 60).flatMap((drawing): Mark[] => {
    const base = { row: row.id, author: "teacher" as const, tag, color: drawing.color };
    const strokes = (paths: Point[][]): Mark[] =>
      paths
        .filter((points) => points.length > 1)
        .map((points) => ({ ...base, kind: "stroke", id: id(), size: SIZE, points }));
    if (drawing.shape === "text") {
      if (!drawing.text.trim()) return [];
      const size = Math.min(48, Math.max(18, drawing.size / scale));
      return [{ ...base, kind: "label", id: id(), size, x: x(drawing.x), y: y(drawing.y), text: drawing.text }];
    }
    if (drawing.shape === "curve") {
      return strokes([polyline(drawing.points.map((p): [number, number] => [x(p.x), y(p.y)]))]);
    }
    const [x1, y1, x2, y2] = [x(drawing.x1), y(drawing.y1), x(drawing.x2), y(drawing.y2)];
    if (drawing.shape === "line") return strokes([polyline([[x1, y1], [x2, y2]])]);
    if (drawing.shape === "arrow") return strokes(arrow(x1, y1, x2, y2));
    if (drawing.shape === "rect") {
      return strokes([polyline([[x1, y1], [x2, y1], [x2, y2], [x1, y2], [x1, y1]])]);
    }
    return strokes([
      ellipse((x1 + x2) / 2, (y1 + y2) / 2, Math.max(8, Math.abs(x2 - x1) / 2), Math.max(8, Math.abs(y2 - y1) / 2), 0.5),
    ]);
  });
}

export function verdictMarks(verdict: Verdict, row: Row, id: () => string): Mark[] {
  const x = BOARD_WIDTH - 62;
  const y = HEADER_TOP - 6;
  const base = { kind: "stroke" as const, row: row.id, author: "teacher" as const, tag: "check" as const, size: 8 };
  if (verdict === "correct") {
    return [{ ...base, id: id(), color: "green", points: polyline([[x, y + 24], [x + 13, y + 40], [x + 42, y]]) }];
  }
  if (verdict === "wrong") {
    return [
      { ...base, id: id(), color: "pink", points: polyline([[x + 4, y + 4], [x + 36, y + 38]]) },
      { ...base, id: id(), color: "pink", points: polyline([[x + 36, y + 3], [x + 4, y + 39]]) },
    ];
  }
  if (verdict === "partly") {
    return [
      {
        ...base,
        id: id(),
        color: "orange",
        points: polyline([[x, y + 26], [x + 9, y + 16], [x + 20, y + 24], [x + 31, y + 26], [x + 42, y + 14]]),
      },
    ];
  }
  return [];
}
