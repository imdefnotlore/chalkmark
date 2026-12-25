import { chalkFill, drawChalk, drawWipe } from "./chalk";
import {
  BOARD_FONT,
  BOARD_WIDTH,
  HEADER_TOP,
  LINE_HEIGHT,
  MARGIN,
  QUESTION_SIZE,
  SCRATCH,
  type Row,
} from "./layout";
import type { Backing, Label, Mark } from "./types";

export interface View {
  x: number;
  y: number;
  scale: number;
}

const measurer = document.createElement("canvas").getContext("2d")!;

export function measureQuestion(text: string): number {
  measurer.font = `500 ${QUESTION_SIZE}px ${BOARD_FONT}`;
  return measurer.measureText(text).width;
}

export function labelBox(label: Label) {
  measurer.font = `500 ${label.size}px ${BOARD_FONT}`;
  const lines = label.text.split("\n");
  const width = Math.max(...lines.map((line) => measurer.measureText(line).width));
  return { x: label.x, y: label.y, width, height: lines.length * label.size * 1.35 };
}

export function drawBacking(ctx: CanvasRenderingContext2D, backing: Backing, top: number, bottom: number) {
  if (backing === "plain") return;
  const step = 40;
  const first = Math.floor(top / step) * step;
  ctx.save();
  ctx.strokeStyle = ctx.fillStyle = "#c9dcd6";
  ctx.globalAlpha = backing === "dots" ? 0.34 : 0.11;
  ctx.lineWidth = 1;
  ctx.beginPath();
  for (let y = first; y <= bottom; y += step) {
    if (backing === "dots") {
      for (let x = step; x < BOARD_WIDTH; x += step) ctx.rect(x - 1, y - 1, 2, 2);
    } else {
      ctx.moveTo(0, y);
      ctx.lineTo(BOARD_WIDTH, y);
    }
  }
  if (backing === "squared") {
    for (let x = 0; x <= BOARD_WIDTH; x += step) {
      ctx.moveTo(x, top);
      ctx.lineTo(x, bottom);
    }
  }
  if (backing === "dots") ctx.fill();
  else ctx.stroke();
  ctx.restore();
}

export function drawQuestion(ctx: CanvasRenderingContext2D, row: Row, scale: number) {
  if (!row.question) return;
  ctx.textBaseline = "alphabetic";
  ctx.fillStyle = chalkFill(ctx, "yellow", scale, 0.86);
  ctx.font = `600 ${QUESTION_SIZE}px ${BOARD_FONT}`;
  ctx.textAlign = "right";
  ctx.fillText(`${row.index + 1}.`, MARGIN - 18, row.top + HEADER_TOP + QUESTION_SIZE);
  ctx.textAlign = "left";
  ctx.fillStyle = chalkFill(ctx, "white", scale, 0.86);
  ctx.font = `500 ${QUESTION_SIZE}px ${BOARD_FONT}`;
  row.lines.forEach((line, i) => {
    ctx.fillText(line, MARGIN, row.top + HEADER_TOP + QUESTION_SIZE + i * LINE_HEIGHT);
  });
}

export function drawLabel(ctx: CanvasRenderingContext2D, label: Label, scale: number) {
  ctx.textBaseline = "alphabetic";
  ctx.textAlign = "left";
  ctx.font = `500 ${label.size}px ${BOARD_FONT}`;
  ctx.fillStyle = chalkFill(ctx, label.color, scale, 0.86);
  label.text.split("\n").forEach((line, i) => {
    ctx.fillText(line, label.x, label.y + label.size + i * label.size * 1.35);
  });
}

export function drawInk(
  ctx: CanvasRenderingContext2D,
  marks: Mark[],
  rows: Row[],
  view: { top: number; bottom: number; scale: number },
  options: { residue: number; hidden?: string; progress?: (id: string) => number },
) {
  const byId = new Map(rows.map((row) => [row.id, row]));
  for (const mark of marks) {
    const row = byId.get(mark.row);
    if (!row || mark.id === options.hidden) continue;
    if (row.top > view.bottom + 600 || row.top + row.height < view.top - 600) continue;
    const shown = options.progress ? options.progress(mark.id) : 1;
    if (shown <= 0) continue;
    ctx.save();
    ctx.translate(0, row.top);
    if (mark.kind === "stroke") {
      const partial = shown < 1;
      const points = partial ? mark.points.slice(0, Math.max(2, Math.ceil(mark.points.length * shown))) : mark.points;
      drawChalk(ctx, points, mark.color, mark.size, view.scale, partial);
    } else if (mark.kind === "label") {
      const text = shown < 1 ? mark.text.slice(0, Math.ceil(mark.text.length * shown)) : mark.text;
      drawLabel(ctx, { ...mark, text }, view.scale);
    } else {
      ctx.beginPath();
      ctx.rect(-400, 0, BOARD_WIDTH + 800, row.height);
      ctx.clip();
      drawWipe(ctx, mark.points, mark.size, options.residue);
    }
    ctx.restore();
  }
}

const BOARD_COLOR = "#26302e";

export interface Behind {
  source: HTMLImageElement | HTMLVideoElement;
  darken: number;
  blur: number;
}

function drawBehind(ctx: CanvasRenderingContext2D, { source, darken, blur }: Behind) {
  const { width, height } = ctx.canvas;
  const [w, h] =
    source instanceof HTMLVideoElement
      ? [source.videoWidth, source.videoHeight]
      : [source.naturalWidth, source.naturalHeight];
  const scale = Math.max(width / w, height / h) * (1 + blur / 160);
  ctx.save();
  if (blur) ctx.filter = `blur(${blur * (width / 1200)}px)`;
  ctx.drawImage(source, (width - w * scale) / 2, (height - h * scale) / 2, w * scale, h * scale);
  ctx.filter = "none";
  ctx.fillStyle = `rgb(0 0 0 / ${darken / 100})`;
  ctx.fillRect(0, 0, width, height);
  ctx.restore();
}

export function renderRow(row: Row, marks: Mark[], width: number, includeTeacher: boolean): HTMLCanvasElement {
  const scale = width / BOARD_WIDTH;
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = Math.round(row.height * scale);
  const ctx = canvas.getContext("2d")!;
  const ink = document.createElement("canvas");
  ink.width = canvas.width;
  ink.height = canvas.height;
  const inkCtx = ink.getContext("2d")!;
  inkCtx.setTransform(scale, 0, 0, scale, 0, -row.top * scale);
  const own = marks.filter((mark) => mark.row === row.id && (includeTeacher || mark.author === "student"));
  drawInk(inkCtx, own, [row], { top: row.top, bottom: row.top + row.height, scale }, { residue: 0 });
  ctx.fillStyle = BOARD_COLOR;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.setTransform(scale, 0, 0, scale, 0, -row.top * scale);
  drawQuestion(ctx, row, scale);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.drawImage(ink, 0, 0);
  return canvas;
}

export function renderBoard(rows: Row[], marks: Mark[], backing: Backing, behind?: Behind | null): HTMLCanvasElement {
  const scratch = rows[rows.length - 1];
  const usedScratch = marks.some((mark) => mark.row === SCRATCH);
  const bottom = usedScratch || rows.length === 1 ? scratch.top + scratch.height : scratch.top;
  const scale = Math.min(2, 16000 / bottom);
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(BOARD_WIDTH * scale);
  canvas.height = Math.round(bottom * scale);
  const ctx = canvas.getContext("2d")!;
  ctx.fillStyle = BOARD_COLOR;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  if (behind) drawBehind(ctx, behind);
  ctx.scale(scale, scale);
  drawBacking(ctx, backing, 0, bottom);
  rows.forEach((row) => drawQuestion(ctx, row, scale));
  const ink = document.createElement("canvas");
  ink.width = canvas.width;
  ink.height = canvas.height;
  const inkCtx = ink.getContext("2d")!;
  inkCtx.scale(scale, scale);
  drawInk(inkCtx, marks, rows, { top: 0, bottom, scale }, { residue: 0 });
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.drawImage(ink, 0, 0);
  return canvas;
}
