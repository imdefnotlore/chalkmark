import { existsSync } from "node:fs";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { expect, test } from "vitest";

test.skipIf(!existsSync("dist/index.html"))("the desktop connector starts and explains a closed board", async () => {
  const client = new Client({ name: "test", version: "1.0.0" });
  await client.connect(
    new StdioClientTransport({
      command: process.execPath,
      args: ["server/index.mjs"],
      env: { ...(process.env as Record<string, string>), CHALKMARK_PORT: "5398" },
    }),
  );
  const { tools } = await client.listTools();
  expect(tools.map((tool) => tool.name).sort()).toEqual([
    "add_questions",
    "look_at_question",
    "mark_question",
    "next_request",
    "open_board",
    "read_board",
    "teach_on_board",
  ]);
  const reply = await client.callTool({ name: "read_board", arguments: {} });
  expect(reply.isError).toBe(true);
  expect(JSON.stringify(reply.content)).toContain("open_board");
  await client.close();
});
