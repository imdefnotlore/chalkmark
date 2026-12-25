import { ArrowUpRight, Circle, Eraser, Hand, Minus, Square, Type, Wrench } from "lucide-react";
import { SIZES } from "../board/layout";
import type { ChalkColor, Tool } from "../board/types";
import type { Pen } from "./BoardCanvas";

const STICKS: ChalkColor[] = ["white", "yellow", "pink", "blue", "green", "orange"];
const SHAPES: { tool: Tool; name: string; key: string; icon: typeof Hand }[] = [
  { tool: "text", name: "Type", key: "T", icon: Type },
  { tool: "line", name: "Straight line", key: "L", icon: Minus },
  { tool: "arrow", name: "Arrow", key: "A", icon: ArrowUpRight },
  { tool: "rect", name: "Rectangle", key: "R", icon: Square },
  { tool: "ellipse", name: "Ellipse", key: "O", icon: Circle },
  { tool: "pan", name: "Move the board", key: "H", icon: Hand },
];
const WIDTHS = ["Thin", "Medium", "Thick"];

export function Ledge({
  pen,
  setPen,
  toolsOpen,
  onTools,
}: {
  pen: Pen;
  setPen: (change: (pen: Pen) => Pen) => void;
  toolsOpen: boolean;
  onTools: () => void;
}) {
  const draws = pen.tool !== "eraser" && pen.tool !== "pan";
  return (
    <div className="dock" role="toolbar" aria-label="Chalk and tools">
      <div className="group" role="group" aria-label="Chalk">
        {STICKS.map((color, i) => (
          <button
            key={color}
            type="button"
            className="swatch"
            style={{ "--stick": `var(--chalk-${color})` } as React.CSSProperties}
            aria-label={`${color[0].toUpperCase()}${color.slice(1)} chalk`}
            title={`${color[0].toUpperCase()}${color.slice(1)} chalk (${i + 1})`}
            aria-pressed={draws && pen.color === color}
            onClick={() =>
              setPen((p) => ({
                ...p,
                color,
                tool: p.tool === "eraser" || p.tool === "pan" || (p.color === color && p.tool !== "text") ? "chalk" : p.tool,
              }))
            }
          />
        ))}
      </div>
      <button
        type="button"
        className="plain"
        aria-label="Eraser"
        title="Eraser (E)"
        aria-pressed={pen.tool === "eraser"}
        onClick={() => setPen((p) => ({ ...p, tool: p.tool === "eraser" ? "chalk" : "eraser" }))}
      >
        <Eraser size={20} />
      </button>
      <div className="group" role="group" aria-label="Thickness">
        {SIZES.map((size, i) => (
          <button
            key={size}
            type="button"
            className="plain"
            aria-label={WIDTHS[i]}
            title={`${WIDTHS[i]} ([ and ])`}
            aria-pressed={pen.size === size}
            onClick={() => setPen((p) => ({ ...p, size }))}
          >
            <span className="width" style={{ height: size }} />
          </button>
        ))}
      </div>
      <div className="group" role="group" aria-label="Drawing tools">
        {SHAPES.map(({ tool, name, key, icon: Icon }) => (
          <button
            key={tool}
            type="button"
            className="plain"
            aria-label={name}
            title={`${name} (${key})`}
            aria-pressed={pen.tool === tool}
            onClick={() => setPen((p) => ({ ...p, tool: p.tool === tool ? "chalk" : tool }))}
          >
            <Icon size={20} />
          </button>
        ))}
      </div>
      <button type="button" className="plain tools-button" aria-pressed={toolsOpen} onClick={onTools}>
        <Wrench size={18} />
        Tools
      </button>
    </div>
  );
}
