import { ImagePlus } from "lucide-react";
import { useEffect, useState } from "react";
import type { Backing } from "../board/types";
import { paintScene, SCENES } from "../look/scenes";
import type { LookControls } from "../look/useLook";
import { actions } from "../store";

const BACKINGS: [Backing, string][] = [
  ["plain", "None"],
  ["squared", "Squares"],
  ["lined", "Lines"],
  ["dots", "Dots"],
];

let thumbnails: string[] | null = null;

export function LookPanel({ controls, backing }: { controls: LookControls; backing: Backing }) {
  const { look, problem, setFile, setScene, adjust } = controls;
  const [thumbs, setThumbs] = useState(thumbnails);

  useEffect(() => {
    thumbnails ??= SCENES.map(([name]) => {
      const small = document.createElement("canvas");
      small.width = 216;
      small.height = 135;
      small.getContext("2d")!.drawImage(paintScene(name, 960, 600), 0, 0, 216, 135);
      return small.toDataURL("image/jpeg", 0.8);
    });
    setThumbs(thumbnails);
  }, []);

  return (
    <div className="look">
      <label className="upload">
        <ImagePlus size={20} />
        <span>
          {look.file ? "Change your background" : "Use your own background"}
          <small>Picture, GIF or video. You can also drop one on the board.</small>
        </span>
        <input
          type="file"
          accept="image/*,video/mp4,video/webm"
          onChange={(event) => {
            const file = event.target.files?.[0];
            event.target.value = "";
            if (file) setFile(file);
          }}
        />
      </label>
      {problem && <p className="problem" role="alert">{problem}</p>}
      <div className="scenes" role="group" aria-label="Built-in backgrounds">
        {SCENES.map(([name, title], i) => (
          <button key={name} type="button" aria-pressed={look.scene === name} onClick={() => setScene(name)}>
            {thumbs ? <img src={thumbs[i]} alt="" /> : <span className="thumb" />}
            {title}
          </button>
        ))}
      </div>
      <label className="slide">
        Darken
        <input type="range" min={0} max={85} step={5} value={look.darken} onChange={(event) => adjust({ darken: Number(event.target.value) })} />
      </label>
      <label className="slide">
        Blur
        <input type="range" min={0} max={24} step={2} value={look.blur} onChange={(event) => adjust({ blur: Number(event.target.value) })} />
      </label>
      <div className="slide" role="group" aria-label="Guide lines">
        Guides
        <span className="segments">
          {BACKINGS.map(([id, name]) => (
            <button key={id} type="button" aria-pressed={backing === id} onClick={() => actions.setBacking(id)}>
              {name}
            </button>
          ))}
        </span>
      </div>
    </div>
  );
}
