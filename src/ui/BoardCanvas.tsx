import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { drawChalk, drawWipe } from "../board/chalk";
import {
  BOARD_FONT,
  BOARD_WIDTH,
  HEADER_TOP,
  LINE_HEIGHT,
  MARGIN,
  QUESTION_SIZE,
  boardHeight,
  rowAt,
  type Row,
} from "../board/layout";
import { drawBacking, drawInk, drawQuestion, labelBox, type View } from "../board/render";
import { shapeStrokes } from "../board/shapes";
import type { Board, ChalkColor, Label, Mark, Point, Tool } from "../board/types";
import { actions, uid } from "../store";
import { tidyMaths } from "../tools/tidy";
import { SymbolBar } from "./SymbolBar";

export interface Pen {
  tool: Tool;
  color: ChalkColor;
  size: number;
}

interface Editing {
  row: string;
  label: Label | null;
  x: number;
  y: number;
}

interface Props {
  board: Board;
  rows: Row[];
  pen: Pen;
  view: View;
  setView: (change: (view: View) => View) => void;
  fit: number;
  size: { width: number; height: number };
  setSize: (size: { width: number; height: number }) => void;
  editingQuestion: string | null;
  setEditingQuestion: (id: string | null) => void;
  onRow: (id: string) => void;
}

interface Gesture {
  row: Row;
  start: [number, number];
  points: Point[];
  constrain: boolean;
  erasing: boolean;
  dots: Set<string>;
}

const TEXT_SIZE = 32;
const DRAW_SPEED = 0.9;

export const eraserSize = (size: number) => 18 + size * 5;

export function clampView(view: View, rows: Row[], size: { width: number; height: number }): View {
  const spanX = size.width / view.scale;
  const spanY = size.height / view.scale;
  const x = spanX >= BOARD_WIDTH ? (BOARD_WIDTH - spanX) / 2 : Math.min(BOARD_WIDTH - spanX, Math.max(0, view.x));
  const y = Math.max(0, Math.min(boardHeight(rows) - Math.min(spanY, 400), view.y));
  return { ...view, x, y };
}

function near(points: Point[], x: number, y: number, reach: number, box: ReturnType<typeof labelBox>) {
  const hit = (px: number, py: number) =>
    px > box.x - reach && px < box.x + box.width + reach && py > box.y - reach && py < box.y + box.height + reach;
  return hit(x, y) || points.some(([px, py]) => hit(px, py));
}

export function BoardCanvas(props: Props) {
  const { board, rows, pen, view, setView, fit, size, setSize, editingQuestion, setEditingQuestion, onRow } = props;
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const cursor = useRef<HTMLDivElement>(null);
  const ink = useRef<HTMLCanvasElement>(document.createElement("canvas"));
  const live = useRef<HTMLCanvasElement>(document.createElement("canvas"));
  const gesture = useRef<Gesture | null>(null);
  const pointers = useRef(new Map<number, [number, number]>());
  const pinch = useRef<{ distance: number; mid: [number, number] } | null>(null);
  const panning = useRef<[number, number] | null>(null);
  const penSeen = useRef(false);
  const space = useRef(false);
  const frame = useRef(0);
  const reveals = useRef(new Map<string, { start: number; length: number }>());
  const known = useRef<{ board: string; ids: Set<string> }>({ board: "", ids: new Set() });
  const inkDirty = useRef(true);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [grabbing, setGrabbing] = useState(false);
  const [fontsReady, setFontsReady] = useState(0);
  const latest = useRef({ board, rows, view, size, pen, editing, editingQuestion });
  latest.current = { board, rows, view, size, pen, editing, editingQuestion };

  const paint = useCallback(() => {
    frame.current = 0;
    const target = canvas.current;
    if (!target) return;
    const { board, rows, view, size, pen, editing, editingQuestion } = latest.current;
    const dpr = window.devicePixelRatio || 1;
    const width = Math.round(size.width * dpr);
    const height = Math.round(size.height * dpr);
    if (!width || !height) return;
    for (const layer of [target, ink.current, live.current]) {
      if (layer.width !== width || layer.height !== height) {
        layer.width = width;
        layer.height = height;
        inkDirty.current = true;
      }
    }
    const scale = view.scale * dpr;
    const place = (ctx: CanvasRenderingContext2D) => ctx.setTransform(scale, 0, 0, scale, -view.x * scale, -view.y * scale);
    const top = view.y;
    const bottom = view.y + size.height / view.scale;
    const now = performance.now();
    let animating = false;
    const progress = (id: string) => {
      const reveal = reveals.current.get(id);
      if (!reveal) return 1;
      const t = (now - reveal.start) / reveal.length;
      if (t >= 1) {
        reveals.current.delete(id);
        return 1;
      }
      animating = true;
      return Math.max(0, t);
    };

    if (inkDirty.current || reveals.current.size) {
      const ctx = ink.current.getContext("2d")!;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, width, height);
      place(ctx);
      drawInk(ctx, board.marks, rows, { top, bottom, scale }, { residue: 0.05, hidden: editing?.label?.id, progress });
      inkDirty.current = animating;
    }

    const ctx = target.getContext("2d")!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, width, height);
    place(ctx);
    drawBacking(ctx, board.backing, Math.max(0, top), Math.min(bottom, boardHeight(rows)));
    for (const row of rows) {
      if (row.top > bottom || row.top + row.height < top) continue;
      if (row.id !== editingQuestion) drawQuestion(ctx, row, scale);
      if (row.question) {
        ctx.fillStyle = "rgba(214, 230, 224, 0.16)";
        ctx.fillRect(0, row.top + row.height - 1, BOARD_WIDTH, 1.5);
      }
    }

    const active = gesture.current;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (!active) {
      ctx.drawImage(ink.current, 0, 0);
    } else {
      const over = live.current.getContext("2d")!;
      over.setTransform(1, 0, 0, 1, 0, 0);
      over.globalCompositeOperation = "copy";
      over.drawImage(ink.current, 0, 0);
      over.globalCompositeOperation = "source-over";
      place(over);
      over.translate(0, active.row.top);
      const [x, y] = active.points[active.points.length - 1];
      if (active.erasing) {
        drawWipe(over, active.points, eraserSize(pen.size), 0.05);
      } else if (pen.tool === "chalk") {
        drawChalk(over, active.points, pen.color, pen.size, scale, true);
      } else {
        for (const path of shapeStrokes(pen.tool, active.start[0], active.start[1], x, y, active.constrain)) {
          drawChalk(over, path, pen.color, pen.size, scale, true);
        }
      }
      ctx.drawImage(live.current, 0, 0);
    }
    if (animating) frame.current = requestAnimationFrame(paint);
  }, []);

  const redraw = useCallback(() => {
    if (!frame.current) frame.current = requestAnimationFrame(paint);
  }, [paint]);

  useLayoutEffect(() => {
    const seen = known.current;
    const fresh = board.marks.filter((mark) => mark.author === "teacher" && !seen.ids.has(mark.id));
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (seen.board === board.id && fresh.length && !still) {
      let at = performance.now() + 120;
      for (const mark of fresh) {
        const length =
          mark.kind === "label" ? 180 + mark.text.length * 22 : Math.min(900, 120 + (mark.points.length * 7) / DRAW_SPEED);
        reveals.current.set(mark.id, { start: at, length });
        at += length + 60;
      }
    }
    known.current = {
      board: board.id,
      ids: new Set(board.marks.flatMap((mark) => (mark.author === "teacher" ? [mark.id] : []))),
    };
  }, [board.id, board.marks]);

  useLayoutEffect(() => {
    inkDirty.current = true;
    redraw();
  }, [board, rows, view, size, editing, editingQuestion, fontsReady, redraw]);

  useEffect(() => {
    document.fonts.ready.then(() => setFontsReady((n) => n + 1));
    return () => {
      cancelAnimationFrame(frame.current);
      frame.current = 0;
    };
  }, []);

  useLayoutEffect(() => {
    const element = host.current!;
    const measure = () => setSize({ width: element.clientWidth, height: element.clientHeight });
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    measure();
    return () => observer.disconnect();
  }, [setSize]);

  useEffect(() => {
    const element = host.current!;
    const wheel = (event: WheelEvent) => {
      if ((event.target as HTMLElement).closest("textarea")) return;
      event.preventDefault();
      const box = element.getBoundingClientRect();
      const unit = event.deltaMode === 1 ? 32 : 1;
      if (event.ctrlKey || event.metaKey) {
        zoomAt(event.clientX - box.left, event.clientY - box.top, Math.exp(-event.deltaY * unit * 0.0022));
      } else {
        const [dx, dy] = event.shiftKey && !event.deltaX ? [event.deltaY, 0] : [event.deltaX, event.deltaY];
        setView((v) => ({ ...v, x: v.x + (dx * unit) / v.scale, y: v.y + (dy * unit) / v.scale }));
      }
    };
    const key = (event: KeyboardEvent) => {
      if (event.code !== "Space" || (event.target as HTMLElement).closest?.("input, textarea, select, button, a")) return;
      event.preventDefault();
      space.current = event.type === "keydown";
      setGrabbing(space.current);
    };
    element.addEventListener("wheel", wheel, { passive: false });
    window.addEventListener("keydown", key);
    window.addEventListener("keyup", key);
    return () => {
      element.removeEventListener("wheel", wheel);
      window.removeEventListener("keydown", key);
      window.removeEventListener("keyup", key);
    };
  }, [fit, setView]);

  function zoomAt(px: number, py: number, factor: number) {
    setView((v) => {
      const scale = Math.min(fit * 4, Math.max(fit * 0.7, v.scale * factor));
      return { scale, x: v.x + px / v.scale - px / scale, y: v.y + py / v.scale - py / scale };
    });
  }

  const toBoard = (event: { clientX: number; clientY: number }): [number, number] => {
    const box = host.current!.getBoundingClientRect();
    return [(event.clientX - box.left) / view.scale + view.x, (event.clientY - box.top) / view.scale + view.y];
  };

  const pressure = (event: PointerEvent | ReactPointerEvent) =>
    event.pointerType === "pen" ? Math.max(0.15, event.pressure) : 0.55;

  function openLabel(label: Label) {
    setEditing({ row: label.row, label, x: label.x, y: label.y });
  }

  function down(event: ReactPointerEvent<HTMLCanvasElement>) {
    if (event.pointerType === "pen") penSeen.current = true;
    pointers.current.set(event.pointerId, [event.clientX, event.clientY]);
    canvas.current!.setPointerCapture(event.pointerId);
    if (pointers.current.size === 2) {
      gesture.current = null;
      panning.current = null;
      const [a, b] = [...pointers.current.values()];
      pinch.current = { distance: Math.hypot(a[0] - b[0], a[1] - b[1]), mid: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2] };
      redraw();
      return;
    }
    if (pointers.current.size > 2) return;
    const [x, y] = toBoard(event);
    const row = rowAt(rows, y);
    onRow(row.id);
    const touchPans = event.pointerType === "touch" && penSeen.current;
    if (event.button === 1 || pen.tool === "pan" || space.current || touchPans) {
      event.preventDefault();
      panning.current = [event.clientX, event.clientY];
      setGrabbing(true);
      return;
    }
    if (event.button !== 0 && event.button !== 5) return;
    if (pen.tool === "text") {
      event.preventDefault();
      if (editing) return;
      const hit = board.marks.findLast((mark): mark is Label => {
        if (mark.kind !== "label" || mark.author !== "student" || mark.row !== row.id) return false;
        return near([], x, y - row.top, 6, labelBox(mark));
      });
      if (hit) openLabel(hit);
      else setEditing({ row: row.id, label: null, x: Math.min(x, BOARD_WIDTH - 80), y: y - row.top - TEXT_SIZE * 0.7 });
      return;
    }
    const start: [number, number] = [x, y - row.top];
    gesture.current = {
      row,
      start,
      points: [[...start, pressure(event)]],
      constrain: event.shiftKey,
      erasing: pen.tool === "eraser" || event.button === 5,
      dots: new Set(),
    };
    redraw();
  }

  function move(event: ReactPointerEvent<HTMLCanvasElement>) {
    if (cursor.current) {
      const box = host.current!.getBoundingClientRect();
      cursor.current.style.translate = `${event.clientX - box.left}px ${event.clientY - box.top}px`;
    }
    if (!pointers.current.has(event.pointerId)) return;
    pointers.current.set(event.pointerId, [event.clientX, event.clientY]);
    if (pinch.current && pointers.current.size >= 2) {
      const [a, b] = [...pointers.current.values()];
      const distance = Math.hypot(a[0] - b[0], a[1] - b[1]);
      const mid: [number, number] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      const box = host.current!.getBoundingClientRect();
      const [dx, dy] = [mid[0] - pinch.current.mid[0], mid[1] - pinch.current.mid[1]];
      setView((v) => ({ ...v, x: v.x - dx / v.scale, y: v.y - dy / v.scale }));
      zoomAt(mid[0] - box.left, mid[1] - box.top, distance / Math.max(1, pinch.current.distance));
      pinch.current = { distance, mid };
      return;
    }
    if (panning.current) {
      const [px, py] = panning.current;
      setView((v) => ({ ...v, x: v.x - (event.clientX - px) / v.scale, y: v.y - (event.clientY - py) / v.scale }));
      panning.current = [event.clientX, event.clientY];
      return;
    }
    const active = gesture.current;
    if (!active) return;
    active.constrain = event.shiftKey;
    const events = event.nativeEvent.getCoalescedEvents?.() ?? [];
    for (const step of events.length ? events : [event.nativeEvent]) {
      const [x, y] = toBoard(step);
      active.points.push([x, y - active.row.top, pressure(step)]);
    }
    redraw();
  }

  function finish(active: Gesture) {
    if (active.erasing) {
      const reach = eraserSize(pen.size) / 2;
      const removed: string[] = [];
      const marks: Mark[] = [];
      for (const row of rows) {
        const offset = active.row.top - row.top;
        const points = active.points.map(([x, y, p]): Point => [x, y + offset, p]);
        if (!points.some(([, y]) => y > -reach && y < row.height + reach)) continue;
        const own = board.marks.filter((mark) => mark.row === row.id);
        for (const mark of own) {
          if (mark.kind === "label" && near(points, points[0][0], points[0][1], 0, labelBox(mark))) removed.push(mark.id);
        }
        const touches = own.some(
          (mark) =>
            mark.kind === "stroke" &&
            mark.points.some(([mx, my]) =>
              points.some(([px, py]) => Math.hypot(mx - px, my - py) < reach + mark.size + 24),
            ),
        );
        if (touches) {
          marks.push({ kind: "wipe", id: uid(), row: row.id, author: "student", size: eraserSize(pen.size), points });
        }
      }
      if (marks.length || removed.length) actions.wipe(marks, removed);
      return;
    }
    const [sx, sy] = active.start;
    const [x, y] = active.points[active.points.length - 1];
    if (pen.tool !== "chalk" && Math.hypot(x - sx, y - sy) < 5) return;
    const paths =
      pen.tool === "chalk" ? [active.points] : shapeStrokes(pen.tool, sx, sy, x, y, active.constrain);
    actions.addMarks(
      paths.map((points) => ({
        kind: "stroke",
        id: uid(),
        row: active.row.id,
        author: "student",
        color: pen.color,
        size: pen.size,
        points: points.map(([px, py, p]): Point => [Math.round(px * 10) / 10, Math.round(py * 10) / 10, p]),
      })),
    );
  }

  function up(event: ReactPointerEvent<HTMLCanvasElement>) {
    pointers.current.delete(event.pointerId);
    if (pinch.current) {
      if (pointers.current.size < 2) pinch.current = null;
      return;
    }
    if (panning.current) {
      panning.current = null;
      setGrabbing(space.current);
      return;
    }
    const active = gesture.current;
    gesture.current = null;
    if (active && event.type !== "pointercancel") finish(active);
    redraw();
  }

  function doubleClick(event: React.MouseEvent) {
    const [x, y] = toBoard(event);
    const row = rowAt(rows, y);
    if (row.question && y - row.top < row.header && x > MARGIN - 50 && pen.tool === "text") {
      setEditing(null);
      setEditingQuestion(row.id);
    }
  }

  const editRow = editing && rows.find((row) => row.id === editing.row);
  const questionRow = rows.find((row) => row.id === editingQuestion);
  const visible = useMemo(
    () =>
      rows.filter((row) => {
        const y = (row.top + row.height - view.y) * view.scale;
        return row.question && y > 0 && y < size.height;
      }),
    [rows, view, size],
  );

  return (
    <div ref={host} className="board" data-tool={grabbing ? "grabbing" : pen.tool}>
      <canvas
        ref={canvas}
        style={{ width: size.width, height: size.height }}
        aria-label={`${board.name}. ${board.questions.length} questions. The questions and marks are listed in the marking tab.`}
        role="img"
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={up}
        onPointerCancel={up}
        onDoubleClick={doubleClick}
      />
      {pen.tool === "eraser" && !grabbing && (
        <div
          ref={cursor}
          className="eraser-cursor"
          style={{ width: eraserSize(pen.size) * view.scale, height: eraserSize(pen.size) * view.scale }}
        />
      )}
      {visible.map((row) => (
        <RowHandle key={row.id} row={row} view={view} />
      ))}
      {editing && editRow && (
        <BoardText
          key={editing.label?.id ?? `${editing.x},${editing.y}`}
          initial={editing.label?.text ?? ""}
          label="Text on the board"
          view={view}
          x={editing.x}
          y={editRow.top + editing.y}
          fontSize={editing.label?.size ?? TEXT_SIZE}
          lineHeight={1.35}
          color={editing.label?.color ?? pen.color}
          onDone={(text) => {
            const clean = tidyMaths(text).trimEnd();
            if (editing.label) {
              if (clean !== editing.label.text) {
                actions.replaceMark(editing.label.id, clean ? { ...editing.label, text: clean } : null);
              }
            } else if (clean) {
              actions.addMarks([
                {
                  kind: "label",
                  id: uid(),
                  row: editing.row,
                  author: "student",
                  color: pen.color,
                  size: TEXT_SIZE,
                  x: editing.x,
                  y: Math.max(0, editing.y),
                  text: clean,
                },
              ]);
            }
            setEditing(null);
          }}
        />
      )}
      {questionRow?.question && (
        <BoardText
          key={questionRow.id}
          initial={questionRow.question.text}
          label={`Question ${questionRow.index + 1}`}
          view={view}
          x={MARGIN}
          y={questionRow.top + HEADER_TOP - 4}
          fontSize={QUESTION_SIZE}
          lineHeight={LINE_HEIGHT / QUESTION_SIZE}
          color="white"
          wide
          onDone={(text) => {
            const clean = tidyMaths(text).trim();
            if (clean && clean !== questionRow.question!.text) actions.editQuestion(questionRow.id, clean);
            setEditingQuestion(null);
          }}
        />
      )}
    </div>
  );
}

function RowHandle({ row, view }: { row: Row; view: View }) {
  const drag = useRef<{ y: number; height: number; moved: boolean } | null>(null);
  const height = row.question!.height;
  return (
    <div
      className="row-handle"
      style={{ translate: `0 ${(row.top + row.height - view.y) * view.scale}px` }}
      role="separator"
      aria-orientation="horizontal"
      aria-label={`Working space for question ${row.index + 1}`}
      aria-valuenow={Math.round(height)}
      tabIndex={0}
      title="Drag for more or less room"
      onKeyDown={(event) => {
        if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
        event.preventDefault();
        event.stopPropagation();
        actions.resizeQuestion(row.id, height + (event.key === "ArrowDown" ? 40 : -40), true);
      }}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { y: event.clientY, height, moved: false };
      }}
      onPointerMove={(event) => {
        const active = drag.current;
        if (!active || (!active.moved && Math.abs(event.clientY - active.y) < 3)) return;
        actions.resizeQuestion(row.id, active.height + (event.clientY - active.y) / view.scale, !active.moved);
        active.moved = true;
      }}
      onPointerUp={() => (drag.current = null)}
      onPointerCancel={() => (drag.current = null)}
    >
      <span />
    </div>
  );
}

interface TextProps {
  initial: string;
  label: string;
  view: View;
  x: number;
  y: number;
  fontSize: number;
  lineHeight: number;
  color: ChalkColor;
  wide?: boolean;
  onDone: (text: string) => void;
}

function BoardText({ initial, label, view, x, y, fontSize, lineHeight, color, wide, onDone }: TextProps) {
  const [text, setText] = useState(initial);
  const area = useRef<HTMLTextAreaElement>(null);
  const done = useRef(false);
  const finish = (value: string) => {
    if (done.current) return;
    done.current = true;
    onDone(value);
  };

  useLayoutEffect(() => {
    const element = area.current!;
    element.style.height = "0";
    element.style.height = `${element.scrollHeight}px`;
  }, [text, view.scale]);

  useEffect(() => {
    const element = area.current!;
    element.focus({ preventScroll: true });
    element.setSelectionRange(element.value.length, element.value.length);
  }, []);

  return (
    <div
      className="board-text"
      style={{ translate: `${(x - view.x) * view.scale}px ${(y - view.y) * view.scale}px`, width: (BOARD_WIDTH - x - (wide ? 60 : 10)) * view.scale }}
    >
      <textarea
        ref={area}
        aria-label={label}
        value={text}
        rows={1}
        spellCheck={false}
        style={{
          fontFamily: BOARD_FONT,
          fontSize: fontSize * view.scale,
          lineHeight,
          color: `var(--chalk-${color})`,
          fontWeight: 500,
        }}
        onChange={(event) => setText(event.target.value)}
        onBlur={() => finish(text)}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === "Escape") finish(initial);
          if (event.key === "Enter" && (wide ? !event.shiftKey : event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            finish(text);
          }
        }}
      />
      <SymbolBar target={area} onInsert={setText} />
    </div>
  );
}
