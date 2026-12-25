import { copyFileSync, existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const server = join(dirname(fileURLToPath(import.meta.url)), "index.mjs");
const remove = process.argv.includes("--remove");

function folders() {
  if (process.platform === "darwin") return [join(homedir(), "Library", "Application Support", "Claude")];
  if (process.platform !== "win32") return [join(homedir(), ".config", "Claude")];
  const packages = join(process.env.LOCALAPPDATA ?? "", "Packages");
  const store = existsSync(packages)
    ? readdirSync(packages)
        .filter((name) => name.startsWith("Claude_"))
        .map((name) => join(packages, name, "LocalCache", "Roaming", "Claude"))
    : [];
  return [join(process.env.APPDATA ?? "", "Claude"), ...store];
}

const found = folders().filter((folder) => existsSync(folder));
if (!found.length) {
  console.error("Couldn't find the Claude desktop app. Install it from https://claude.com/download, open it once, then run this again.");
  process.exit(1);
}
for (const folder of found) {
  const path = join(folder, "claude_desktop_config.json");
  let config = {};
  if (existsSync(path)) {
    try {
      config = JSON.parse(readFileSync(path, "utf8").replace(/^\uFEFF/, ""));
    } catch {
      console.error(`${path} isn't valid JSON, so it was left alone.`);
      process.exitCode = 1;
      continue;
    }
    copyFileSync(path, `${path}.before-chalkmark`);
  }
  const { chalkmark: _, ...others } = config.mcpServers ?? {};
  config.mcpServers = remove ? others : { ...others, chalkmark: { command: process.execPath, args: [server] } };
  writeFileSync(path, `${JSON.stringify(config, null, 2)}\n`);
  console.log(`${remove ? "Removed from" : "Added to"} ${path}`);
}
if (!process.exitCode) console.log("Quit the Claude desktop app fully and open it again to finish.");
