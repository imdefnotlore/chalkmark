import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

const SKIP = new Set(["node_modules", "dist", ".git", "package-lock.json"]);

function files(folder: string): string[] {
  return readdirSync(folder).flatMap((name) => {
    if (SKIP.has(name)) return [];
    const path = join(folder, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

it("has no API keys in the project", () => {
  const found = files(".").filter((path) => /sk-ant-[A-Za-z0-9_-]{8,}/.test(readFileSync(path, "latin1")));
  expect(found).toEqual([]);
});
