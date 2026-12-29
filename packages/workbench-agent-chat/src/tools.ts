import type { RunEvent } from "@yoophi/workbench-client";

export type ToolCall = Extract<RunEvent, { type: "tool" }> & { key: number };

/** What the agent called in each turn, by the sequence of the user's message. */
export function toolCalls(events: readonly { sequence: number; event: RunEvent }[]) {
  const turns = new Map<number, ToolCall[]>();
  let turn: ToolCall[] = [];
  for (const { sequence, event } of events) {
    if (event.type === "userMessage") turns.set(sequence, turn = []);
    if (event.type !== "tool") continue;
    const at = event.toolCallId ? turn.findIndex(call => call.toolCallId === event.toolCallId) : -1;
    if (at < 0) {
      turn.push({ ...event, key: sequence });
      continue;
    }
    // An update carries only what changed; the server names an untitled one "id=…".
    const before = turn[at];
    turn[at] = {
      ...before,
      status: event.status || before.status,
      title: !event.title || event.title.startsWith("id=") ? before.title : event.title,
      output: event.output ?? before.output,
    };
  }
  return turns;
}
