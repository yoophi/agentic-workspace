// @vitest-environment happy-dom
import React from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import type {
  AgentChatSnapshot,
  ChatSession,
} from "@yoophi/workbench-agent-client";
import type { RunEvent } from "@yoophi/workbench-client";
import { ChatPage } from "@/pages/chat-page";
import * as workspace from "@/entities/session/workspace";

vi.mock("@/entities/session/workspace", async (original) => ({
  ...(await original<typeof workspace>()),
  chooseFolder: vi.fn(),
  workspaceClient: vi.fn(),
  listFolder: vi.fn(),
}));
const ok = (output: unknown) => ({ kind: "ok", output });
const send = vi.fn(async () => ok(null));
const respondPermission = vi.fn(async () => ok(null));
const closeWorkspace = vi.fn(async () => ok(null));
let notify: (s: AgentChatSnapshot) => void;
let session: ChatSession;
function publish(changes: Partial<ChatSession> = {}) {
  session = { ...session, ...changes };
  notify({ connection: "connected", disposed: false, sessions: [session] });
}
const event = (sequence: number, event: RunEvent) => ({ sequence, event });
async function click(text: string) {
  fireEvent.click(await screen.findByRole("button", { name: text }));
}
beforeEach(() => {
  vi.clearAllMocks();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  vi.mocked(workspace.chooseFolder).mockResolvedValue("/tmp/first");
  vi.mocked(workspace.listFolder).mockResolvedValue([
    { path: "note.ts", directory: false },
  ]);
  vi.mocked(workspace.workspaceClient).mockReturnValue({
    subscribe(fn: typeof notify) {
      notify = fn;
      return () => {};
    },
    dispose() {},
    connect: async () => ok({ benchId: "b" }),
    listAgents: async () =>
      ok([
        {
          id: "codex",
          label: "Codex",
          models: [{ id: "test", label: "Test model" }],
        },
      ]),
    createSession: async ({ runId }: { runId: string }) => {
      publish({
        id: runId,
        label: "chat",
        agentId: "codex",
        status: "ready",
        messages: [],
        events: [],
        permissions: [],
        lastSequence: 0,
        historyIncomplete: false,
      });
      return ok({ id: runId });
    },
    send,
    respondPermission,
    closeWorkspace,
  } as unknown as ReturnType<typeof workspace.workspaceClient>);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
it("replays the 21 elements in one conversation, denies permission and drains a queued turn once", async () => {
  render(<ChatPage />);
  await click("폴더 선택");
  await click("프로젝트 구조를 설명해 줘");
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toContain(
    "프로젝트 구조",
  );
  await click("파일 경로 첨부");
  await click("note.ts");
  await click("메시지 보내기");
  await waitFor(() => expect(send).toHaveBeenCalledTimes(1));
  expect(send.mock.calls[0]).toContain("프로젝트 구조를 설명해 줘 note.ts");
  const tool = {
    type: "tool",
    toolCallId: "tool-1",
    title: "spawn_agent",
    status: "completed",
    locations: [],
    output: JSON.stringify({
      testResults: [
        { assertionResults: [{ title: "parses input", status: "passed" }] },
      ],
    }),
  } as const;
  act(() =>
    publish({
      status: "busy",
      events: [
        event(1, { type: "userMessage", text: "inspect" }),
        event(2, { type: "thought", text: "Reading project files" }),
        event(3, {
          type: "plan",
          entries: [{ status: "completed", content: "Read files" }],
        }),
        event(4, { ...tool, locations: [] }),
        event(5, {
          type: "terminal",
          operation: "run",
          message: "test output",
        }),
        event(6, {
          type: "diagnostic",
          message: "Error: a\n    at test (file.ts:1)",
        }),
        event(7, {
          type: "agentMessage",
          text: "See [reference](https://example.org/docs)",
        }),
        event(8, { type: "usage", used: 5, size: 100 }),
        event(9, {
          type: "lifecycle",
          status: "promptCompleted",
          message: "done",
        }),
      ],
      permissions: [
        {
          id: "p",
          title: "Write file?",
          input: { path: "a" },
          options: [{ name: "거절", optionId: "reject", kind: "reject_once" }],
          responding: false,
        },
      ],
    }),
  );
  expect(document.querySelector('[data-slot="message-header"]')).toBeNull();
  expect(document.querySelector('[data-element="Chat"]')?.textContent).not.toContain("Reading project files");
  expect(document.querySelector('.session-statusline [data-element="Reasoning"]')?.textContent).toBe("Reading project files");
  await click("거절");
  expect(respondPermission.mock.calls[0]).toContain("reject");
  expect(screen.getByText("...")).toBeTruthy();
  expect(screen.queryByText("Error: a")).toBeNull();
  expect(screen.getByText("parses input · passed")).toBeTruthy();
  expect(screen.getByRole("button", { name: "전체 작업 기록" }).closest("form")).toBeNull();
  await click("전체 작업 기록");
  expect(screen.queryByText("...")).toBeNull();
  expect(screen.getByText("Error: a")).toBeTruthy();
  expect(screen.getByText("at test (file.ts:1)", {exact:false})).toBeTruthy();
  for (const name of [
    "Chat",
    "Message",
    "Prompt Input",
    "Reasoning",
    "Chain of Thought",
    "Checkpoint",
    "Confirmation",
    "Plan",
    "Task",
    "Subagent",
    "Tool",
    "Terminal",
    "Test Results",
    "Stack Trace",
    "Inline Citation",
    "Sources",
    "Context",
  ]) {
    expect(
      document.querySelector(`[data-element="${name}"]`),
      name,
    ).toBeTruthy();
  }
  const context = document.querySelector('[aria-label="컨텍스트 사용량"]')!;
  expect(context.closest("footer")).toBeTruthy();
  expect(context.closest('[role="status"]')).toBeTruthy();
  expect(screen.getByRole("button", { name: "모델" })).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox"), {
    target: { value: "queued task" },
  });
  await click("메시지 보내기");
  expect(await screen.findByText("대기 중인 메시지 1개")).toBeTruthy();
  act(() => publish({ status: "ready", permissions: [] }));
  await waitFor(() => expect(send).toHaveBeenCalledTimes(2));
  act(() => publish());
  expect(send).toHaveBeenCalledTimes(2);
  vi.mocked(workspace.chooseFolder).mockResolvedValue("/tmp/second");
  await click("first");
  await waitFor(() =>
    expect(workspace.workspaceClient).toHaveBeenLastCalledWith("/tmp/second"),
  );
  expect(closeWorkspace).toHaveBeenCalledTimes(1);
});
