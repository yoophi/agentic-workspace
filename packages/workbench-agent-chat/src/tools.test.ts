import { assert, test } from "vitest";
import { toolCalls } from "./tools.js";

test("updates of a call are one call, which keeps what an update leaves out", () => {
  const tool = (sequence: number, toolCallId: string, status: string, title: string, output?: string) =>
    ({ sequence, event: { type: "tool" as const, toolCallId, status, title, output, locations: [] } });
  const said = (sequence: number) => ({ sequence, event: { type: "userMessage" as const, text: "hi" } });
  const turns = toolCalls([
    said(1), tool(2, "a", "in_progress", "gh pr view"), tool(3, "b", "in_progress", "Search"),
    tool(4, "a", "", "id=a", "part"), tool(5, "a", "completed", "id=a"),
    said(6), tool(7, "a", "failed", "Other turn"),
  ]);
  assert.deepEqual([...turns].map(([key, calls]) => [key, calls.map(call => [call.key, call.title, call.status, call.output])]), [
    [1, [[2, "gh pr view", "completed", "part"], [3, "Search", "in_progress", undefined]]],
    [6, [[7, "Other turn", "failed", undefined]]],
  ]);
});
