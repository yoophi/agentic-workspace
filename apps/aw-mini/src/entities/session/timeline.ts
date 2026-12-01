import type { ChatSession } from "@yoophi/workbench-agent-client";
import type { RunEvent } from "@yoophi/workbench-client";
export type ToolEvent = Extract<RunEvent, { type: "tool" }>;
export type Activity = Extract<
  RunEvent,
  { type: "tool" | "terminal" | "fileSystem" | "diagnostic" | "error" | "plan" }
>;
export type Row =
  | { kind: "user" | "answer" | "reasoning"; key: number; text: string }
  | { kind: "activity"; key: number; items: Activity[] }
  | { kind: "checkpoint"; key: number; anchor: number };

export function timeline(session: ChatSession) {
  const rows: Row[] = [];
  const pending = session.messages.filter((m) => m.role === "user");
  let userCount = 0;
  let anchor = 0;
  const tools = new Map<string, { items: Activity[]; index: number }>();
  for (const { sequence: key, event } of session.events) {
    const last = rows.at(-1);
    switch (event.type) {
      case "userMessage":
        anchor = key;
        tools.clear();
        userCount++;
        rows.push({ kind: "user", key, text: event.text });
        break;
      case "thought":
      case "agentMessage": {
        const kind = event.type === "thought" ? "reasoning" : "answer";
        if (last?.kind === kind) last.text += event.text;
        else rows.push({ kind, key, text: event.text });
        break;
      }
      case "lifecycle":
        if (event.status === "promptCompleted" && anchor)
          rows.push({ kind: "checkpoint", key, anchor });
        break;
      case "tool":
      case "fileSystem":
      case "plan":
      case "terminal":
      case "diagnostic":
      case "error": {
        if (event.type === "tool" && event.toolCallId) {
          const earlier = tools.get(event.toolCallId);
          const prev = earlier?.items[earlier.index];
          if (earlier && prev?.type === "tool") {
            earlier.items[earlier.index] = {
              ...prev,
              ...event,
              title: event.title.startsWith("id=")
                ? prev.title
                : event.title || prev.title,
              output: event.output ?? prev.output,
              fileChanges: event.fileChanges?.length ? event.fileChanges : prev.fileChanges,
              locations: event.locations.length
                ? event.locations
                : prev.locations,
            };
            break;
          }
        }
        const group =
          last?.kind === "activity"
            ? last
            : { kind: "activity" as const, key, items: [] as Activity[] };
        if (group !== last) rows.push(group);
        if (event.type === "tool" && event.toolCallId)
          tools.set(event.toolCallId, {
            items: group.items,
            index: group.items.length,
          });
        group.items.push(event);
        break;
      }
    }
  }
  for (const [i, m] of pending.slice(userCount).entries())
    rows.push({ kind: "user", key: -(i + 1), text: m.text });
  return { rows };
}

// Vitest/Jest JSON reporters publish assertionResults per test file.
export function testAssertions(
  output?: string | null,
): { title: string; status: string }[] {
  if (!output?.trimStart().startsWith("{")) return [];
  try {
    const report = JSON.parse(output);
    if (!Array.isArray(report.testResults)) return [];
    return report.testResults.flatMap(
      (suite: { assertionResults?: unknown }) =>
        Array.isArray(suite?.assertionResults)
          ? suite.assertionResults.flatMap((test) =>
              typeof test?.title === "string" && typeof test.status === "string"
                ? [{ title: test.title, status: test.status }]
                : [],
            )
          : [],
    );
  } catch {
    return [];
  }
}
