import { useEffect, useRef, useState } from "react";
import { useConnected } from "../bridge/bridge";
import { MODELS, type Settings } from "../teacher/settings";

export function SettingsDialog({ settings, onSave, onClose }: { settings: Settings; onSave: (settings: Settings) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const connected = useConnected();
  const [draft, setDraft] = useState(settings);

  useEffect(() => {
    const element = dialog.current!;
    if (!element.open) element.showModal();
  }, []);

  return (
    <dialog ref={dialog} className="settings" aria-labelledby="settings-title" onClose={onClose}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          onSave({ ...draft, key: draft.key.trim(), level: draft.level.trim() });
        }}
      >
        <h2 id="settings-title">Who marks your work?</h2>
        <div className="segments" role="group" aria-label="Teacher">
          <button type="button" aria-pressed={draft.use === "desktop"} onClick={() => setDraft({ ...draft, use: "desktop" })}>Claude desktop app</button>
          <button type="button" aria-pressed={draft.use === "key"} onClick={() => setDraft({ ...draft, use: "key" })}>My API key</button>
        </div>
        {draft.use === "desktop" && (connected ? (
          <div className="steps">
            <p className="status"><span className="dot" /> Connected</p>
            <p>In the Claude app, say <strong>“Watch my Chalkmark board”</strong>. Then the Mark, Hint, Show me and Ask buttons go to that chat.</p>
            <p>You can also just ask: “Mark question 2”, or “Draw me a diagram for question 3”.</p>
            <p className="help">This uses your normal Claude plan, and no API key.</p>
          </div>
        ) : (
          <div className="steps">
            <p className="status">Not connected</p>
            <ol>
              <li>In the Chalkmark folder, run <code>npm run connect</code></li>
              <li>Quit the Claude desktop app fully, then open it again</li>
              <li>In a chat, say “Open my Chalkmark board”</li>
            </ol>
            <p className="help">The board Claude opens has its own address, so boards you made here won't be on it. Move one with Save a copy.</p>
          </div>
        ))}
        {draft.use === "key" && (
          <>
        <label className="field">
          Claude API key
          <input
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={draft.key}
            placeholder="sk-ant-…"
            onChange={(event) => setDraft({ ...draft, key: event.target.value })}
          />
        </label>
        <p className="help">
          Marking, hints and drawing use your own key, and Anthropic bills you for them. The key goes straight from this
          browser to Anthropic and nowhere else. Create one in the{" "}
          <a href="https://platform.claude.com/settings/keys" target="_blank" rel="noreferrer">Claude Console</a>.
        </p>
        <label className="check">
          <input type="checkbox" checked={draft.remember} onChange={(event) => setDraft({ ...draft, remember: event.target.checked })} />
          Remember the key on this device
        </label>
        <fieldset>
          <legend>Model</legend>
          {MODELS.map((model) => (
            <label key={model.id} className="check">
              <input type="radio" name="model" checked={draft.model === model.id} onChange={() => setDraft({ ...draft, model: model.id })} />
              <span>
                {model.name}
                <small>{model.note}</small>
              </span>
            </label>
          ))}
        </fieldset>
          </>
        )}
        <label className="field">
          Your level, if you want it taken into account
          <input value={draft.level} maxLength={80} placeholder="Year 10, higher tier" onChange={(event) => setDraft({ ...draft, level: event.target.value })} />
        </label>
        <div className="buttons">
          <button type="submit" className="red">Save settings</button>
          <button type="button" className="quiet" onClick={() => dialog.current?.close()}>Cancel</button>
        </div>
      </form>
    </dialog>
  );
}
