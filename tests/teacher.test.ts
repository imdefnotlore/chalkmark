import { afterEach, describe, expect, it, vi } from "vitest";
import { checkWork, setQuestions } from "../src/teacher/client";

const settings = { key: "test-key", remember: false, model: "claude-opus-5-6", level: "Year 9", use: "key" as const };
const input = {
  question: "3 + 4",
  typed: ["8"],
  picture: { data: "aGk=", type: "image/png" as const },
  width: 1200,
  height: 400,
};

function reply(text: string, stop = "end_turn") {
  const events = [
    { type: "message_start", message: { id: "m", type: "message", role: "assistant", model: "claude-opus-5-6", content: [], stop_reason: null, stop_sequence: null, usage: { input_tokens: 1, output_tokens: 1 } } },
    { type: "content_block_start", index: 0, content_block: { type: "text", text: "" } },
    { type: "content_block_delta", index: 0, delta: { type: "text_delta", text } },
    { type: "content_block_stop", index: 0 },
    { type: "message_delta", delta: { stop_reason: stop, stop_sequence: null }, usage: { output_tokens: 5 } },
    { type: "message_stop" },
  ];
  const body = events.map((event) => `event: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`).join("");
  return new Response(body, { status: 200, headers: { "content-type": "text/event-stream" } });
}

const failure = (status: number, type: string, message: string) =>
  new Response(JSON.stringify({ type: "error", error: { type, message } }), {
    status,
    headers: { "content-type": "application/json", "x-should-retry": "false" },
  });

afterEach(() => vi.unstubAllGlobals());

describe("teacher", () => {
  it("sends the picture and typed work, and returns the marking", async () => {
    const answer = { reading: "8", verdict: "wrong", note: "Count again.", drawings: [{ shape: "circle", x1: 1, y1: 2, x2: 3, y2: 4, color: "pink" }] };
    const fetch = vi.fn(async (_url: string, _init: RequestInit) => reply(JSON.stringify(answer)));
    vi.stubGlobal("fetch", fetch);
    expect(await checkWork(settings, input)).toEqual(answer);
    const [url, init] = fetch.mock.calls[0];
    expect(String(url)).toMatch(/^https:\/\/api\.anthropic\.com\/v1\/messages/);
    const body = JSON.parse(String(init.body));
    expect(body.model).toBe("claude-opus-5-6");
    expect(body.fallbacks).toBe("default");
    expect(body.output_config.format.type).toBe("json_schema");
    expect(body.messages[0].content[0].source.data).toBe("aGk=");
    expect(body.messages[0].content[1].text).toContain('["8"]');
    expect(body.messages[0].content[1].text).toContain("Year 9");
  });

  it("leaves fallbacks out for Haiku", async () => {
    const fetch = vi.fn(async (_url: string, _init: RequestInit) => reply('{"questions":["a","b","c"]}'));
    vi.stubGlobal("fetch", fetch);
    expect(await setQuestions({ ...settings, model: "claude-haiku-5-5" }, "sums", 2, "easy")).toEqual(["a", "b"]);
    expect(JSON.parse(String(fetch.mock.calls[0][1].body)).fallbacks).toBeUndefined();
  });

  it("asks for a key before calling anything", async () => {
    const fetch = vi.fn();
    vi.stubGlobal("fetch", fetch);
    await expect(checkWork({ ...settings, key: "" }, input)).rejects.toMatchObject({ needsKey: true });
    expect(fetch).not.toHaveBeenCalled();
  });

  it.each([
    [() => failure(401, "authentication_error", "invalid x-api-key"), /turned down/],
    [() => failure(429, "rate_limit_error", "slow down"), /Too many/],
    [() => failure(400, "invalid_request_error", "Your credit balance is too low"), /out of credit/],
    [() => failure(529, "overloaded_error", "busy"), /couldn't answer/],
    [() => reply('{"reading":"8"', "max_tokens"), /./],
    [() => reply("", "refusal"), /./],
    [() => reply('{"reading":1}'), /garbled/],
  ])("explains failure %#", async (response, message) => {
    vi.stubGlobal("fetch", vi.fn(async () => response()));
    await expect(checkWork(settings, input)).rejects.toThrow(message);
  });
});
