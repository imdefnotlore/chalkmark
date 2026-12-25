export const MODELS = [
  { id: "claude-opus-5-6", name: "Opus 5.6", note: "Best at messy handwriting" },
  { id: "claude-sonnet-5-6", name: "Sonnet 5.6", note: "Half the price of Opus" },
  { id: "claude-haiku-5-5", name: "Haiku 5.5", note: "Cheapest and quickest" },
] as const;

export interface Settings {
  key: string;
  remember: boolean;
  model: string;
  level: string;
  use: "desktop" | "key";
}

const PREFS = "chalkmark.prefs";
const KEY = "chalkmark.key";

export function loadSettings(): Settings {
  const fallback: Settings = { key: "", remember: false, model: MODELS[0].id, level: "", use: "desktop" };
  try {
    const prefs = JSON.parse(localStorage.getItem(PREFS) ?? "{}");
    const kept = localStorage.getItem(KEY);
    return {
      key: kept ?? sessionStorage.getItem(KEY) ?? "",
      remember: kept !== null,
      model: MODELS.some((model) => model.id === prefs.model) ? prefs.model : fallback.model,
      level: typeof prefs.level === "string" ? prefs.level : "",
      use: prefs.use === "key" ? "key" : "desktop",
    };
  } catch {
    return fallback;
  }
}

export function saveSettings(settings: Settings) {
  try {
    localStorage.setItem(PREFS, JSON.stringify({ model: settings.model, level: settings.level, use: settings.use }));
    localStorage.removeItem(KEY);
    sessionStorage.removeItem(KEY);
    if (settings.key) (settings.remember ? localStorage : sessionStorage).setItem(KEY, settings.key);
  } catch {
    return;
  }
}
