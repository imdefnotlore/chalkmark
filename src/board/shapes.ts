import type { Point, Tool } from "./types";

const STEP = 7;

function segment(x1: number, y1: number, x2: number, y2: number): Point[] {
  const count = Math.max(2, Math.ceil(Math.hypot(x2 - x1, y2 - y1) / STEP));
  return Array.from({ length: count + 1 }, (_, i) => {
    const t = i / count;
    return [x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, 0.55];
  });
}

export function polyline(points: [number, number][]): Point[] {
  const out: Point[] = [];
  for (let i = 1; i < points.length; i++) {
    out.push(...segment(...points[i - 1], ...points[i]));
  }
  return out;
}

export function ellipse(cx: number, cy: number, rx: number, ry: number, overshoot = 0): Point[] {
  const turn = Math.PI * 2 + overshoot;
  const count = Math.max(24, Math.ceil(((rx + ry) * Math.PI) / STEP));
  const start = -Math.PI * 0.6;
  return Array.from({ length: count + 1 }, (_, i) => {
    const t = i / count;
    const drift = overshoot ? 1 + 0.05 * t : 1;
    const angle = start + turn * t;
    return [cx + Math.cos(angle) * rx * drift, cy + Math.sin(angle) * ry * drift, 0.55];
  });
}

export function arrow(x1: number, y1: number, x2: number, y2: number): Point[][] {
  const angle = Math.atan2(y2 - y1, x2 - x1);
  const head = Math.min(24, Math.hypot(x2 - x1, y2 - y1) * 0.4);
  const wing = (side: number): [number, number] => [
    x2 - Math.cos(angle + side * 0.5) * head,
    y2 - Math.sin(angle + side * 0.5) * head,
  ];
  return [polyline([[x1, y1], [x2, y2]]), polyline([wing(1), [x2, y2], wing(-1)])];
}

export function snap(x1: number, y1: number, x2: number, y2: number): [number, number] {
  const step = Math.PI / 12;
  const angle = Math.round(Math.atan2(y2 - y1, x2 - x1) / step) * step;
  const length = Math.hypot(x2 - x1, y2 - y1);
  return [x1 + Math.cos(angle) * length, y1 + Math.sin(angle) * length];
}

export function shapeStrokes(
  tool: Tool,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  constrain: boolean,
): Point[][] {
  if (tool === "line" || tool === "arrow") {
    const [ex, ey] = constrain ? snap(x1, y1, x2, y2) : [x2, y2];
    return tool === "line" ? [polyline([[x1, y1], [ex, ey]])] : arrow(x1, y1, ex, ey);
  }
  let w = x2 - x1;
  let h = y2 - y1;
  if (constrain) {
    const side = Math.max(Math.abs(w), Math.abs(h));
    w = side * (Math.sign(w) || 1);
    h = side * (Math.sign(h) || 1);
  }
  if (tool === "rect") {
    return [polyline([[x1, y1], [x1 + w, y1], [x1 + w, y1 + h], [x1, y1 + h], [x1, y1]])];
  }
  return [ellipse(x1 + w / 2, y1 + h / 2, Math.abs(w / 2), Math.abs(h / 2))];
}
