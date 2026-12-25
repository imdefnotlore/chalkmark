import { mkdtempSync, writeFileSync } from "node:fs";
import { request as rawRequest } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, expect, test } from "vitest";
import { darkenFor, tintOf } from "../src/look/tint";
// @ts-expect-error plain module
import { createHub } from "../server/hub.mjs";

const port = 5397;
const base = `http://127.0.0.1:${port}`;
const root = mkdtempSync(join(tmpdir(), "chalkmark-"));
writeFileSync(join(root, "index.html"), "<p>board</p>");
const hub = createHub({ port, root });

const post = (path: string, body: unknown, headers = {}) =>
  fetch(`${base}/bridge/${path}`, {
    method: "POST",
    headers: { "content-type": "application/json", ...headers },
    body: JSON.stringify(body),
  });

const status = (path: string, headers: Record<string, string>) =>
  new Promise<number>((resolve, reject) => {
    rawRequest({ host: "127.0.0.1", port, path, headers }, (reply) => {
      resolve(reply.statusCode!);
      reply.destroy();
    })
      .on("error", reject)
      .end();
  });

beforeAll(() => hub.listen());
afterAll(() => hub.close());

test("other websites can't reach the board", async () => {
  expect(await status("/bridge/hello", { host: "evil.example" })).toBe(403);
  expect(await status("/bridge/hello", { host: `127.0.0.1:${port}`, origin: "https://evil.example" })).toBe(403);
  expect(await status("/bridge/events", { host: `127.0.0.1:${port}`, "sec-fetch-site": "cross-site" })).toBe(403);
  expect(await status("/bridge/hello", { host: `127.0.0.1:${port}` })).toBe(200);
  expect((await post("call", { tool: "read_board" }, { origin: base })).status).toBe(403);
});

test("only files from the built app are served", async () => {
  expect(await (await fetch(base)).text()).toContain("board");
  expect(await status("/..%2f..%2fpackage.json", { host: `127.0.0.1:${port}` })).toBe(404);
});

test("a call without an open board says so", async () => {
  expect(await (await post("call", { tool: "read_board" })).json()).toEqual({ error: "NO_BOARD" });
});

test("a call reaches the board and its answer comes back", async () => {
  const page = await fetch(`${base}/bridge/events?client=one`);
  const reader = page.body!.pipeThrough(new TextDecoderStream()).getReader();
  const calling = post("call", { tool: "read_board", input: {} }).then((reply) => reply.json());
  let text = "";
  while (!/event: call\ndata: .+\n\n/.test(text)) text += (await reader.read()).value;
  const { id, tool } = JSON.parse(/event: call\ndata: (.+)\n\n/.exec(text)![1]);
  expect(tool).toBe("read_board");
  await post("result", { id, value: { questions: [] } });
  expect(await calling).toEqual({ value: { questions: [] } });
  await reader.cancel();
});

test("a button press waits for Claude, and a stopped one doesn't", async () => {
  await post("ask", { request: { id: "a", question: 1, job: "hint" } });
  await post("ask", { request: { id: "b", question: 2, job: "check" } });
  await post("forget", { id: "a" });
  expect((await (await post("next", { seconds: 1 })).json()).request.id).toBe("b");
  const next = post("next", { seconds: 5 }).then((reply) => reply.json());
  await new Promise((resolve) => setTimeout(resolve, 50));
  await post("ask", { request: { id: "c", question: 3, job: "check" } });
  expect((await next).request.id).toBe("c");
});

test("the interface colour follows the picture", () => {
  const fill = (r: number, g: number, b: number) =>
    new Uint8ClampedArray(Array.from({ length: 64 }, () => [r, g, b, 255]).flat());
  const orange = tintOf(fill(230, 130, 40));
  expect(orange.hue).toBeGreaterThan(45);
  expect(orange.hue).toBeLessThan(75);
  expect(tintOf(fill(120, 120, 120)).chroma).toBe(0);
  expect(darkenFor(tintOf(fill(255, 255, 255)).light)).toBe(60);
  expect(darkenFor(tintOf(fill(5, 5, 8)).light)).toBe(0);
});
