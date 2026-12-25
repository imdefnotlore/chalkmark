import { useEffect, useRef } from "react";
import type { LookControls } from "../look/useLook";

export function BackdropView({ look, backdrop }: Pick<LookControls, "look" | "backdrop">) {
  const video = useRef<HTMLVideoElement>(null);

  useEffect(() => {
    const element = video.current;
    if (!element) return;
    const calm = matchMedia("(prefers-reduced-motion: reduce)");
    const sync = () => {
      if (calm.matches || document.hidden) element.pause();
      else element.play().catch(() => undefined);
    };
    sync();
    calm.addEventListener("change", sync);
    document.addEventListener("visibilitychange", sync);
    return () => {
      calm.removeEventListener("change", sync);
      document.removeEventListener("visibilitychange", sync);
    };
  }, [backdrop]);

  const style = look.blur ? { filter: `blur(${look.blur}px)`, scale: String(1 + look.blur / 160) } : undefined;
  return (
    <div className="backdrop" aria-hidden="true">
      {backdrop?.video && <video ref={video} key={backdrop.url} src={backdrop.url} style={style} muted loop playsInline />}
      {backdrop && !backdrop.video && <img key={backdrop.url} src={backdrop.url} style={style} alt="" />}
      <div className="darken" style={{ opacity: look.darken / 100 }} />
    </div>
  );
}
