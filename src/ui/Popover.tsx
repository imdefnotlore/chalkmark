import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";

export function Popover({
  label,
  trigger,
  className = "",
  children,
}: {
  label: string;
  trigger: ReactNode;
  className?: string;
  children: (close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [up, setUp] = useState(false);
  const panel = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);

  useLayoutEffect(() => {
    if (!open) return setUp(false);
    const box = panel.current!.getBoundingClientRect();
    const above = button.current!.getBoundingClientRect().top;
    setUp(box.bottom > window.innerHeight - 8 && above > box.height);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      setOpen(false);
      button.current?.focus();
    };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("keydown", escape);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("keydown", escape);
    };
  }, [open]);

  return (
    <div ref={root} className={`popover ${className}`}>
      <button
        ref={button}
        type="button"
        className="plain"
        aria-label={label}
        title={label}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {trigger}
      </button>
      {open && <div ref={panel} className="popover-panel" data-up={up}>{children(() => setOpen(false))}</div>}
    </div>
  );
}
