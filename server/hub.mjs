import { randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, normalize, sep } from "node:path";

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
};
const BODY_LIMIT = 24 * 1024 * 1024;
const CALL_TIMEOUT = 20_000;
const WATCH_GRACE = 90_000;

export function createHub({ port, root }) {
  const pages = new Map();
  const calls = new Map();
  let requests = [];
  let waiters = [];
  let watchedUntil = 0;
  let watchTimer;
  let front = null;

  const send = (page, event, data) => page.write(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`);
  const isWatching = () => waiters.length > 0 || Date.now() < watchedUntil;
  const tellWatching = () => pages.forEach((page) => send(page, "watching", isWatching()));

  function watched() {
    watchedUntil = Date.now() + WATCH_GRACE;
    clearTimeout(watchTimer);
    watchTimer = setTimeout(tellWatching, WATCH_GRACE + 100);
    watchTimer.unref();
    tellWatching();
  }

  function callPage(tool, input) {
    const page = pages.get(front) ?? [...pages.values()].at(-1);
    if (!page) return Promise.resolve({ error: "NO_BOARD" });
    return new Promise((resolve) => {
      const id = randomUUID();
      const timer = setTimeout(() => {
        calls.delete(id);
        resolve({ error: "The board didn't answer. Its tab may be asleep: bring it to the front and try again." });
      }, CALL_TIMEOUT);
      calls.set(id, (reply) => {
        clearTimeout(timer);
        calls.delete(id);
        resolve(reply);
      });
      send(page, "call", { id, tool, input });
    });
  }

  function nextRequest(seconds, gone) {
    watched();
    if (requests.length) return Promise.resolve(requests.shift());
    return new Promise((resolve) => {
      const done = (request) => {
        clearTimeout(timer);
        waiters = waiters.filter((waiter) => waiter !== done);
        watched();
        resolve(request);
      };
      const timer = setTimeout(() => done(null), seconds * 1000);
      waiters.push(done);
      gone(() => done(null));
    });
  }

  async function readBody(request) {
    const chunks = [];
    let size = 0;
    for await (const chunk of request) {
      size += chunk.length;
      if (size > BODY_LIMIT) throw new Error("too large");
      chunks.push(chunk);
    }
    return JSON.parse(Buffer.concat(chunks).toString("utf8"));
  }

  async function bridge(request, response, url) {
    const json = (value, status = 200) => {
      response.writeHead(status, { "content-type": "application/json", "cache-control": "no-store" });
      response.end(JSON.stringify(value));
    };
    if (request.method === "GET" && url.pathname === "/bridge/hello") {
      return json({ app: "chalkmark", pages: pages.size });
    }
    if (request.method === "GET" && url.pathname === "/bridge/events") {
      const client = url.searchParams.get("client") ?? randomUUID();
      response.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" });
      pages.set(client, response);
      front = client;
      send(response, "watching", isWatching());
      const beat = setInterval(() => response.write(": beat\n\n"), 20_000);
      response.on("close", () => {
        clearInterval(beat);
        if (pages.get(client) === response) pages.delete(client);
      });
      return;
    }
    if (request.method !== "POST" || !request.headers["content-type"]?.startsWith("application/json")) {
      return json({ error: "not found" }, 404);
    }
    const body = await readBody(request);
    switch (url.pathname) {
      case "/bridge/result":
        calls.get(body.id)?.({ value: body.value, error: body.error });
        return json({});
      case "/bridge/focus":
        if (pages.has(body.client)) front = body.client;
        return json({});
      case "/bridge/ask": {
        requests = requests.filter((item) => item.id !== body.request.id);
        const waiter = waiters[0];
        if (waiter) waiter(body.request);
        else requests.push(body.request);
        return json({});
      }
      case "/bridge/forget":
        requests = requests.filter((item) => item.id !== body.id);
        return json({});
    }
    if (request.headers.origin) return json({ error: "forbidden" }, 403);
    if (url.pathname === "/bridge/call") return json(await callPage(body.tool, body.input));
    if (url.pathname === "/bridge/next") {
      const seconds = Math.min(50, Math.max(1, Number(body.seconds) || 45));
      return json({ request: await nextRequest(seconds, (stop) => response.on("close", stop)) });
    }
    return json({ error: "not found" }, 404);
  }

  async function serveFile(response, pathname) {
    const path = normalize(join(root, pathname === "/" ? "index.html" : decodeURIComponent(pathname)));
    if (!path.startsWith(root + sep)) return response.writeHead(404).end();
    try {
      const file = await readFile(path);
      response.writeHead(200, {
        "content-type": TYPES[extname(path)] ?? "application/octet-stream",
        "x-content-type-options": "nosniff",
        "cache-control": pathname.startsWith("/assets/") ? "max-age=31536000, immutable" : "no-cache",
      });
      response.end(file);
    } catch {
      response.writeHead(404).end();
    }
  }

  const hosts = new Set([`127.0.0.1:${port}`, `localhost:${port}`]);
  const server = createServer(async (request, response) => {
    const { host, origin } = request.headers;
    const site = request.headers["sec-fetch-site"];
    const navigating = request.headers["sec-fetch-mode"] === "navigate" && !request.url.startsWith("/bridge/");
    if (!hosts.has(host) || (!navigating && (site === "cross-site" || site === "same-site")) || (origin && !hosts.has(origin.replace(/^http:\/\//, "")))) {
      return response.writeHead(403).end();
    }
    try {
      const url = new URL(request.url, `http://${host}`);
      if (url.pathname.startsWith("/bridge/")) await bridge(request, response, url);
      else await serveFile(response, url.pathname);
    } catch {
      if (!response.headersSent) response.writeHead(400);
      response.end();
    }
  });

  return {
    listen: () =>
      new Promise((resolve, reject) => {
        server.once("error", reject);
        server.listen(port, "127.0.0.1", () => {
          server.off("error", reject);
          resolve();
        });
      }),
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}
