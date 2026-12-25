import { useCallback, useEffect, useRef, useState } from "react";
import { load, save } from "../storage";
import { paintScene, type SceneName } from "./scenes";
import { darkenFor, tintOf, type Tint } from "./tint";

export interface Look {
  scene: SceneName | null;
  file: Blob | null;
  darken: number;
  blur: number;
}

export interface Backdrop {
  url: string;
  video: boolean;
}

const START: Look = { scene: "ridges", file: null, darken: 45, blur: 0 };
const LIMIT = 80 * 1024 * 1024;

const nextFrame = (video: HTMLVideoElement) =>
  new Promise<void>((resolve, reject) => {
    video.onloadeddata = () => resolve();
    video.onerror = () => reject(new Error("unreadable"));
  });

async function sample(source: CanvasImageSource): Promise<Tint> {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 64;
  const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
  ctx.drawImage(source, 0, 0, 64, 64);
  return tintOf(ctx.getImageData(0, 0, 64, 64).data);
}

async function still(backdrop: Backdrop): Promise<HTMLImageElement | HTMLVideoElement> {
  if (backdrop.video) {
    const video = document.createElement("video");
    video.muted = true;
    video.preload = "auto";
    video.src = backdrop.url;
    await nextFrame(video);
    return video;
  }
  const image = new Image();
  image.src = backdrop.url;
  await image.decode();
  return image;
}

async function open(look: Look): Promise<Backdrop> {
  if (look.file) return { url: URL.createObjectURL(look.file), video: look.file.type.startsWith("video/") };
  const canvas = paintScene(look.scene ?? "ridges");
  const blob = await new Promise<Blob>((resolve) => canvas.toBlob((made) => resolve(made!), "image/jpeg", 0.92));
  return { url: URL.createObjectURL(blob), video: false };
}

export function useLook() {
  const [look, setLook] = useState<Look>(START);
  const [backdrop, setBackdrop] = useState<Backdrop | null>(null);
  const [tint, setTint] = useState<Tint>({ hue: 270, chroma: 0.05, light: 0.4 });
  const [problem, setProblem] = useState("");
  const turn = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const show = useCallback(async (next: Look, pickDarkness: boolean) => {
    const mine = ++turn.current;
    const opened = await open(next);
    try {
      const found = await sample(await still(opened));
      if (mine !== turn.current) return URL.revokeObjectURL(opened.url);
      const settled = pickDarkness ? { ...next, darken: darkenFor(found.light) } : next;
      setTint(found);
      setLook(settled);
      setProblem("");
      setBackdrop((old) => {
        if (old) setTimeout(() => URL.revokeObjectURL(old.url), 1000);
        return opened;
      });
      if (pickDarkness) {
        save("look", settled).catch(() => setProblem("This background is too big for the browser to keep. It'll be gone when you close the tab."));
      }
    } catch {
      URL.revokeObjectURL(opened.url);
      throw new Error("unreadable");
    }
  }, []);

  useEffect(() => {
    load<Look>("look")
      .catch(() => undefined)
      .then((saved) => show(saved ?? START, !saved))
      .catch(() => show(START, true));
    return () => {
      turn.current++;
    };
  }, [show]);

  const setFile = useCallback(
    async (file: File) => {
      if (!/^(image|video)\//.test(file.type)) return setProblem("Pick a picture, a GIF or a video.");
      if (file.size > LIMIT) return setProblem("That file is over 80 MB. Pick a smaller one.");
      try {
        await show({ ...look, scene: null, file }, true);
      } catch {
        setProblem("This browser can't show that file. Try a JPG, PNG, GIF or MP4.");
      }
    },
    [look, show],
  );

  const setScene = useCallback((scene: SceneName) => void show({ ...look, scene, file: null }, true), [look, show]);

  const adjust = useCallback((change: Partial<Pick<Look, "darken" | "blur">>) => {
    setLook((old) => {
      const next = { ...old, ...change };
      clearTimeout(timer.current);
      timer.current = setTimeout(() => save("look", next).catch(() => undefined), 300);
      return next;
    });
  }, []);

  const picture = useCallback(async () => (backdrop ? still(backdrop) : null), [backdrop]);

  return { look, backdrop, tint, problem, setFile, setScene, adjust, picture };
}

export type LookControls = ReturnType<typeof useLook>;
