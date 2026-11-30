import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

import {
  appendOneTimelineItem,
  formatAvailableCommandsSummary,
  formatSessionFreshnessLabel,
  isSessionInfoUpdateEvent,
  normalizeSessionUpdatedAt,
  readAgentThreadStatus,
  readSessionInfoUpdateMetadata,
  toTimelineItem,
  type TimelineRunEvent,
} from "@/entities/agent-run/model/format";
import type { TimelineItem } from "@/entities/agent-run/model/types";

describe("run event formatting", () => {
  it("detects session_info_update raw events in direct, update, params, and wrapped payload shapes", () => {
    const update = {
      sessionUpdate: "session_info_update",
      _meta: { codex: { threadStatus: { type: "idle" } } },
    };

    expect(isSessionInfoUpdateEvent({ type: "raw", method: "session/update", payload: update })).toBe(true);
    expect(isSessionInfoUpdateEvent({ type: "raw", method: "session/update", payload: { update } })).toBe(true);
    expect(isSessionInfoUpdateEvent({ type: "raw", method: "session/update", payload: { params: { update } } })).toBe(true);
    expect(
      isSessionInfoUpdateEvent({
        type: "raw",
        method: "session/update",
        payload: { message: { params: { update } } },
      }),
    ).toBe(true);
  });

  it("does not treat unrelated raw events as session_info_update", () => {
    expect(
      isSessionInfoUpdateEvent({
        type: "raw",
        method: "session/update",
        payload: { sessionUpdate: "available_commands_update" },
      }),
    ).toBe(false);
    expect(
      isSessionInfoUpdateEvent({
        type: "raw",
        method: "other/update",
        payload: { sessionUpdate: "session_info_update" },
      }),
    ).toBe(false);
  });

  it("reads active, idle, unknown, and missing agent thread status from session info updates", () => {
    const baseUpdate = {
      sessionUpdate: "session_info_update",
      _meta: { codex: { threadStatus: { type: "active", activeFlags: ["busy", 1] } } },
    };

    expect(
      readAgentThreadStatus({
        type: "raw",
        method: "session/update",
        payload: baseUpdate,
      }),
    ).toEqual({ type: "active", activeFlags: ["busy"] });
    expect(
      readAgentThreadStatus({
        type: "raw",
        method: "session/update",
        payload: {
          ...baseUpdate,
          _meta: { codex: { threadStatus: { type: "idle" } } },
        },
      }),
    ).toEqual({ type: "idle" });
    expect(
      readAgentThreadStatus({
        type: "raw",
        method: "session/update",
        payload: {
          ...baseUpdate,
          _meta: { codex: { threadStatus: { type: "blocked" } } },
        },
      }),
    ).toEqual({ type: "unknown" });
    expect(
      readAgentThreadStatus({
        type: "raw",
        method: "session/update",
        payload: { sessionUpdate: "session_info_update", title: "test" },
      }),
    ).toBeNull();
  });

  it("detects typed sessionInfo events and reads their thread status", () => {
    expect(
      isSessionInfoUpdateEvent({
        type: "sessionInfo",
        threadStatus: { type: "active" },
      }),
    ).toBe(true);
    expect(
      readAgentThreadStatus({
        type: "sessionInfo",
        threadStatus: { type: "idle" },
      }),
    ).toEqual({ type: "idle" });
  });

  it("reads title and updatedAt metadata from typed and raw session info updates", () => {
    expect(
      readSessionInfoUpdateMetadata({
        type: "sessionInfo",
        title: "  Fix session metadata  ",
        updatedAt: "2026-07-09T03:20:00.000Z",
        threadStatus: { type: "active", activeFlags: ["thinking"] },
      }),
    ).toEqual({
      sessionUpdate: "session_info_update",
      threadStatus: { type: "active", activeFlags: ["thinking"] },
      title: "  Fix session metadata  ",
      updatedAt: "2026-07-09T03:20:00.000Z",
    });

    expect(
      readSessionInfoUpdateMetadata({
        type: "raw",
        method: "session/update",
        payload: {
          params: {
            update: {
              sessionUpdate: "session_info_update",
              title: "Fallback parsed title",
              updatedAt: "2026-07-09T03:30:00.000Z",
              _meta: { codex: { threadStatus: { type: "idle" } } },
            },
          },
        },
      }),
    ).toEqual({
      sessionUpdate: "session_info_update",
      threadStatus: { type: "idle" },
      title: "Fallback parsed title",
      updatedAt: "2026-07-09T03:30:00.000Z",
    });
  });

  it("normalizes and formats session freshness labels from valid updatedAt values", () => {
    expect(normalizeSessionUpdatedAt("2026-07-09T03:20:00.000Z")).toBe(
      "2026-07-09T03:20:00.000Z",
    );
    expect(formatSessionFreshnessLabel("2026-07-09T03:20:00.000Z")).toBe(
      "Updated 2026-07-09 03:20 UTC",
    );
  });

  it("omits session freshness labels for missing or malformed updatedAt values", () => {
    expect(normalizeSessionUpdatedAt(null)).toBeNull();
    expect(normalizeSessionUpdatedAt("not-a-date")).toBeNull();
    expect(formatSessionFreshnessLabel(undefined)).toBeNull();
    expect(formatSessionFreshnessLabel("not-a-date")).toBeNull();
  });

  it("formats available command summaries for empty, singular, and plural counts", () => {
    expect(formatAvailableCommandsSummary(null)).toBe("No commands available");
    expect(
      formatAvailableCommandsSummary({
        sessionUpdate: "available_commands_update",
        updatedAt: 1,
        commands: [],
      }),
    ).toBe("No commands available");
    expect(
      formatAvailableCommandsSummary({
        sessionUpdate: "available_commands_update",
        updatedAt: 1,
        commands: [
          {
            id: "cmd-1",
            name: "status",
            description: null,
            inputHint: null,
            source: "appCommand",
          },
        ],
      }),
    ).toBe("1 command available");
    expect(
      formatAvailableCommandsSummary({
        sessionUpdate: "available_commands_update",
        updatedAt: 1,
        commands: [
          {
            id: "cmd-1",
            name: "status",
            description: null,
            inputHint: null,
            source: "appCommand",
          },
          {
            id: "cmd-2",
            name: "$skill",
            description: null,
            inputHint: null,
            source: "extension",
          },
        ],
      }),
    ).toBe("2 commands available");
  });

  it("keeps non-command raw events as timeline content", () => {
    const item = toTimelineItem("run-1", {
      type: "raw",
      method: "session/update",
      payload: { sessionUpdate: "other_update" },
    });

    expect(item.group).toBe("raw");
    expect(item.title).toBe("session/update");
    expect(item.body).toContain("other_update");
  });

  it("shows Ralph loop iteration number and status", () => {
    const item = toTimelineItem("run-1", {
      type: "ralphLoop",
      iteration: 2,
      maxIterations: 5,
      status: "completed",
    });

    expect(item.group).toBe("lifecycle");
    expect(item.title).toBe("Ralph loop 2/5");
    expect(item.body).toBe("iteration 2/5: completed");
    expect(item.tone).toBe("success");
  });

  it("preserves tool file changes when a completion update has no file changes", () => {
    const started = toTimelineItem("run-1", {
      type: "tool",
      toolCallId: "tool-1",
      status: "in_progress",
      title: "Edit file",
      locations: ["src/app.ts"],
      fileChanges: [
        {
          path: "src/app.ts",
          oldPath: null,
          kind: "modified",
          status: "inProgress",
          diff: "@@ -1 +1 @@\n-old\n+new",
          content: null,
          binary: false,
          truncated: false,
          message: null,
        },
      ],
    });
    const completed = toTimelineItem("run-1", {
      type: "tool",
      toolCallId: "tool-1",
      status: "completed",
      title: "",
      locations: [],
    });

    const [merged] = appendOneTimelineItem([started], completed);

    expect(merged.event.type).toBe("tool");
    if (merged.event.type !== "tool") {
      return;
    }
    expect(merged.event.fileChanges).toHaveLength(1);
    expect(merged.event.fileChanges?.[0]).toMatchObject({
      path: "src/app.ts",
      status: "completed",
    });
  });

  it("replaces matching tool file changes during merge", () => {
    const initial = toTimelineItem("run-1", {
      type: "tool",
      toolCallId: "tool-1",
      status: "in_progress",
      title: "Write file",
      locations: ["src/app.ts"],
      fileChanges: [
        {
          path: "src/app.ts",
          oldPath: null,
          kind: "modified",
          status: "inProgress",
          diff: "@@ -1 +1 @@\n-old\n+new",
          content: null,
          binary: false,
          truncated: false,
          message: null,
        },
      ],
    });
    const update = toTimelineItem("run-1", {
      type: "tool",
      toolCallId: "tool-1",
      status: "completed",
      title: "Write file",
      locations: ["src/app.ts"],
      fileChanges: [
        {
          path: "src/app.ts",
          oldPath: null,
          kind: "modified",
          status: "completed",
          diff: "@@ -1 +1,2 @@\n old\n+new",
          content: null,
          binary: false,
          truncated: false,
          message: null,
        },
        {
          path: "src/other.ts",
          oldPath: null,
          kind: "added",
          status: "completed",
          diff: null,
          content: "export {};\n",
          binary: false,
          truncated: false,
          message: null,
        },
      ],
    });

    const [merged] = appendOneTimelineItem([initial], update);

    expect(merged.event.type).toBe("tool");
    if (merged.event.type !== "tool") {
      return;
    }
    expect(merged.event.fileChanges).toHaveLength(2);
    expect(merged.event.fileChanges?.[0].diff).toContain("+new");
    expect(merged.event.fileChanges?.[1]).toMatchObject({ path: "src/other.ts", kind: "added" });
  });

  it("does not overwrite unavailable file change status on later tool completion", () => {
    const initial = toTimelineItem("run-1", {
      type: "tool",
      toolCallId: "tool-1",
      status: "in_progress",
      title: "Write binary",
      locations: ["asset.bin"],
      fileChanges: [
        {
          path: "asset.bin",
          oldPath: null,
          kind: "modified",
          status: "unavailable",
          diff: null,
          content: null,
          binary: true,
          truncated: false,
          message: "Binary content cannot be displayed.",
        },
      ],
    });
    const completed = toTimelineItem("run-1", {
      type: "tool",
      toolCallId: "tool-1",
      status: "completed",
      title: "",
      locations: [],
    });

    const [merged] = appendOneTimelineItem([initial], completed);

    expect(merged.event.type).toBe("tool");
    if (merged.event.type !== "tool") {
      return;
    }
    expect(merged.event.fileChanges?.[0].status).toBe("unavailable");
  });

  it("updates matching permission requests with the selected result", () => {
    const request = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "Run command",
      input: { command: "pnpm test" },
      options: [
        { name: "Allow", kind: "allow_once", optionId: "allow" },
        { name: "Deny", kind: "reject_once", optionId: "deny" },
      ],
      requiresResponse: true,
    });
    const result = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "Run command",
      input: { command: "pnpm test" },
      options: [
        { name: "Allow", kind: "allow_once", optionId: "allow" },
        { name: "Deny", kind: "reject_once", optionId: "deny" },
      ],
      selected: "Allow",
      requiresResponse: false,
    });

    const [merged] = appendOneTimelineItem([request], result);

    expect(appendOneTimelineItem([request], result)).toHaveLength(1);
    expect(merged.id).toBe(request.id);
    expect(merged.createdAt).toBe(request.createdAt);
    expect(merged.body).not.toContain("waiting for approval");
    expect(merged.body).toContain("selected: Allow");
    expect(merged.event.type).toBe("permission");
    if (merged.event.type !== "permission") {
      return;
    }
    expect(merged.event.requiresResponse).toBe(false);
    expect(merged.event.selected).toBe("Allow");
  });

  it.each([
    ["approval", "Allow"],
    ["rejection", "Deny"],
    ["cancellation", "Cancel"],
    ["no selection", undefined],
  ])("keeps one completed permission item for %s", (_scenario, selected) => {
    const request = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "Run command",
      input: null,
      options: [],
      requiresResponse: true,
    });
    const result = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "Run command",
      input: null,
      options: [],
      selected,
      requiresResponse: false,
    });

    const items = appendOneTimelineItem([request], result);

    expect(items).toHaveLength(1);
    expect(items[0].body).toContain(`selected: ${selected ?? "none"}`);
    expect(items[0].event).toMatchObject({
      type: "permission",
      permissionId: "permission-1",
      requiresResponse: false,
    });
  });

  it("updates only the matching item when multiple permissions are pending", () => {
    const first = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "First command",
      input: null,
      options: [],
      requiresResponse: true,
    });
    const second = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-2",
      title: "Second command",
      input: null,
      options: [],
      requiresResponse: true,
    });
    const firstResult = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "First command",
      input: null,
      options: [],
      selected: "Allow",
      requiresResponse: false,
    });

    const items = appendOneTimelineItem([first, second], firstResult);

    expect(items).toHaveLength(2);
    expect(items[0].event).toMatchObject({ permissionId: "permission-1", requiresResponse: false });
    expect(items[1].event).toMatchObject({ permissionId: "permission-2", requiresResponse: true });
  });

  it("does not restore a stale pending state after a completed permission is replayed", () => {
    const request = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "Run command",
      input: null,
      options: [],
      requiresResponse: true,
    });
    const result = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "Run command",
      input: null,
      options: [],
      selected: "Allow",
      requiresResponse: false,
    });
    const completed = appendOneTimelineItem([request], result);

    const replayed = appendOneTimelineItem(completed, request);

    expect(replayed).toBe(completed);
    expect(replayed).toHaveLength(1);
    expect(replayed[0].event).toMatchObject({ requiresResponse: false, selected: "Allow" });
  });

  it("keeps permission requests isolated by run id", () => {
    const firstRunRequest = toTimelineItem("run-1", {
      type: "permission",
      permissionId: "permission-1",
      title: "Run command",
      input: null,
      options: [],
      requiresResponse: true,
    });
    const secondRunResult = toTimelineItem("run-2", {
      type: "permission",
      permissionId: "permission-1",
      title: "Run command",
      input: null,
      options: [],
      selected: "Deny",
      requiresResponse: false,
    });

    const items = appendOneTimelineItem([firstRunRequest], secondRunResult);

    expect(items).toHaveLength(2);
    expect(items[0].runId).toBe("run-1");
    expect(items[1].runId).toBe("run-2");
  });

  it("deduplicates tool locations while merging updates", () => {
    const initial = toTimelineItem("run-1", {
      type: "tool",
      toolCallId: "tool-1",
      status: "in_progress",
      title: "Edit file",
      locations: ["src/app.ts", "src/app.ts"],
    });
    const update = toTimelineItem("run-1", {
      type: "tool",
      toolCallId: "tool-1",
      status: "completed",
      title: "Edit file",
      locations: ["src/app.ts", "src/app.ts"],
    });

    const [merged] = appendOneTimelineItem([initial], update);

    expect(merged.event.type).toBe("tool");
    if (merged.event.type !== "tool") {
      return;
    }
    expect(merged.event.locations).toEqual(["src/app.ts"]);
  });
});

it("keeps identical tool IDs in separate runs and records each anonymous call", () => {
  const event = { type: "tool" as const, toolCallId: "same", title: "read", status: "completed", locations: [] };
  let items = [toTimelineItem("first", event)];
  items = appendOneTimelineItem(items, toTimelineItem("second", event));
  for (let i = 0; i < 2; i++) items = appendOneTimelineItem(items, toTimelineItem("second", { ...event, toolCallId: undefined }));
  expect(items).toHaveLength(4);
});

it("keeps the journal event identity when a later chunk extends a message", () => {
  const first = toTimelineItem("r", { type: "agentMessage", text: "one" }, "event-one");
  const second = toTimelineItem("r", { type: "agentMessage", text: " two" }, "event-two");
  const items = appendOneTimelineItem([first], second);
  expect(items.map(({ id, body }) => [id, body])).toEqual([["event-one", "one two"]]);
});

describe("shared run transcript", () => {
  const fixtures = new URL("../../../../../../crates/workbench-protocol/fixtures/transcript/", import.meta.url);
  it("reduces the journal into the same ordered rows as aw-tui", () => {
    const events: Array<{ runId: string; eventId: string; event: TimelineRunEvent }> =
      JSON.parse(readFileSync(new URL("events.json", fixtures), "utf8"));
    const expected = JSON.parse(readFileSync(new URL("expected.json", fixtures), "utf8"));
    const rows = events.reduce<TimelineItem[]>((items, { runId, eventId, event }) =>
      appendOneTimelineItem(items, toTimelineItem(runId, event, eventId)), []);
    expect(rows.map(({ event, body, title }) => {
      switch (event.type) {
        case "userMessage": return ["user", body, null, null];
        case "agentMessage": return ["agent", body, null, null];
        case "thought": return ["thought", body, null, null];
        case "tool": return ["tool", title, event.toolCallId ?? null, event.status];
        case "permission": return ["permission", event.title, null, event.selected ?? null];
        case "lifecycle": return ["lifecycle", body, null, event.status];
        default: throw new Error(`Unexpected row ${event.type}`);
      }
    })).toEqual(expected);
  });

  it("retains command, output and paths across partial tool updates and errors", () => {
    const command = { type: "tool", title: "Run pwd", toolCallId: "cmd", status: "running", output: "/work", locations: ["src"] } as const;
    const update = { ...command, title: "id=cmd", status: "pending", locations: [], output: undefined };
    const items = appendOneTimelineItem([toTimelineItem("r", { ...command, locations: [...command.locations] })], toTimelineItem("r", update));
    expect(items[0]).toMatchObject({ title: "Run pwd", body: "Run pwd\n/work\npath: src", event: { status: "running", output: "/work" } });
    const ended = appendOneTimelineItem(items, toTimelineItem("r", { type: "error", message: "disconnected" }));
    expect(ended[0].event).toMatchObject({ status: "ended_without_result", output: "/work" });
  });

  it("interrupts streamed text when an earlier permission is answered", () => {
    const permission = { type: "permission" as const, permissionId: "p", title: "Test", options: [], requiresResponse: true };
    const events: TimelineRunEvent[] = [permission, { type: "thought", text: "before" },
      { ...permission, requiresResponse: false, selected: "allow" }, { type: "thought", text: "after" }];
    const items = events.reduce<TimelineItem[]>((current, event) => appendOneTimelineItem(current, toTimelineItem("r", event)), []);
    expect(items.map(item => item.body)).toEqual(["Test\nselected: allow", "before", "after"]);
  });
});
