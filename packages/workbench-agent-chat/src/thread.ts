export type ThreadRow = { key: number; role: "user" | "agent"; text: string };
type Event = { sequence: number; event: { type: string; text?: string } };

/** The conversation as rows: the agent streams an answer in pieces, which are joined into one row per turn. */
export function threadRows(events: readonly Event[]): ThreadRow[] {
  const rows: ThreadRow[] = [];
  let afterTool = false;
  for (const { sequence, event } of events) {
    const last = rows[rows.length - 1];
    if (event.type === "tool") afterTool = true;
    if (event.type === "userMessage") rows.push({ key: sequence, role: "user", text: event.text ?? "" });
    else if (event.type !== "agentMessage") continue;
    // What the agent says after using a tool is a new paragraph, not the end of its last sentence.
    else if (last?.role === "agent") last.text += (afterTool ? "\n\n" : "") + (event.text ?? "");
    else rows.push({ key: sequence, role: "agent", text: event.text ?? "" });
    afterTool = false;
  }
  return rows;
}
