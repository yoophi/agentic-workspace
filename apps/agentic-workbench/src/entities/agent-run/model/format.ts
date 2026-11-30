import type {
  AgentThreadStatus,
  AvailableCommandMetadata,
  EventGroup,
  RunEvent,
  SessionInfoUpdateMetadata,
  TimelineItem,
  ToolFileChange,
} from "./types";

export type TimelineRunEvent = Exclude<RunEvent, { type: "usage" }>;

export function isSessionInfoUpdateEvent(event: TimelineRunEvent) {
  return event.type === "sessionInfo" || (event.type === "raw" && readSessionInfoUpdateMetadata(event) !== null);
}

export function readAgentThreadStatus(event: TimelineRunEvent): AgentThreadStatus | null {
  return readSessionInfoUpdateMetadata(event)?.threadStatus ?? null;
}

export function readSessionInfoUpdateMetadata(
  event: TimelineRunEvent,
): SessionInfoUpdateMetadata | null {
  if (event.type === "sessionInfo") {
    return {
      sessionUpdate: "session_info_update",
      threadStatus: normalizeAgentThreadStatus(event.threadStatus),
      title: readString(event.title),
      updatedAt: readString(event.updatedAt),
    };
  }

  if (event.type !== "raw" || event.method !== "session/update") {
    return null;
  }

  const update = findSessionUpdateObject(event.payload);
  if (!update || readString(update.sessionUpdate) !== "session_info_update") {
    return null;
  }

  return {
    sessionUpdate: "session_info_update",
    threadStatus: readThreadStatus(update),
    title: readString(update.title),
    updatedAt: readString(update.updatedAt),
  };
}

export function normalizeSessionUpdatedAt(updatedAt: string | null | undefined) {
  if (!updatedAt) {
    return null;
  }

  const parsed = new Date(updatedAt);
  if (Number.isNaN(parsed.getTime())) {
    return null;
  }

  return parsed.toISOString();
}

export function formatSessionFreshnessLabel(updatedAt: string | null | undefined) {
  const normalized = normalizeSessionUpdatedAt(updatedAt);
  if (!normalized) {
    return null;
  }

  const date = new Date(normalized);
  const year = date.getUTCFullYear();
  const month = String(date.getUTCMonth() + 1).padStart(2, "0");
  const day = String(date.getUTCDate()).padStart(2, "0");
  const hours = String(date.getUTCHours()).padStart(2, "0");
  const minutes = String(date.getUTCMinutes()).padStart(2, "0");
  return `Updated ${year}-${month}-${day} ${hours}:${minutes} UTC`;
}

export function formatAvailableCommandsSummary(
  metadata: AvailableCommandMetadata | null | undefined,
) {
  const count = metadata?.commands.length ?? 0;
  if (count === 0) {
    return "No commands available";
  }
  if (count === 1) {
    return "1 command available";
  }
  return `${count} commands available`;
}

// Older unpositioned desktop deliveries have no journal identity.
let unpositionedItem = 0;

export function toTimelineItem(runId: string, event: TimelineRunEvent, eventId?: string): TimelineItem {
  const normalizedEvent = normalizeRunEvent(event);
  const createdAt = Date.now();
  const base = {
    id: eventId ?? `${runId}:unpositioned:${++unpositionedItem}`,
    runId,
    createdAt,
    event: normalizedEvent,
  };
  return buildItem(base, normalizedEvent);
}

function normalizeRunEvent(event: TimelineRunEvent): TimelineRunEvent {
  if (event.type !== "tool") {
    return event;
  }

  const rawEvent = event as TimelineRunEvent & { tool_call_id?: string };
  const toolCallId = event.toolCallId ?? rawEvent.tool_call_id;
  return {
    ...event,
    toolCallId,
  };
}

function findSessionUpdateObject(payload: unknown): Record<string, unknown> | null {
  const root = asRecord(payload);
  if (!root) {
    return null;
  }

  const candidates = [
    root,
    asRecord(root.update),
    asRecord(asRecord(root.params)?.update),
    asRecord(asRecord(asRecord(root.message)?.params)?.update),
  ];

  return (
    candidates.find(
      (candidate): candidate is Record<string, unknown> =>
        Boolean(candidate && readString(candidate.sessionUpdate) === "session_info_update"),
    ) ?? null
  );
}

function readThreadStatus(update: Record<string, unknown>): AgentThreadStatus | null {
  const meta = asRecord(update._meta);
  const codex = asRecord(meta?.codex);
  const threadStatus = asRecord(codex?.threadStatus);
  if (!threadStatus) {
    return null;
  }

  const type = readString(threadStatus.type);
  const activeFlags = Array.isArray(threadStatus.activeFlags)
    ? threadStatus.activeFlags.filter((value): value is string => typeof value === "string")
    : undefined;
  if (type === "active" || type === "idle") {
    return {
      type,
      ...(activeFlags ? { activeFlags } : {}),
    };
  }
  return { type: "unknown" };
}

function normalizeAgentThreadStatus(status: AgentThreadStatus | null | undefined): AgentThreadStatus | null {
  if (!status) {
    return null;
  }
  if (status.type === "active" || status.type === "idle") {
    return status;
  }
  return { type: "unknown" };
}

function asRecord(value: unknown): Record<string, unknown> | null {
  return value && typeof value === "object" ? (value as Record<string, unknown>) : null;
}

function readString(value: unknown) {
  return typeof value === "string" ? value : null;
}

function buildItem(
  base: Pick<TimelineItem, "id" | "runId" | "createdAt" | "event">,
  event: TimelineRunEvent,
): TimelineItem {
  switch (event.type) {
    case "userMessage":
      return {
        ...base,
        group: "user/message",
        title: "user/message",
        body: event.text,
      };
    case "agentMessage":
      return {
        ...base,
        group: "assistant/message",
        title: "assistant/message",
        body: event.text,
      };
    case "thought":
      return { ...base, group: "thought", title: "thought", body: event.text };
    case "plan":
      return {
        ...base,
        group: "lifecycle",
        title: "plan",
        body: event.entries.map((entry) => `${entry.status}: ${entry.content}`).join("\n"),
      };
    case "tool":
      return {
        ...base,
        group: "tool_call/tool_result",
        title: event.title || "Tool call",
        body: [
          event.title,
          event.output,
          ...event.locations.map((path) => `path: ${path}`),
          ...(event.fileChanges ?? []).map(
            (change) => `${change.kind}: ${change.path}${change.truncated ? " (truncated)" : ""}`,
          ),
        ]
          .filter(Boolean)
          .join("\n"),
        tone: event.status === "failed" ? "danger" : event.status === "completed" ? "success" : "info",
      };
    case "permission":
      return {
        ...base,
        group: "permission",
        title: "permission",
        body: [
          event.title,
          event.input ? JSON.stringify(event.input, null, 2) : "",
          event.requiresResponse ? "waiting for approval" : "",
          `selected: ${event.selected ?? "none"}`,
        ]
          .filter(Boolean)
          .join("\n"),
        tone: "warning",
      };
    case "fileSystem":
      return {
        ...base,
        group: "tool_call/tool_result",
        title: `fs.${event.operation}`,
        body: event.path,
      };
    case "terminal":
      return {
        ...base,
        group: "terminal",
        title: `terminal ${event.operation}`,
        body: [event.terminalId, event.message].filter(Boolean).join("\n"),
      };
    case "diagnostic":
      return { ...base, group: "lifecycle", title: "diagnostic", body: event.message };
    case "ralphLoop":
      return {
        ...base,
        group: "lifecycle",
        title: `Ralph loop ${event.iteration}/${event.maxIterations}`,
        body: formatRalphLoopLine(event),
        tone:
          event.status === "failed"
            ? "danger"
            : event.status === "completed" || event.status === "stopped"
              ? "success"
              : "info",
      };
    case "lifecycle":
      return {
        ...base,
        group: "lifecycle",
        title: "Agent run",
        body: event.message,
        tone:
          event.status === "completed" || event.status === "promptCompleted"
            ? "success"
            : event.status === "cancelled"
              ? "warning"
              : "info",
      };
    case "raw":
      return {
        ...base,
        group: "raw",
        title: event.method,
        body: JSON.stringify(event.payload, null, 2),
      };
    case "sessionInfo":
      return {
        ...base,
        group: "lifecycle",
        title: "session info",
        body: "",
      };
    case "error":
      return { ...base, group: "error", title: "error", body: event.message, tone: "danger" };
  }
}

export const eventGroups: Array<{ id: EventGroup | "all"; label: string }> = [
  { id: "all", label: "All" },
  { id: "user/message", label: "User" },
  { id: "assistant/message", label: "Message" },
  { id: "thought", label: "Thought" },
  { id: "tool_call/tool_result", label: "Tool" },
  { id: "permission", label: "Permission" },
  { id: "terminal", label: "Terminal" },
  { id: "lifecycle", label: "Lifecycle" },
  { id: "error", label: "Error" },
  { id: "raw", label: "Raw" },
];

export function appendTimelineItem(items: TimelineItem[], item: TimelineItem[]) {
  return item.reduce(appendOneTimelineItem, items);
}

export function appendOneTimelineItem(items: TimelineItem[], item: TimelineItem) {
  const previous = items[items.length - 1];
  const canMerge =
    (previous?.event.type === "agentMessage" && item.event.type === "agentMessage") ||
    (previous?.event.type === "thought" && item.event.type === "thought");

  if (item.event.type === "tool") {
    const index = findMatchingToolIndex(items, item.runId, item.event);
    const current = items[index];
    const prior = current?.event.type === "tool" ? current.event : undefined;
    const incoming = item.event;
    const status = toolUpdateStatus(prior?.status, incoming.status);
    const title = incoming.title && (!incoming.toolCallId || incoming.title !== `id=${incoming.toolCallId}`)
      ? incoming.title
      : prior?.title || "Tool call";
    const event = {
      ...incoming,
      title,
      status,
      locations: uniqueStrings(incoming.locations.length ? incoming.locations : prior?.locations ?? []),
      output: incoming.output ?? prior?.output,
      fileChanges: mergeToolFileChanges(prior, { ...incoming, status }),
    };
    const updated = buildItem({ ...(current ?? item), event }, event);
    return current ? replaceActivity(items, index, updated) : [...items, updated];
  }

  if (item.event.type === "permission") {
    const matchingIndex = findMatchingPermissionIndex(items, item.runId, item.event);
    if (matchingIndex >= 0) {
      const current = items[matchingIndex];
      if (
        current.event.type === "permission" &&
        !current.event.requiresResponse &&
        item.event.requiresResponse
      ) {
        return items;
      }
      const nextItem = buildItem(
        {
          id: current.id,
          runId: current.runId,
          createdAt: current.createdAt,
          event: item.event,
        },
        item.event,
      );
      return replaceActivity(items, matchingIndex, nextItem);
    }
  }

  if (item.event.type === "error" || (item.event.type === "lifecycle" &&
      (item.event.status === "completed" || item.event.status === "cancelled"))) {
    const settled = items.map((existing) => {
      if (existing.runId !== item.runId || existing.event.type !== "tool" || toolFinished(existing.event.status)) {
        return existing;
      }
      const event = { ...existing.event, status: "ended_without_result" };
      return buildItem({ ...existing, event }, event);
    });
    return [...settled, item];
  }

  if (!previous || previous.runId !== item.runId || previous.chunkClosed || !canMerge) {
    return [...items, item];
  }

  const previousText = (previous.event as { text: string }).text;
  const incomingText = (item.event as { text: string }).text;
  return [
    ...items.slice(0, -1),
    {
      ...previous,
      body: `${previous.body}${item.body}`,
      event: { ...previous.event, text: `${previousText}${incomingText}` } as typeof previous.event,
    },
  ];
}

function uniqueStrings(values: string[]) {
  return values.filter((value, index, list) => list.indexOf(value) === index);
}

function mergeToolFileChanges(
  current: Extract<TimelineRunEvent, { type: "tool" }> | undefined,
  incoming: Extract<TimelineRunEvent, { type: "tool" }>,
) {
  const incomingChanges = incoming.fileChanges ?? [];
  const currentChanges = current?.fileChanges ?? [];
  const merged = currentChanges.map((change) =>
    applyToolStatusToFileChange(change, incoming.status),
  );

  for (const incomingChange of incomingChanges) {
    const index = merged.findIndex(
      (change) => change.path === incomingChange.path && change.kind === incomingChange.kind,
    );
    if (index >= 0) {
      merged[index] = incomingChange;
    } else {
      merged.push(incomingChange);
    }
  }

  return merged.length > 0 ? merged : undefined;
}

function applyToolStatusToFileChange(change: ToolFileChange, toolStatus: string): ToolFileChange {
  if (change.status === "failed" || change.status === "unavailable") {
    return change;
  }

  const status = normalizeToolFileChangeStatus(toolStatus);
  return status ? { ...change, status } : change;
}

function normalizeToolFileChangeStatus(status: string): ToolFileChange["status"] | null {
  if (status === "completed") {
    return "completed";
  }
  if (status === "failed") {
    return "failed";
  }
  if (status === "pending" || status === "running" || status === "in_progress" || status === "inProgress") {
    return "inProgress";
  }
  return null;
}

function findMatchingToolIndex(items: TimelineItem[], runId: string, event: Extract<TimelineRunEvent, { type: "tool" }>) {
  if (!event.toolCallId) {
    return -1;
  }

  for (let index = items.length - 1; index >= 0; index -= 1) {
    const candidate = items[index];
    if (candidate.event.type !== "tool") {
      continue;
    }
    if (candidate.runId === runId && candidate.event.toolCallId === event.toolCallId) {
      return index;
    }
  }

  return -1;
}

function findMatchingPermissionIndex(
  items: TimelineItem[],
  runId: string,
  event: Extract<TimelineRunEvent, { type: "permission" }>,
) {
  if (!event.permissionId) {
    return -1;
  }

  for (let index = items.length - 1; index >= 0; index -= 1) {
    const candidate = items[index];
    if (candidate.runId !== runId || candidate.event.type !== "permission") {
      continue;
    }
    if (candidate.event.permissionId === event.permissionId) {
      return index;
    }
  }

  return -1;
}

function replaceActivity(items: TimelineItem[], index: number, updated: TimelineItem) {
  const next = items.slice();
  next[index] = updated;
  // Updating an earlier row still separates the surrounding streamed chunks.
  const tail = next[next.length - 1];
  if (tail && (tail.event.type === "agentMessage" || tail.event.type === "thought")) {
    next[next.length - 1] = { ...tail, chunkClosed: true };
  }
  return next;
}

function toolFinished(status: string) {
  return ["completed", "failed", "cancelled", "canceled", "ended_without_result"].includes(status);
}

function toolUpdateStatus(previous: string | undefined, incoming: string) {
  if (previous && (toolFinished(previous) || !incoming ||
      (incoming === "pending" && ["running", "in_progress", "inProgress"].includes(previous)))) {
    return previous;
  }
  return incoming || "running";
}

function formatRalphLoopLine(event: Extract<RunEvent, { type: "ralphLoop" }>) {
  const labels = {
    started: "started",
    completed: "completed",
    failed: "failed",
    stopped: "stopped at max iterations",
  } satisfies Record<typeof event.status, string>;

  return `iteration ${event.iteration}/${event.maxIterations}: ${labels[event.status]}`;
}
