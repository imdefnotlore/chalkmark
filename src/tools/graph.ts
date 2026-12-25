import { polyline } from "../board/shapes";
import type { ChalkColor, Label, Mark, Point, Stroke } from "../board/types";
import { compile, format } from "./expression";
import { tidyMaths } from "./tidy";

export interface Plot {
  expression: string;
  from: number;
  to: number;
}

export const GRAPH_WIDTH = 520;
export const GRAPH_HEIGHT = 360;

export function niceStep(span: number, target: number): number {
  const raw = span / target;
  const unit = 10 ** Math.floor(Math.log10(raw));
  const factor = raw / unit;
  return (factor < 1.5 ? 1 : factor < 3.5 ? 2 : factor < 7.5 ? 5 : 10) * unit;
}

export function sample(plot: Plot): [number, number][] {
  const fn = compile(plot.expression);
  const count = 400;
  return Array.from({ length: count + 1 }, (_, i) => {
    const x = plot.from + ((plot.to - plot.from) * i) / count;
    return [x, fn(x)];
  });
}

export function verticalRange(points: [number, number][]): [number, number] {
  const values = points.map(([, y]) => y).filter(Number.isFinite).sort((a, b) => a - b);
  if (!values.length) return [-1, 1];
  const at = (t: number) => values[Math.round((values.length - 1) * t)];
  let low = at(0);
  let high = at(1);
  const inner = at(0.95) - at(0.05);
  if (high - low > inner * 8 && inner > 0) {
    low = at(0.05);
    high = at(0.95);
  }
  low = Math.min(low, 0);
  high = Math.max(high, 0);
  if (high - low < 1e-9) return [-1, 1];
  const pad = (high - low) * 0.08;
  return [low - pad, high + pad];
}

export function graphMarks(plot: Plot, row: string, left: number, top: number, color: ChalkColor, id: () => string): Mark[] {
  const points = sample(plot);
  const [low, high] = verticalRange(points);
  const px = (x: number) => left + ((x - plot.from) / (plot.to - plot.from)) * GRAPH_WIDTH;
  const py = (y: number) => top + GRAPH_HEIGHT - ((y - low) / (high - low)) * GRAPH_HEIGHT;
  const stroke = (path: Point[], size: number, tint: ChalkColor): Stroke => ({
    kind: "stroke",
    id: id(),
    row,
    author: "student",
    color: tint,
    size,
    points: path,
  });
  const label = (text: string, x: number, y: number, size: number, tint: ChalkColor): Label => ({
    kind: "label",
    id: id(),
    row,
    author: "student",
    color: tint,
    size,
    x,
    y,
    text,
  });
  const axisX = Math.min(left + GRAPH_WIDTH, Math.max(left, px(0)));
  const axisY = Math.min(top + GRAPH_HEIGHT, Math.max(top, py(0)));
  const marks: Mark[] = [
    stroke(polyline([[left, axisY], [left + GRAPH_WIDTH, axisY]]), 3, "white"),
    stroke(polyline([[axisX, top + GRAPH_HEIGHT], [axisX, top]]), 3, "white"),
  ];
  const ticks = (from: number, to: number, count: number, each: (value: number) => void) => {
    const step = niceStep(to - from, count);
    for (let k = Math.ceil(from / step); k * step <= to + 1e-9; k++) if (k !== 0) each(k * step);
  };
  ticks(plot.from, plot.to, 8, (value) => {
    marks.push(stroke(polyline([[px(value), axisY - 5], [px(value), axisY + 5]]), 3, "white"));
    const text = format(Number(value.toPrecision(6)));
    marks.push(label(text, px(value) - text.length * 5, axisY + 6, 18, "white"));
  });
  ticks(low, high, 6, (value) => {
    marks.push(stroke(polyline([[axisX - 5, py(value)], [axisX + 5, py(value)]]), 3, "white"));
    marks.push(label(format(Number(value.toPrecision(6))), axisX + 10, py(value) - 13, 18, "white"));
  });
  let run: [number, number][] = [];
  const flush = () => {
    if (run.length > 1) marks.push(stroke(run.map(([x, y]) => [x, y, 0.55]), 5, color));
    run = [];
  };
  points.forEach(([x, y], i) => {
    const inside = Number.isFinite(y) && y >= low && y <= high;
    const jump = i > 0 && Math.abs(y - points[i - 1][1]) > (high - low) * 0.6;
    if (!inside || jump) flush();
    if (inside) run.push([px(x), py(y)]);
  });
  flush();
  marks.push(label(`y = ${tidyMaths(plot.expression)}`, left + GRAPH_WIDTH + 24, top, 28, color));
  return marks;
}
