import { useCallback, useEffect, useMemo, useState } from "react";
import { layoutRows, SCRATCH, SIZES } from "./board/layout";
import { measureQuestion, type View } from "./board/render";
import type { ChalkColor, Tool } from "./board/types";
import { useLook } from "./look/useLook";
import { actions, useStore } from "./store";
import { loadSettings, saveSettings, type Settings } from "./teacher/settings";
import { useTeacher } from "./teacher/useTeacher";
import { BackdropView } from "./ui/Backdrop";
import { BoardCanvas, clampView, type Pen } from "./ui/BoardCanvas";
import { Composer } from "./ui/Composer";
import { Ledge } from "./ui/Ledge";
import { MarkColumn } from "./ui/MarkColumn";
import { SettingsDialog } from "./ui/SettingsDialog";
import { TopBar } from "./ui/TopBar";
import { Utilities } from "./ui/Utilities";

const COLORS: ChalkColor[] = ["white", "yellow", "pink", "blue", "green", "orange"];
const KEYS: Record<string, Tool> = {
  h: "pan",
  c: "chalk",
  e: "eraser",
  t: "text",
  l: "line",
  a: "arrow",
  r: "rect",
  o: "ellipse",
};

export function App() {
  const { board, canUndo, canRedo, saveFailed } = useStore();
  const [settings, setSettings] = useState<Settings>(loadSettings);
  const [pen, setPen] = useState<Pen>({ tool: "chalk", color: "white", size: SIZES[0] });
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [rawView, setRawView] = useState<View & { zoom: number }>({ x: 0, y: 0, scale: 1, zoom: 1 });
  const [activeRow, setActiveRow] = useState<string>(SCRATCH);
  const [editingQuestion, setEditingQuestion] = useState<string | null>(null);
  const [composing, setComposing] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [showTools, setShowTools] = useState(false);
  const teacher = useTeacher(settings);
  const look = useLook();
  const [dropping, setDropping] = useState(false);

  const fit = size.width ? size.width / 1200 : 1;
  const rows = useMemo(() => layoutRows(board, measureQuestion), [board]);
  const view = useMemo(
    () => clampView({ x: rawView.x, y: rawView.y, scale: fit * rawView.zoom }, rows, size),
    [rawView, rows, size, fit],
  );

  const setView = useCallback(
    (change: (view: View) => View) => {
      setRawView((raw) => {
        const before = clampView({ x: raw.x, y: raw.y, scale: fit * raw.zoom }, rows, size);
        const next = clampView(change(before), rows, size);
        return { ...next, zoom: next.scale / fit };
      });
    },
    [fit, rows, size],
  );

  const goTo = useCallback(
    (id: string) => {
      const row = rows.find((item) => item.id === id);
      if (!row) return;
      setActiveRow(id);
      setView((v) => ({ ...v, y: row.top }));
    },
    [rows, setView],
  );

  useEffect(() => {
    setRawView((raw) => ({ ...raw, x: 0, y: 0 }));
    setActiveRow(board.questions[0]?.id ?? SCRATCH);
    setEditingQuestion(null);
    setComposing(false);
  }, [board.id]);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (target.closest?.("input, textarea, select, dialog")) return;
      const key = event.key.toLowerCase();
      if (event.ctrlKey || event.metaKey) {
        if (key === "z") {
          event.preventDefault();
          if (event.shiftKey) actions.redo();
          else actions.undo();
        } else if (key === "y") {
          event.preventDefault();
          actions.redo();
        }
        return;
      }
      if (event.altKey) return;
      if (KEYS[key]) setPen((p) => ({ ...p, tool: KEYS[key] }));
      else if (/^[1-6]$/.test(key)) {
        setPen((p) => ({ ...p, color: COLORS[Number(key) - 1], tool: p.tool === "eraser" || p.tool === "pan" ? "chalk" : p.tool }));
      } else if (key === "[" || key === "]") {
        setPen((p) => {
          const at = SIZES.indexOf(p.size) + (key === "]" ? 1 : -1);
          return { ...p, size: SIZES[Math.min(SIZES.length - 1, Math.max(0, at))] };
        });
      } else if (key === "+" || key === "=" || key === "-") {
        setView((v) => ({ ...v, scale: Math.min(fit * 4, Math.max(fit * 0.7, v.scale * (key === "-" ? 0.8 : 1.25))) }));
      } else if (key === "0") setView((v) => ({ ...v, scale: fit }));
      else if (key === "n") {
        event.preventDefault();
        setComposing(true);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [fit, setView]);

  const add = (texts: string[]) => {
    const questions = actions.addQuestions(texts);
    setComposing(false);
    if (!questions.length) return;
    setActiveRow(questions[0].id);
    const last = rows[rows.length - 1];
    setRawView((raw) => ({ ...raw, y: last.top }));
  };

  const empty = board.questions.length === 0 && board.marks.length === 0;
  const current = rows.find((row) => row.id === activeRow) ?? rows[0];

  return (
    <div
      className="app"
      data-dropping={dropping}
      style={{ "--hue": look.tint.hue, "--tint": Math.min(0.1, look.tint.chroma) } as React.CSSProperties}
      onDragOver={(event) => {
        if (!event.dataTransfer.types.includes("Files")) return;
        event.preventDefault();
        setDropping(true);
      }}
      onDragLeave={(event) => !event.currentTarget.contains(event.relatedTarget as Node) && setDropping(false)}
      onDrop={(event) => {
        event.preventDefault();
        setDropping(false);
        const file = event.dataTransfer.files[0];
        if (file) look.setFile(file);
      }}
    >
      <BackdropView look={look.look} backdrop={look.backdrop} />
      <main className="room">
        <div className="wall">
          <TopBar
            board={board}
            rows={rows}
            canUndo={canUndo}
            canRedo={canRedo}
            zoom={rawView.zoom}
            look={look}
            onZoom={(factor) =>
              setView((v) => ({ ...v, scale: factor === 0 ? fit : Math.min(fit * 4, Math.max(fit * 0.7, v.scale * factor)) }))
            }
            onAdd={() => setComposing(true)}
            onSettings={() => setShowSettings(true)}
          />
          {saveFailed && (
            <p className="save-warning" role="alert">
              This browser isn't letting Chalkmark save. Use Save a copy before you close the tab.
            </p>
          )}
          <BoardCanvas
            board={board}
            rows={rows}
            pen={pen}
            view={view}
            setView={setView}
            fit={fit}
            size={size}
            setSize={setSize}
            editingQuestion={editingQuestion}
            setEditingQuestion={setEditingQuestion}
            onRow={setActiveRow}
          />
          {(composing || empty) && (
            <Composer
              first={empty}
              settings={settings}
              onAdd={add}
              onClose={() => setComposing(false)}
              onNeedKey={() => setShowSettings(true)}
            />
          )}
          {showTools && <Utilities rows={rows} current={current} color={pen.color} onClose={() => setShowTools(false)} />}
          <Ledge pen={pen} setPen={setPen} toolsOpen={showTools} onTools={() => setShowTools((open) => !open)} />
        </div>
        <MarkColumn
          board={board}
          rows={rows}
          view={view}
          active={current.id}
          teacher={teacher}
          onGo={goTo}
          onEdit={(id) => {
            goTo(id);
            setEditingQuestion(id);
          }}
          onScroll={(by) => setView((v) => ({ ...v, y: v.y + by / v.scale }))}
          onNeedKey={() => setShowSettings(true)}
        />
      </main>
      {showSettings && (
        <SettingsDialog
          settings={settings}
          onSave={(next) => {
            setSettings(next);
            saveSettings(next);
            setShowSettings(false);
          }}
          onClose={() => setShowSettings(false)}
        />
      )}
    </div>
  );
}
