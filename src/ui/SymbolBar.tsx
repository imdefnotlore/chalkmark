import type { RefObject } from "react";

const SYMBOLS = ["√", "²", "³", "½", "×", "÷", "±", "≤", "≥", "≠", "≈", "π", "θ", "°", "∞", "→"];

export function SymbolBar({
  target,
  onInsert,
}: {
  target: RefObject<HTMLTextAreaElement | null>;
  onInsert: (text: string) => void;
}) {
  return (
    <div className="symbols" role="group" aria-label="Symbols">
      {SYMBOLS.map((symbol) => (
        <button
          key={symbol}
          type="button"
          tabIndex={-1}
          onPointerDown={(event) => event.preventDefault()}
          onClick={() => {
            const area = target.current;
            if (!area) return;
            area.setRangeText(symbol, area.selectionStart, area.selectionEnd, "end");
            onInsert(area.value);
            area.focus();
          }}
        >
          {symbol}
        </button>
      ))}
    </div>
  );
}
