import { getStroke } from "perfect-freehand";
import type { ChalkColor, Point } from "./types";

export const CHALK: Record<ChalkColor, string> = {
  white: "#f1f0ea",
  yellow: "#f7df72",
  pink: "#f59aae",
  blue: "#8cc8ee",
  green: "#9fdc9a",
  orange: "#f6ad6b",
};

const TILE = 256;
const tiles = new Map<string, HTMLCanvasElement>();

function noise(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 4294967296;
  };
}

function tile(color: string, density: number, seed: number): HTMLCanvasElement {
  const key = `${color}/${density}`;
  const cached = tiles.get(key);
  if (cached) return cached;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = TILE;
  const ctx = canvas.getContext("2d")!;
  ctx.fillStyle = color;
  ctx.fillRect(0, 0, TILE, TILE);
  const image = ctx.getImageData(0, 0, TILE, TILE);
  const random = noise(seed);
  const coarse = Array.from({ length: 64 * 64 }, random);
  for (let y = 0; y < TILE; y++) {
    for (let x = 0; x < TILE; x++) {
      const patch = coarse[(y >> 2) * 64 + (x >> 2)];
      const grain = random() * 0.65 + patch * 0.35;
      const lit = grain < density ? 0.78 + random() * 0.22 : random() * 0.3;
      image.data[(y * TILE + x) * 4 + 3] = Math.round(lit * 255);
    }
  }
  ctx.putImageData(image, 0, 0);
  tiles.set(key, canvas);
  return canvas;
}

export function chalkFill(
  ctx: CanvasRenderingContext2D,
  color: ChalkColor,
  scale: number,
  density = 0.72,
): CanvasPattern {
  const pattern = ctx.createPattern(tile(CHALK[color], density, 7), "repeat")!;
  pattern.setTransform(new DOMMatrix().scale(1 / scale));
  return pattern;
}

const outlines = new WeakMap<Point[], Map<number, Path2D>>();

export function outline(points: Point[], size: number, live = false): Path2D {
  let sizes = outlines.get(points);
  const cached = sizes?.get(size);
  if (cached && !live) return cached;
  const polygon = getStroke(points, {
    size,
    thinning: 0.35,
    smoothing: 0.5,
    streamline: 0.35,
    simulatePressure: false,
    last: !live,
  });
  const path = new Path2D();
  polygon.forEach(([x, y], i) => (i ? path.lineTo(x, y) : path.moveTo(x, y)));
  path.closePath();
  if (!live) {
    if (!sizes) outlines.set(points, (sizes = new Map()));
    sizes.set(size, path);
  }
  return path;
}

export function drawChalk(
  ctx: CanvasRenderingContext2D,
  points: Point[],
  color: ChalkColor,
  size: number,
  scale: number,
  live = false,
) {
  ctx.fillStyle = chalkFill(ctx, color, scale, 0.24);
  ctx.globalAlpha = 0.55;
  ctx.fill(outline(points, size * 1.35, live));
  ctx.globalAlpha = 1;
  ctx.fillStyle = chalkFill(ctx, color, scale);
  ctx.fill(outline(points, size, live));
}

export function drawWipe(
  ctx: CanvasRenderingContext2D,
  points: Point[],
  size: number,
  residue: number,
) {
  ctx.save();
  ctx.globalCompositeOperation = "destination-out";
  ctx.globalAlpha = 1 - residue;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.lineWidth = size;
  ctx.beginPath();
  points.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
  if (points.length === 1) ctx.lineTo(points[0][0] + 0.01, points[0][1]);
  ctx.stroke();
  ctx.restore();
}
