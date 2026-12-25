import { ChevronDown, Download, GraduationCap, Image, Minus, Plus, Redo2, Trash2, Undo2 } from "lucide-react";
import { useRef, useState } from "react";
import type { Row } from "../board/layout";
import { renderBoard } from "../board/render";
import type { Board } from "../board/types";
import { useConnected } from "../bridge/bridge";
import type { LookControls } from "../look/useLook";
import { actions, parseBoard, useStore } from "../store";
import { LookPanel } from "./LookPanel";
import { Popover } from "./Popover";

function download(name: string, url: string) {
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
}

const fileName = (name: string) => name.replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "").toLowerCase() || "board";

function printBoard(canvas: HTMLCanvasElement) {
  const frame = document.createElement("iframe");
  frame.style.cssText = "position:fixed;width:0;height:0;border:0";
  document.body.append(frame);
  const page = frame.contentDocument!;
  const image = page.createElement("img");
  image.style.cssText = "width:100%;filter:invert(1) hue-rotate(180deg) contrast(1.4)";
  image.onload = () => {
    frame.contentWindow!.onafterprint = () => frame.remove();
    frame.contentWindow!.print();
  };
  image.src = canvas.toDataURL("image/png");
  page.body.append(image);
}

interface Props {
  board: Board;
  rows: Row[];
  canUndo: boolean;
  canRedo: boolean;
  zoom: number;
  look: LookControls;
  onZoom: (factor: number) => void;
  onAdd: () => void;
  onSettings: () => void;
}

export function TopBar({ board, rows, canUndo, canRedo, zoom, look, onZoom, onAdd, onSettings }: Props) {
  const { doc } = useStore();
  const connected = useConnected();
  const file = useRef<HTMLInputElement>(null);
  const [problem, setProblem] = useState("");

  return (
    <header className="topbar">
      <Popover label="Boards" className="boards" trigger={<><span>{board.name}</span><ChevronDown size={16} /></>}>
        {(close) => (
          <>
            <label className="field">
              Name of this board
              <input
                key={board.id}
                defaultValue={board.name}
                maxLength={60}
                onBlur={(event) => event.target.value.trim() !== board.name && actions.renameBoard(board.id, event.target.value)}
                onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
              />
            </label>
            <ul className="board-list">
              {doc.boards.map((item) => (
                <li key={item.id}>
                  <button
                    type="button"
                    aria-current={item.id === board.id}
                    onClick={() => {
                      actions.openBoard(item.id);
                      close();
                    }}
                  >
                    {item.name}
                    <small>{item.questions.length === 1 ? "1 question" : `${item.questions.length} questions`}</small>
                  </button>
                  <button type="button" className="plain" aria-label={`Delete ${item.name}`} title="Delete (you can undo this)" onClick={() => actions.removeBoard(item.id)}>
                    <Trash2 size={16} />
                  </button>
                </li>
              ))}
            </ul>
            <button
              type="button"
              className="quiet"
              onClick={() => {
                actions.addBoard();
                close();
              }}
            >
              New board
            </button>
          </>
        )}
      </Popover>

      <button type="button" className="add" aria-label="Add questions" onClick={onAdd}>
        Add<span> questions</span>
      </button>

      <div className="group">
        <button type="button" className="plain" aria-label="Undo" title="Undo (Ctrl+Z)" disabled={!canUndo} onClick={actions.undo}>
          <Undo2 size={19} />
        </button>
        <button type="button" className="plain" aria-label="Redo" title="Redo (Ctrl+Y)" disabled={!canRedo} onClick={actions.redo}>
          <Redo2 size={19} />
        </button>
      </div>

      <div className="group zoom">
        <button type="button" className="plain" aria-label="Zoom out" title="Zoom out (-)" onClick={() => onZoom(0.8)}>
          <Minus size={18} />
        </button>
        <button type="button" className="plain percent" title="Fit the board (0)" onClick={() => onZoom(0)}>
          {Math.round(zoom * 100)}%
        </button>
        <button type="button" className="plain" aria-label="Zoom in" title="Zoom in (+)" onClick={() => onZoom(1.25)}>
          <Plus size={18} />
        </button>
      </div>

      <span className="spacer" />

      <Popover label="Background" className="right wide" trigger={<><Image size={18} /><span className="wide-only">Background</span></>}>
        {() => <LookPanel controls={look} backing={board.backing} />}
      </Popover>

      <Popover label="Save and print" className="right" trigger={<><Download size={18} /><span className="wide-only">Save</span></>}>
        {(close) => (
          <div className="menu">
            <button type="button" onClick={async () => {
                const source = await look.picture().catch(() => null);
                const { darken, blur } = look.look;
                download(`${fileName(board.name)}.png`, renderBoard(rows, board.marks, board.backing, source && { source, darken, blur }).toDataURL("image/png"));
                close();
              }}>
              Picture of the board
            </button>
            <button type="button" onClick={() => { printBoard(renderBoard(rows, board.marks, board.backing)); close(); }}>
              Print, dark on white
            </button>
            <button
              type="button"
              onClick={() => {
                const url = URL.createObjectURL(new Blob([JSON.stringify(board)], { type: "application/json" }));
                download(`${fileName(board.name)}.chalkmark.json`, url);
                setTimeout(() => URL.revokeObjectURL(url), 1000);
                close();
              }}
            >
              Save a copy
            </button>
            <button type="button" onClick={() => file.current?.click()}>
              Open a saved copy
            </button>
            <button type="button" onClick={() => { actions.clearTeacher(); close(); }}>
              Rub out the teacher's chalk
            </button>
            {problem && <p className="problem" role="alert">{problem}</p>}
            <input
              ref={file}
              type="file"
              accept=".json,application/json"
              hidden
              onChange={async (event) => {
                const input = event.target;
                const picked = input.files?.[0];
                if (!picked) return;
                try {
                  actions.importBoard(parseBoard(await picked.text()));
                  setProblem("");
                  close();
                } catch {
                  setProblem("That file isn't a saved board. Pick one that ends in .chalkmark.json.");
                }
                input.value = "";
              }}
            />
          </div>
        )}
      </Popover>
      <button type="button" className="plain" onClick={onSettings} title="Teacher settings" aria-label="Teacher settings">
        <GraduationCap size={19} />
        <span className="wide-only">Teacher</span>
        {connected && <span className="dot" title="Claude desktop is connected" />}
      </button>
    </header>
  );
}
