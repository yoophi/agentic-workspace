// @vitest-environment happy-dom

import { toTimelineItem } from "@/entities/agent-run/model/format";
import { act } from "react";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import type {
  AgentDescriptor,
  AgentRunSettings,
  AgentToolCommandCandidate,
  AgentToolCommandCandidateResponse,
} from "@/entities/agent-run/model/types";

import {
  cleanupAgentRunPanelTests,
  renderAgentRunPanel,
  setRunEventEmitter,
  waitForAgentRunPanel,
} from "./agent-run-panel.test-harness";
import {
  compatTransport,
  MESSAGE_NOT_APPLIED,
  MESSAGE_RESULT_UNKNOWN,
  setTransport,
} from "@/shared/api/transport";
import type { InvokeOptions } from "@/shared/api/transport";
import {
  startCompatSimulatingServer,
  type CompatSimulatingServer,
} from "@/shared/api/transport/testing/compat-simulating-server";

const { invokeMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
}));

let toolCommandCandidateResponse: AgentToolCommandCandidateResponse;
let loadToolCommandCandidates: () => Promise<AgentToolCommandCandidateResponse>;
let savedRunSettings: AgentRunSettings | null;
let loadAgents: () => Promise<AgentDescriptor[]>;

const codexAgents: AgentDescriptor[] = [
  {
    id: "codex",
    label: "Codex",
    command: "codex-acp",
    models: [{ id: "gpt-5.6", label: "GPT-5.6" }],
    efforts: [
      { id: "low", label: "Low" },
      { id: "high", label: "High" },
    ],
    contextSizes: [{ id: "large", label: "Large" }],
  },
];

const mixedCommandCandidates: AgentToolCommandCandidate[] = [
  {
    id: "session:set_window_title",
    name: "set_window_title",
    description: "Change the current Worktree Session window title.",
    insertText: "$set_window_title",
    source: "sessionTool",
    scope: { runId: "run-autocomplete", agentId: "codex", workingDirectory: "/tmp/repo" },
  },
  {
    id: "app:goal",
    name: "goal",
    description: "Manage the current AW goal.",
    insertText: "/goal",
    source: "appCommand",
    scope: { agentId: "codex", workingDirectory: "/tmp/repo" },
  },
  {
    id: "extension:speckit-implement",
    name: "speckit-implement",
    description: "Execute the current specification tasks.",
    insertText: "$speckit-implement",
    source: "extension",
    scope: { agentId: "codex", workingDirectory: "/tmp/repo" },
  },
];

beforeEach(() => {
  invokeMock.mockReset();
  toolCommandCandidateResponse = { status: "empty", candidates: [] };
  savedRunSettings = null;
  loadAgents = async () => codexAgents;
  loadToolCommandCandidates = async () => toolCommandCandidateResponse;
  invokeMock.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
    switch (command) {
      case "window_worktree_benches":
        return [];
      case "list_agents":
        return loadAgents();
      case "get_agent_run_settings":
        return savedRunSettings;
      case "list_agent_tool_command_candidates":
        return loadToolCommandCandidates();
      case "list_provider_sessions":
      case "list_saved_prompts":
        return [];
      case "save_agent_run_settings":
        return args?.settings;
      case "discard_agent_exchange_delivery":
      case "send_prompt_to_run":
        return null;
      case "start_agent_run": {
        const request = args?.request as
          | { runId?: string; goal?: string; agentId?: string }
          | undefined;
        return {
          id: request?.runId ?? "run-test",
          goal: request?.goal ?? "",
          agentId: request?.agentId ?? "codex",
        };
      }
      default:
        throw new Error(`Unhandled AgentRunPanel test command: ${command}`);
    }
  });
});

afterEach(async () => {
  await cleanupAgentRunPanelTests();
});

// 043 T027(FR-012): 같은 시나리오·같은 기대값을 호환 경로와 네트워크 경로(실제 루프백 HTTP의 가짜 Workbench 서버 →
// 실제 fetch → call client → HttpTransport)에서 모두 돌린다. 가짜 서버는 받은 operation을 command 인자로 되돌려 같은
// `invokeMock`을 부르므로 호출 기록 단정도 두 경로에서 같은 뜻이다.
describe.each(["compat", "http"] as const)("AgentRunPanel user boundary [%s]", (path) => {
  let server: CompatSimulatingServer | undefined;

  beforeAll(async () => {
    if (path === "http") {
      server = await startCompatSimulatingServer((command, args) => invokeMock(command, args));
    }
  });

  afterAll(async () => {
    setTransport(compatTransport);
    setRunEventEmitter(undefined);
    await server?.close();
  });

  beforeEach(() => {
    setTransport(path === "http" && server ? server.transport : compatTransport);
    // 네트워크 경로의 run 이벤트는 창 삽입이 아니라 서버 스트림(`run:<id>`)으로 온다.
    setRunEventEmitter(
      path === "http" && server
        ? (envelope) => void server?.hub.publish(`run:${envelope.runId}`, envelope.event, "run.event.v1")
        : undefined,
    );
  });

  it("reloads the worktree-scoped Codex model and effort selections", async () => {
    let finishLoadingAgents: ((agents: AgentDescriptor[]) => void) | undefined;
    loadAgents = () =>
      new Promise<AgentDescriptor[]>((resolve) => {
        finishLoadingAgents = resolve;
      });
    savedRunSettings = {
      workingDirectory: "/tmp/agent-run-panel-restored-settings",
      agentId: "codex",
      permissionMode: "default",
      modelId: "gpt-5.6",
      effortId: "high",
      contextSize: "default",
      sessionMode: "new",
    };
    await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/agent-run-panel-restored-settings",
    });

    await waitForAgentRunPanel(() => invocationsFor("get_agent_run_settings").length > 0);
    finishLoadingAgents?.(codexAgents);

    await waitForAgentRunPanel(() =>
      document
        .querySelector("button[aria-label='primary-agent-run model']")
        ?.textContent?.includes("GPT-5.6") ?? false,
    );
    expect(
      document.querySelector("button[aria-label='primary-agent-run effort']")?.textContent,
    ).toContain("High");
  });

  it.each(["active", "cancelled"] as const)(
    "confirms only a still-active run after a delayed start response (%s)",
    async (outcome) => {
      let release!: () => void;
      const gate = new Promise<void>((resolve) => { release = resolve; });
      const base = invokeMock.getMockImplementation();
      invokeMock.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
        if (command === "start_agent_run") await gate;
        return base?.(command, args);
      });
      const onRunStateChange = vi.fn();
      const panel = await renderAgentRunPanel({
        panelId: "primary-agent-run",
        workingDirectory: "/tmp/start-registration",
        externalPromptRequest: { id: "request", text: "start", delivery: "send" },
        onRunStateChange,
      });
      try {
        await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);
        const { request: { runId } } = invocationsFor("start_agent_run")[0] as { request: { runId: string } };
        expect(onRunStateChange).toHaveBeenLastCalledWith(expect.objectContaining({
          activeRunId: runId, isRunning: true, startPending: true,
        }));
        if (outcome === "cancelled") {
          await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "cancelled", message: "done" } });
          await waitForAgentRunPanel(() => onRunStateChange.mock.lastCall?.[0].isRunning === false);
        }
        await act(async () => release());
        if (outcome === "active") {
          await waitForAgentRunPanel(() => onRunStateChange.mock.lastCall?.[0].startPending === false);
          expect(onRunStateChange.mock.lastCall?.[0].activeRunId).toBe(runId);
        } else {
          expect(onRunStateChange).not.toHaveBeenCalledWith(expect.objectContaining({
            activeRunId: runId, startPending: false,
          }));
        }
      } finally {
        release();
      }
    },
  );

  it("renders submitted and remote prompts only from events and recalls both", async () => {
    const panel = await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/prompt-journal",
      externalPromptRequest: { id: "request", text: "local submission", delivery: "send" },
    });
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);
    const { request } = invocationsFor("start_agent_run")[0] as { request: { runId: string } };
    const log = panel.container.querySelector('[role="log"]')!;
    expect(log.textContent).not.toContain("local submission");
    for (const text of ["local submission", "remote submission"]) {
      await panel.emitRunEvent({ runId: request.runId, event: { type: "userMessage", text } });
      await waitForAgentRunPanel(() => Boolean(log.textContent?.includes(text)));
      expect(log.textContent!.split(text)).toHaveLength(2);
    }
    await panel.enterPrompt("draft");
    await panel.pressPromptKey("ArrowUp", { selectionStart: 0, selectionEnd: 0 });
    expect(panel.promptValue()).toBe("remote submission");
    await panel.pressPromptKey("ArrowUp", { selectionStart: 0, selectionEnd: 0 });
    expect(panel.promptValue()).toBe("local submission");
  });

  it("retains journal output after a prompt error releases the composer", async () => {
    const settled = vi.fn();
    const panel = await renderAgentRunPanel({
      panelId: "primary-agent-run", workingDirectory: "/tmp/failed-run-journal", onRunSettled: settled,
      externalPromptRequest: { id: "request", text: "start", delivery: "send" },
    });
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);
    const { request: { runId } } = invocationsFor("start_agent_run")[0] as { request: { runId: string } };
    await panel.emitRunEvent({ runId, event: { type: "error", message: "provider error" } });
    await panel.emitRunEvent({ runId, event: { type: "diagnostic", message: "process exited" } });
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "completed", message: "done" } });
    const log = panel.container.querySelector('[role="log"]')!;
    expect(log.textContent).toContain("provider error");
    expect(log.textContent).toContain("process exited");
    expect(log.textContent).toContain("Completed");
    expect(settled).toHaveBeenCalledTimes(1);
  });

  it("shows compact Codex settings in the panel composer and sends selections", async () => {
    const panel = await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/agent-run-panel-codex-settings",
    });

    await waitForAgentRunPanel(() =>
      Boolean(document.querySelector("button[aria-label='primary-agent-run model']")),
    );
    const model = document.querySelector<HTMLButtonElement>(
      "button[aria-label='primary-agent-run model']",
    );
    const effort = document.querySelector<HTMLButtonElement>(
      "button[aria-label='primary-agent-run effort']",
    );
    expect(model?.textContent).toContain("Provider default");
    expect(effort?.textContent).toContain("Provider default");

    await panel.selectOption("primary-agent-run model", "GPT-5.6");
    await panel.selectOption("primary-agent-run effort", "High");
    await panel.rerender({
      externalPromptRequest: {
        id: "production-composer-request",
        text: "Use the selected Codex configuration",
        delivery: "send",
      },
    });
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);

    expect(invocationsFor("start_agent_run")[0]).toMatchObject({
      request: {
        modelId: "gpt-5.6",
        effortId: "high",
      },
    });
    expect(model?.disabled).toBe(true);
    expect(effort?.disabled).toBe(true);

    await waitForAgentRunPanel(() =>
      invocationsFor("save_agent_run_settings").some(
        (args) =>
          (args as { settings?: { effortId?: string } }).settings?.effortId === "high",
      ),
    );
  });

  it("persists a focused additional panel selection through the main worktree owner", async () => {
    let worktreeRunConfiguration: { modelId: string; effortId: string } = {
      modelId: "providerDefault",
      effortId: "providerDefault",
    };
    const onWorktreeRunConfigurationChange = vi.fn((configuration) => {
      worktreeRunConfiguration = configuration;
    });
    const extraPanel = await renderAgentRunPanel({
      panelId: "extra-agent-run",
      workingDirectory: "/tmp/agent-run-panel-shared-settings",
      variant: "extra",
      worktreeRunConfiguration,
      onWorktreeRunConfigurationChange,
    });

    await extraPanel.selectOption("extra-agent-run model", "GPT-5.6");
    await extraPanel.selectOption("extra-agent-run effort", "High");
    await waitForAgentRunPanel(
      () => worktreeRunConfiguration?.modelId === "gpt-5.6" && worktreeRunConfiguration.effortId === "high",
    );
    await extraPanel.unmount();

    await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/agent-run-panel-shared-settings",
      worktreeRunConfiguration,
    });

    await waitForAgentRunPanel(
      () =>
        document
          .querySelector("button[aria-label='primary-agent-run effort']")
          ?.textContent?.includes("High") ?? false,
    );
    await waitForAgentRunPanel(() => invocationsFor("save_agent_run_settings").length > 0);
    const saveInvocations = invocationsFor("save_agent_run_settings");
    expect(saveInvocations[saveInvocations.length - 1]).toMatchObject({
      settings: { modelId: "gpt-5.6", effortId: "high" },
    });
  });

  it("shows only slash command sources and applies the highlighted command", async () => {
    toolCommandCandidateResponse = {
      status: "ready",
      candidates: mixedCommandCandidates,
    };
    const panel = await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/agent-run-panel-main",
    });

    await panel.enterPrompt("/");
    // 후보를 다 불러온 목록을 기다린다(목록은 먼저 "Loading commands..."로 뜬다 — 네트워크 경로에서 드러난 대기 조건).
    await waitForLoadedSuggestions(panel.container);

    const suggestions = panel.container.querySelector("[role='listbox']")?.textContent ?? "";
    expect(suggestions).toContain("goal");
    expect(suggestions).toContain("Manage the current AW goal.");
    expect(suggestions).toContain("appCommand");
    expect(suggestions).not.toContain("set_window_title");
    expect(suggestions).not.toContain("speckit-implement");

    await panel.pressPromptKey("Enter");
    expect(panel.promptValue()).toBe("/goal");
    expect(panel.promptSelection()).toEqual({ start: 5, end: 5 });
    expect(invocationsFor("start_agent_run")).toEqual([]);
  });

  it("uses dollar command sources with keyboard and pointer selection in an additional panel", async () => {
    toolCommandCandidateResponse = {
      status: "ready",
      candidates: mixedCommandCandidates,
    };
    const panel = await renderAgentRunPanel({
      panelId: "extra-agent-run-1",
      workingDirectory: "/tmp/agent-run-panel-extra",
      variant: "extra",
    });

    await panel.enterPrompt("$");
    // 후보를 다 불러온 목록을 기다린다(목록은 먼저 "Loading commands..."로 뜬다 — 네트워크 경로에서 드러난 대기 조건).
    await waitForLoadedSuggestions(panel.container);

    const suggestions = panel.container.querySelector("[role='listbox']")?.textContent ?? "";
    expect(suggestions).toContain("set_window_title");
    expect(suggestions).toContain("sessionTool");
    expect(suggestions).toContain("speckit-implement");
    expect(suggestions).toContain("extension");
    expect(suggestions).not.toContain("Manage the current AW goal.");

    await panel.pressPromptKey("ArrowDown");
    await waitForAgentRunPanel(() =>
      Boolean(
        [...panel.container.querySelectorAll("[role='option']")].find(
          (option) =>
            option.textContent?.includes("set_window_title") &&
            option.getAttribute("aria-selected") === "true",
        ),
      ),
    );
    await panel.pressPromptKey("ArrowUp");
    await waitForAgentRunPanel(() =>
      Boolean(
        [...panel.container.querySelectorAll("[role='option']")].find(
          (option) =>
            option.textContent?.includes("speckit-implement") &&
            option.getAttribute("aria-selected") === "true",
        ),
      ),
    );
    await panel.pressPromptKey("ArrowDown");
    await panel.pressPromptKey("Tab");

    const keyboardSelection = "$set_window_title";
    expect(panel.promptValue()).toBe(keyboardSelection);
    expect(panel.promptSelection()).toEqual({
      start: keyboardSelection.length,
      end: keyboardSelection.length,
    });

    await panel.enterPrompt("$spec");
    await waitForAgentRunPanel(() =>
      panel.container.textContent?.includes("speckit-implement") ?? false,
    );
    await panel.selectSuggestionWithPointer("speckit-implement");

    const pointerSelection = "$speckit-implement";
    expect(panel.promptValue()).toBe(pointerSelection);
    expect(panel.promptSelection()).toEqual({
      start: pointerSelection.length,
      end: pointerSelection.length,
    });
    expect(invocationsFor("start_agent_run")).toEqual([]);
  });

  it("treats candidates for the other prefix as an empty source", async () => {
    toolCommandCandidateResponse = {
      status: "ready",
      candidates: [mixedCommandCandidates[0]],
    };
    const panel = await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/agent-run-panel-empty-slash",
    });

    await panel.enterPrompt("/");
    await waitForAgentRunPanel(() =>
      panel.container.textContent?.includes("No commands available") ?? false,
    );

    expect(panel.promptValue()).toBe("/");
    expect(panel.container.querySelectorAll("[role='option']")).toHaveLength(0);
  });

  it.each([
    ["loading", "Loading commands..."],
    ["empty", "No commands available"],
    ["noMatch", "No matching commands"],
    ["error", "Commands unavailable"],
  ] as const)("keeps prompt editing available in the %s fallback", async (status, message) => {
    let prompt = "/";
    if (status === "loading") {
      loadToolCommandCandidates = () =>
        new Promise<AgentToolCommandCandidateResponse>(() => undefined);
    } else if (status === "noMatch") {
      prompt = "/missing";
      toolCommandCandidateResponse = {
        status: "ready",
        candidates: [mixedCommandCandidates[1]],
      };
    } else if (status === "error") {
      loadToolCommandCandidates = async () => {
        throw new Error("candidate lookup failed");
      };
    }
    const panel = await renderAgentRunPanel({
      panelId: "extra-agent-run-1",
      workingDirectory: `/tmp/agent-run-panel-${status}`,
      variant: "extra",
    });

    await panel.enterPrompt(prompt);
    await waitForAgentRunPanel(() => panel.container.textContent?.includes(message) ?? false);
    expect(panel.promptValue()).toBe(prompt);

    await panel.pressPromptKey("Escape");
    await waitForAgentRunPanel(() => !panel.container.querySelector("[role='listbox']"));
    expect(panel.promptValue()).toBe(prompt);

    const continuedPrompt = `${prompt} keep typing`;
    await panel.enterPrompt(continuedPrompt);
    expect(panel.promptValue()).toBe(continuedPrompt);
  });

  it("launches the configured agent directly for the submitting tab", async () => {
    const panel = await renderAgentRunPanel({
      panelId: "session-tab-1",
      workingDirectory: "/tmp/agent-run-panel-main",
    });

    await waitForAgentRunPanel(() =>
      Boolean(panel.container.querySelector("button[aria-label='session-tab-1 model']")),
    );
    await panel.enterPrompt("Inspect the current worktree");
    await panel.pressPromptKey("Enter");
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);

    expect(invocationsFor("start_agent_run")).toMatchObject([
      {
        panelId: "session-tab-1",
        request: {
          goal: "Inspect the current worktree",
          agentId: "codex",
          cwd: "/tmp/agent-run-panel-main",
        },
      },
    ]);
    for (const label of ["model", "effort"]) {
      expect(
        panel.container.querySelector<HTMLButtonElement>(
          `button[aria-label='session-tab-1 ${label}']`,
        )?.disabled,
      ).toBe(true);
    }
  });

  it("starts a run for an exchange prompt with the exchange delivery key (043 T036)", async () => {
    const recordedBefore = server?.calls.length ?? 0;
    await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/agent-run-panel-main",
      externalPromptRequest: { id: "x-42", text: "Handle the peer request", exchangeRequestId: "x-42" },
    });
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);
    expect(invocationsFor("start_agent_run")[0]).toMatchObject({
      request: { goal: "Handle the peer request", cwd: "/tmp/agent-run-panel-main" },
    });
    if (path === "http") {
      // 네트워크 경로: 서버가 받은 run.start에 교환 요청 id로 만든 멱등성 키가 실린다.
      const starts = (server?.calls.slice(recordedBefore) ?? []).filter((call) => call.operation === "run.start");
      expect(starts.map((call) => call.idempotencyKey)).toEqual(["exchange-delivery:x-42"]);
    }
  });

  it("queues Send and Enter during startup and active turns, then sends each prompt in order", async () => {
    const panel = await renderAgentRunPanel({ workingDirectory: "/tmp/queue" });
    await panel.enterPrompt("Start");
    await panel.clickButton("Run");
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);
    const { request: { runId } } = invocationsFor("start_agent_run")[0] as { request: { runId: string } };
    await panel.enterPrompt("First follow-up");
    await panel.clickButton("Send");
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptSent", message: "started" } });
    await panel.enterPrompt("Second follow-up");
    await panel.pressPromptKey("Enter");
    expect(panel.promptValue()).toBe("");
    expect(queuedPromptButton(2, "제거")).not.toBeNull();
    await panel.emitRunEvent({ runId, event: { type: "sessionInfo", threadStatus: { type: "idle" } } });
    expect(invocationsFor("send_prompt_to_run")).toEqual([]);
    expect(invocationsFor("steer_prompt_to_run")).toEqual([]);

    const completeTurn = () => panel.emitRunEvent({
      runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" },
    });
    await completeTurn();
    await waitForAgentRunPanel(() => invocationsFor("send_prompt_to_run").length === 1);
    expect(invocationsFor("send_prompt_to_run")).toEqual([{ runId, prompt: "First follow-up" }]);
    await completeTurn();
    await waitForAgentRunPanel(() => invocationsFor("send_prompt_to_run").length === 2);
    expect(invocationsFor("send_prompt_to_run")[1]).toEqual({ runId, prompt: "Second follow-up" });
    expect(queuedPromptButton(1, "제거")).toBeNull();
  });

  it("discards a removed exchange prompt on the server and does not steer it", async () => {
    const panel = await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/agent-run-panel-main",
      externalPromptRequest: { id: "start-1", text: "Work on the task", delivery: "send" },
    });
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);
    const runId = (invocationsFor("start_agent_run")[0] as { request: { runId: string } }).request.runId;
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptSent", message: "sent" } });

    await panel.rerender({
      externalPromptRequest: {
        id: "x-7",
        text: "Handle the peer request",
        delivery: "queue",
        exchangeRequestId: "x-7",
      },
    });
    await waitForAgentRunPanel(() => queuedPromptButton(1, "제거") !== null);
    await panel.rerender({
      externalPromptRequest: { id: "manual-2", text: "A plain follow-up", delivery: "queue" },
    });
    await waitForAgentRunPanel(() => queuedPromptButton(2, "제거") !== null);

    expect(queuedPromptButton(1, "즉시 전송")).toBeNull();
    expect(queuedPromptButton(2, "즉시 전송")).toBeNull();

    await act(async () => {
      queuedPromptButton(1, "제거")?.click();
    });
    await waitForAgentRunPanel(() => invocationsFor("discard_agent_exchange_delivery").length === 1);
    expect(invocationsFor("discard_agent_exchange_delivery")).toEqual([{ requestId: "x-7" }]);
    await waitForAgentRunPanel(() => !panel.container.textContent?.includes("Handle the peer request"));

    // 남은 일반 항목의 제거는 서버를 부르지 않는다.
    await act(async () => {
      queuedPromptButton(1, "제거")?.click();
    });
    await waitForAgentRunPanel(() => queuedPromptButton(1, "제거") === null);
    expect(invocationsFor("discard_agent_exchange_delivery")).toHaveLength(1);
    expect(invocationsFor("steer_prompt_to_run")).toEqual([]);

    // turn이 끝나도 지운 교환은 보내지 않는다.
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    expect(
      invocationsFor("send_prompt_to_run").filter(
        (args) => (args as { continuation?: unknown }).continuation !== undefined,
      ),
    ).toEqual([]);
  });

  it("drives the same prompt and run-event contract in an additional panel", async () => {
    const panel = await renderAgentRunPanel({
      panelId: "extra-agent-run-1",
      workingDirectory: "/tmp/agent-run-panel-extra",
      variant: "extra",
    });

    await panel.enterPrompt("Review the proposed change");
    await panel.clickButton("Run");
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);

    const startInvocation = invocationsFor("start_agent_run")[0] as {
      panelId: string;
      request: { runId: string };
    };
    expect(startInvocation).toMatchObject({
      panelId: "extra-agent-run-1",
      request: {
        goal: "Review the proposed change",
        agentId: "codex",
        cwd: "/tmp/agent-run-panel-extra",
        permissionMode: "default",
      },
    });

    await panel.emitRunEvent({
      runId: startInvocation.request.runId,
      event: {
        type: "agentMessage",
        text: "The additional panel received the agent response.",
      },
    });

    await waitForAgentRunPanel(() =>
      panel.container.textContent?.includes(
        "The additional panel received the agent response.",
      ) ?? false,
    );
  });
});

// Codex r8(apps medium): 취소가 서버에서 끝났는지 모르는 결과(네트워크 경로의 notApplied·unknown)는 "취소됨"이 아니다.
// run은 살아 있을 수 있으므로 패널은 대기열(서버가 이미 전달 확인한 교환 항목 포함)을 버리지 않고, 새 run을 시작하지
// 않는다. 실제 run 상태는 복구된 run 이벤트가 맞춘다: 살아 있으면 turn 끝에 교환이 이어 가기 표지로 전달되고, 실제로
// 취소됐으면 run 끝 이벤트가 패널을 정리한다(대상 run이 없는 교환은 서버가 세지 않는다). 결과 분류는 네트워크 경로에만
// 있으므로 여기서는 호환 transport 앞에 `cancel_agent_run` 결과만 1회 바꾸는 transport를 둔다(나머지는 그대로 통과).
describe("AgentRunPanel when a cancel is not known to have reached the server (Codex r8)", () => {
  let cancelOutcome: string | undefined;
  /** Codex r9: 다음 취소 한 번의 답을 붙잡는 문(열릴 때까지 답하지 않는다 — 그 사이 대기열이 바뀌는 순서). */
  let cancelGate: Promise<void> | undefined;
  /** 화면이 보낸 취소 요청 수(답을 받기 전에 센다). */
  let cancelRequests = 0;
  /** Codex r11: 다음 전달 포기 한 번의 답을 붙잡는 문과, 그 답을 실패로 바꾸는 오류. */
  let discardGate: Promise<void> | undefined;
  let discardOutcome: string | undefined;
  /** Codex r12: 화면이 보낸 `send_prompt_to_run`의 호출 옵션(멱등성 키). */
  let sendOptions: Array<{ args: unknown; options: unknown }> = [];
  /** HTTP 서버가 적용했지만 응답만 잃은 키. 같은 키의 성공 응답은 replay로 표시한다. */
  let appliedSendKeys = new Set<string>();

  beforeEach(() => {
    sendOptions = [];
    appliedSendKeys = new Set();
    cancelOutcome = undefined;
    cancelGate = undefined;
    cancelRequests = 0;
    discardGate = undefined;
    discardOutcome = undefined;
    setTransport({
      kind: "http",
      invoke: async <T,>(
        command: string,
        args?: Record<string, unknown>,
        options?: InvokeOptions,
      ): Promise<T> => {
        if (command === "send_prompt_to_run") {
          sendOptions.push({ args, options });
        }
        if (command === "discard_agent_exchange_delivery" && (discardGate || discardOutcome !== undefined)) {
          const gate = discardGate;
          const thrown = discardOutcome;
          discardGate = undefined;
          discardOutcome = undefined;
          await gate;
          if (thrown !== undefined) {
            // 기록은 남긴다(요청은 보냈다).
            await compatTransport.invoke<T>(command, args, options);
            throw thrown;
          }
        }
        if (command === "cancel_agent_run") {
          cancelRequests += 1;
          const gate = cancelGate;
          cancelGate = undefined;
          if (gate) {
            await gate;
          }
        }
        if (command === "cancel_agent_run" && cancelOutcome !== undefined) {
          const thrown = cancelOutcome;
          cancelOutcome = undefined;
          throw thrown;
        }
        try {
          const result = await compatTransport.invoke<T>(command, args, options);
          if (command === "send_prompt_to_run") {
            const key = options?.idempotencyKey;
            options?.onReply?.({ replayed: Boolean(key && appliedSendKeys.has(key)) });
          }
          return result;
        } catch (error) {
          if (command === "send_prompt_to_run" && error === MESSAGE_RESULT_UNKNOWN && options?.idempotencyKey) {
            appliedSendKeys.add(options.idempotencyKey);
          }
          throw error;
        }
      },
      listen: (event, callback) => compatTransport.listen(event, callback),
    });
    const base = invokeMock.getMockImplementation();
    invokeMock.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === "cancel_agent_run") {
        return null;
      }
      return base?.(command, args);
    });
  });

  afterAll(() => {
    setTransport(compatTransport);
  });

  async function busyRunWithAQueuedExchange() {
    const panel = await renderAgentRunPanel({
      panelId: "primary-agent-run",
      workingDirectory: "/tmp/agent-run-panel-main",
      externalPromptRequest: { id: "start-1", text: "Work on the task", delivery: "send" },
    });
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 1);
    const runId = (invocationsFor("start_agent_run")[0] as { request: { runId: string } }).request.runId;
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptSent", message: "sent" } });
    await panel.rerender({
      externalPromptRequest: { id: "x-7", text: "Handle the peer request", delivery: "queue", exchangeRequestId: "x-7" },
    });
    await waitForAgentRunPanel(() => queuedPromptButton(1, "제거") !== null);
    return { panel, runId };
  }

  function exchangeDeliveries() {
    return invocationsFor("send_prompt_to_run").filter(
      (args) => (args as { continuation?: { exchangeRequestId?: string } }).continuation?.exchangeRequestId === "x-7",
    );
  }

  it.each([
    ["notApplied", MESSAGE_NOT_APPLIED],
    ["unknown", MESSAGE_RESULT_UNKNOWN],
  ])("keeps the run and its queued exchange when a cancel is %s", async (_kind, error) => {
    const { panel, runId } = await busyRunWithAQueuedExchange();

    cancelOutcome = error;
    await panel.clickButton("Cancel");
    await waitForAgentRunPanel(() => panel.container.textContent?.includes(error) ?? false);

    expect(invocationsFor("discard_agent_exchange_delivery")).toEqual([]);
    expect(panel.container.textContent).toContain("Handle the peer request");
    expect(exchangeDeliveries(), "nothing is sent while the turn is still running").toEqual([]);

    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await waitForAgentRunPanel(() => exchangeDeliveries().length === 1);
  });

  it("lets the recovered run events settle a cancel that did apply: the run ends and nothing is delivered", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();

    cancelOutcome = MESSAGE_RESULT_UNKNOWN;
    await panel.clickButton("Cancel");
    await waitForAgentRunPanel(() => panel.container.textContent?.includes(MESSAGE_RESULT_UNKNOWN) ?? false);
    // 서버는 실제로 취소했다: 복구된 스트림에 run 끝이 온다.
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "cancelled", message: "cancelled" } });
    await waitForAgentRunPanel(() => !(panel.container.textContent?.includes("Handle the peer request") ?? true));
    expect(exchangeDeliveries()).toEqual([]);
  });

  function deferred() {
    let release!: () => void;
    const promise = new Promise<void>((resolve) => {
      release = resolve;
    });
    return { promise, release };
  }

  function deliveriesOf(requestId: string) {
    return invocationsFor("send_prompt_to_run").filter(
      (args) => (args as { continuation?: { exchangeRequestId?: string } }).continuation?.exchangeRequestId === requestId,
    );
  }

  it.each([
    ["unknown", MESSAGE_RESULT_UNKNOWN],
    ["notApplied", MESSAGE_NOT_APPLIED],
  ])("a turn that ended while a cancel was pending sends the queued exchange only after the cancel is %s", async (_kind, error) => {
    const { panel, runId } = await busyRunWithAQueuedExchange();

    const gate = deferred();
    cancelGate = gate.promise;
    cancelOutcome = error;
    await panel.clickButton("Cancel");
    await waitForAgentRunPanel(() => cancelRequests === 1);
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    expect(deliveriesOf("x-7"), "nothing is sent into a run whose cancel is pending").toEqual([]);
    await act(async () => {
      gate.release();
    });
    await waitForAgentRunPanel(() => panel.container.textContent?.includes(error) ?? false);

    await waitForAgentRunPanel(() => deliveriesOf("x-7").length === 1);
    expect(deliveriesOf("x-7")[0]).toMatchObject({ runId, prompt: "Handle the peer request" });
  });

  it.each([
    ["refused by the server", "discard refused by the server"],
    ["notApplied", MESSAGE_NOT_APPLIED],
  ])(
    "a discard that fails (%s) after the user starts another run does not revive the exchange in the new run",
    async (_kind, error) => {
      const { panel } = await busyRunWithAQueuedExchange();

      const gate = deferred();
      discardGate = gate.promise;
      discardOutcome = error;
      await act(async () => {
        queuedPromptButton(1, "제거")?.click();
      });
      await waitForAgentRunPanel(() => !(panel.container.textContent?.includes("Handle the peer request") ?? true));
      await panel.clickButton("Cancel");
      await panel.enterPrompt("Replacement run");
      await panel.clickButton("Run");
      await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 2);
      const replacement = (invocationsFor("start_agent_run")[1] as { request: { runId: string } }).request.runId;
      await panel.rerender({ externalPromptRequest: { id: "manual-3", text: "Follow-up work", delivery: "queue" } });
      await waitForAgentRunPanel(() => panel.container.textContent?.includes("Follow-up work") ?? false);
      await act(async () => {
        gate.release();
      });
      await waitForAgentRunPanel(() => panel.container.textContent?.includes(error) ?? false);

      expect(panel.container.textContent, "the old run's exchange is not revived in the new run's queue").not.toContain(
        "Handle the peer request",
      );
      await panel.emitRunEvent({ runId: replacement, event: { type: "lifecycle", status: "promptSent", message: "sent" } });
      await panel.emitRunEvent({
        runId: replacement,
        event: { type: "lifecycle", status: "promptCompleted", message: "done" },
      });
      await waitForAgentRunPanel(() =>
        invocationsFor("send_prompt_to_run").some((args) => (args as { prompt?: string }).prompt === "Follow-up work"),
      );
      expect(deliveriesOf("x-7"), "the old exchange never goes to the replacement run").toEqual([]);
      expect(
        invocationsFor("send_prompt_to_run").find((args) => (args as { prompt?: string }).prompt === "Follow-up work"),
      ).toMatchObject({ runId: replacement });
    },
  );

  // 같은 run이 살아 있는 동안의 포기 실패는 지금처럼 항목을 되돌린다(그 run에 전달할 교환이다).
  it("a discard that fails while its run is still active puts the exchange back", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    discardOutcome = "discard refused by the server";
    await act(async () => {
      queuedPromptButton(1, "제거")?.click();
    });
    await waitForAgentRunPanel(() => panel.container.textContent?.includes("discard refused by the server") ?? false);
    expect(panel.container.textContent).toContain("Handle the peer request");
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await waitForAgentRunPanel(() => deliveriesOf("x-7").length === 1);
  });

  // Codex r11: 서버가 교환 전달을 거절하면(대상 run 불일치 등 — 서버의 답인 오류) 그 교환을 대기열 선두에 다시 넣지 않는다.
  // 계속 거절돼 뒤 prompt를 막기 때문이다. 서버에 닿지 않은(notApplied) 전달만 다시 시도한다.
  it("a queued exchange whose delivery the server refuses is dropped instead of blocking later prompts", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    await panel.rerender({ externalPromptRequest: { id: "manual-3", text: "Follow-up work", delivery: "queue" } });
    await waitForAgentRunPanel(() => panel.container.textContent?.includes("Follow-up work") ?? false);
    const base = invokeMock.getMockImplementation();
    invokeMock.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (
        command === "send_prompt_to_run" &&
        (args as { continuation?: { exchangeRequestId?: string } } | undefined)?.continuation?.exchangeRequestId === "x-7"
      ) {
        throw "exchange x-7 targets another run";
      }
      return base?.(command, args);
    });

    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await waitForAgentRunPanel(() => panel.container.textContent?.includes("exchange x-7 targets another run") ?? false);
    await waitForAgentRunPanel(() =>
      invocationsFor("send_prompt_to_run").some((args) => (args as { prompt?: string }).prompt === "Follow-up work"),
    );
    expect(deliveriesOf("x-7"), "the refused exchange is tried once, not re-queued").toHaveLength(1);
    expect(panel.container.textContent).not.toContain("Handle the peer request");
  });

  it("a queued exchange whose delivery did not reach the server is retried", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    const base = invokeMock.getMockImplementation();
    let failed = false;
    invokeMock.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === "send_prompt_to_run" && !failed) {
        failed = true;
        throw MESSAGE_NOT_APPLIED;
      }
      return base?.(command, args);
    });

    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await waitForAgentRunPanel(() => deliveriesOf("x-7").length === 2);
  });

  // r13: 같은 run의 lifecycle은 특정 호출과 상관관계가 없다. unknown은 같은 멱등 키로 재시도하고, 서버가 저장 응답 재생임을
  // 명시한 경우에만 새 실행이 아니라고 확정한다.
  function holdNextSend(matches: (args: Record<string, unknown> | undefined) => boolean, outcome: string) {
    const base = invokeMock.getMockImplementation();
    let armed = true;
    let release!: () => void;
    const held = new Promise<void>((resolve) => {
      release = resolve;
    });
    let reached!: () => void;
    const sent = new Promise<void>((resolve) => {
      reached = resolve;
    });
    invokeMock.mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === "send_prompt_to_run" && armed && matches(args)) {
        armed = false;
        // 서버가 적용했다(기록·효과) — 답만 잃는다.
        await base?.(command, args);
        reached();
        await held;
        throw outcome;
      }
      return base?.(command, args);
    });
    return { sent, release };
  }

  it("retries an unknown exchange with the same key even when another turn was seen", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    const send = holdNextSend(
      (args) => (args as { continuation?: { exchangeRequestId?: string } } | undefined)?.continuation?.exchangeRequestId === "x-7",
      MESSAGE_RESULT_UNKNOWN,
    );

    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await act(async () => {
      await send.sent;
    });
    // 적용된 전달의 turn이 답보다 먼저 관측된다.
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptSent", message: "sent" } });
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await act(async () => {
      send.release();
    });

    await panel.rerender({
      externalPromptRequest: { id: "x-8", text: "Second peer request", delivery: "queue", exchangeRequestId: "x-8" },
    });
    await waitForAgentRunPanel(() => deliveriesOf("x-8").length === 1);
    expect(deliveriesOf("x-7"), "the stored result is fetched with one same-key retry").toHaveLength(2);
    const keys = sendOptions
      .filter(({ args }) => (args as { continuation?: { exchangeRequestId?: string } }).continuation?.exchangeRequestId === "x-7")
      .map(({ options }) => (options as { idempotencyKey?: string } | undefined)?.idempotencyKey);
    expect(keys).toEqual(["exchange-delivery:x-7", "exchange-delivery:x-7"]);
  });

  it("retries an unknown ordinary queued prompt with its generated stable key", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    await act(async () => {
      queuedPromptButton(1, "제거")?.click();
    });
    await waitForAgentRunPanel(() => invocationsFor("discard_agent_exchange_delivery").length === 1);
    await panel.rerender({ externalPromptRequest: { id: "manual-4", text: "Follow-up work", delivery: "queue" } });
    await waitForAgentRunPanel(() => panel.container.textContent?.includes("Follow-up work") ?? false);
    const send = holdNextSend((args) => (args as { prompt?: string } | undefined)?.prompt === "Follow-up work", MESSAGE_RESULT_UNKNOWN);

    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await act(async () => {
      await send.sent;
    });
    await panel.emitRunEvent({ runId, event: { type: "userMessage", text: "Follow-up work" } });
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptSent", message: "sent" } });
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await act(async () => {
      send.release();
    });

    await panel.rerender({ externalPromptRequest: { id: "manual-5", text: "Next work", delivery: "queue" } });
    await waitForAgentRunPanel(() =>
      invocationsFor("send_prompt_to_run").some((args) => (args as { prompt?: string }).prompt === "Next work"),
    );
    expect(
      invocationsFor("send_prompt_to_run").filter((args) => (args as { prompt?: string }).prompt === "Follow-up work"),
      "the stored result is fetched once",
    ).toHaveLength(2);
    const keys = sendOptions
      .filter(({ args }) => (args as { prompt?: string }).prompt === "Follow-up work")
      .map(({ options }) => (options as { idempotencyKey?: string } | undefined)?.idempotencyKey);
    expect(keys[0]).toMatch(/^prompt-send:/);
    expect(keys[1]).toBe(keys[0]);
    expect(panel.container.textContent, "the applied prompt stays in the transcript").toContain("Follow-up work");
  });

  it("keeps a failed Send at the front until a same-key retry succeeds", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    await act(async () => queuedPromptButton(1, "제거")?.click());
    const base = invokeMock.getMockImplementation()!;
    let offline = true;
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "send_prompt_to_run" && offline) throw MESSAGE_NOT_APPLIED;
      return base(command, args);
    });
    await panel.enterPrompt("First");
    await panel.clickButton("Send");
    await panel.enterPrompt("Second");
    await panel.clickButton("Send");
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await waitForAgentRunPanel(() => queuedPromptButton(1, "재시도") !== null);
    expect(sendOptions).toHaveLength(2);
    expect(queuedPromptButton(2, "제거")).not.toBeNull();
    offline = false;
    await act(async () => queuedPromptButton(1, "재시도")?.click());
    await waitForAgentRunPanel(() => sendOptions.length === 3);
    const keys = sendOptions.map(({ options }) => (options as InvokeOptions).idempotencyKey);
    expect(keys[0]).toMatch(/^prompt-send:/);
    expect(new Set(keys).size).toBe(1);
    expect(invocationsFor("send_prompt_to_run")).toEqual(Array(3).fill({ runId, prompt: "First" }));
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await waitForAgentRunPanel(() => invocationsFor("send_prompt_to_run").length === 4);
    expect(invocationsFor("send_prompt_to_run")[3]).toEqual({ runId, prompt: "Second" });
  });

  it("ignores an old run's pending send completion after confirmed cancel and replacement draft", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    await act(async () => {
      queuedPromptButton(1, "제거")?.click();
    });
    await waitForAgentRunPanel(() => invocationsFor("discard_agent_exchange_delivery").length === 1);
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    const oldSend = holdNextSend(
      (args) => (args as { prompt?: string } | undefined)?.prompt === "Old pending work",
      MESSAGE_RESULT_UNKNOWN,
    );

    await panel.enterPrompt("Old pending work");
    await panel.pressPromptKey("Enter");
    await act(async () => {
      await oldSend.sent;
    });
    await panel.clickButton("Cancel");
    await waitForAgentRunPanel(() => !(panel.container.textContent?.includes("Running") ?? false));

    await panel.enterPrompt("Replacement run work");
    await panel.pressPromptKey("Enter");
    await waitForAgentRunPanel(() => invocationsFor("start_agent_run").length === 2);
    const replacementRunId = (invocationsFor("start_agent_run")[1] as { request: { runId: string } }).request.runId;
    await panel.emitRunEvent({
      runId: replacementRunId,
      event: { type: "lifecycle", status: "promptSent", message: "sent" },
    });
    await panel.enterPrompt("New-run draft");

    await act(async () => {
      oldSend.release();
    });
    expect(panel.promptValue(), "the old HTTP completion cannot overwrite the replacement composer").toBe(
      "New-run draft",
    );
    await panel.emitRunEvent({
      runId: replacementRunId,
      event: { type: "lifecycle", status: "promptCompleted", message: "done" },
    });
    await panel.pressPromptKey("Enter");
    await waitForAgentRunPanel(() =>
      invocationsFor("send_prompt_to_run").some(
        (args) =>
          (args as { runId?: string; prompt?: string }).runId === replacementRunId &&
          (args as { prompt?: string }).prompt === "New-run draft",
      ),
    );
  });

  it("waits for the previous send result before dispatching the next queued prompt", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    await act(async () => {
      queuedPromptButton(1, "제거")?.click();
    });
    await waitForAgentRunPanel(() => invocationsFor("discard_agent_exchange_delivery").length === 1);
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    const oldSend = holdNextSend(
      (args) => (args as { prompt?: string } | undefined)?.prompt === "First pending work",
      MESSAGE_RESULT_UNKNOWN,
    );

    await panel.enterPrompt("First pending work");
    await panel.pressPromptKey("Enter");
    await act(async () => {
      await oldSend.sent;
    });
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await panel.enterPrompt("Second same-run work");
    await panel.clickButton("Send");
    expect(sendOptions.map(({ args }) => (args as { prompt: string }).prompt)).toEqual(["First pending work"]);
    await panel.enterPrompt("Draft after second operation");

    await act(async () => oldSend.release());
    await waitForAgentRunPanel(() => sendOptions.length === 3);
    expect(sendOptions.map(({ args }) => (args as { prompt: string }).prompt)).toEqual([
      "First pending work", "First pending work", "Second same-run work",
    ]);
    expect(panel.promptValue(), "the older completion cannot restore its text over the newer draft").toBe(
      "Draft after second operation",
    );
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await panel.pressPromptKey("Enter");
    await waitForAgentRunPanel(() =>
      invocationsFor("send_prompt_to_run").some(
        (args) => (args as { prompt?: string }).prompt === "Draft after second operation",
      ),
    );
  });

  it("an exchange delivery answered unknown before any turn was seen is retried with the same key (Codex r12)", async () => {
    const { panel, runId } = await busyRunWithAQueuedExchange();
    const send = holdNextSend(
      (args) => (args as { continuation?: { exchangeRequestId?: string } } | undefined)?.continuation?.exchangeRequestId === "x-7",
      MESSAGE_RESULT_UNKNOWN,
    );

    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await act(async () => {
      await send.sent;
      send.release();
    });
    await waitForAgentRunPanel(() => deliveriesOf("x-7").length === 2);
    const [first, second] = sendOptions
      .filter(
        ({ args }) =>
          (args as { continuation?: { exchangeRequestId?: string } }).continuation?.exchangeRequestId === "x-7",
      )
      .map(({ options }) => (options as { idempotencyKey?: string } | undefined)?.idempotencyKey);
    expect(first, "the exchange carries its delivery key").toBe("exchange-delivery:x-7");
    expect(second, "the retry replays the same key").toBe(first);
    // 적용된 원래 전달의 turn이 늦게 와도 응답 대기가 풀리고 뒤 교환이 전달된다.
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptSent", message: "sent" } });
    await panel.emitRunEvent({ runId, event: { type: "lifecycle", status: "promptCompleted", message: "done" } });
    await panel.rerender({
      externalPromptRequest: { id: "x-8", text: "Second peer request", delivery: "queue", exchangeRequestId: "x-8" },
    });
    await waitForAgentRunPanel(() => deliveriesOf("x-8").length === 1);
  });

  it("still abandons the queued exchange when the cancel succeeds", async () => {
    const { panel } = await busyRunWithAQueuedExchange();
    await panel.clickButton("Cancel");
    await waitForAgentRunPanel(() => invocationsFor("discard_agent_exchange_delivery").length === 1);
    expect(invocationsFor("discard_agent_exchange_delivery")).toEqual([{ requestId: "x-7" }]);
  });
});

async function waitForLoadedSuggestions(container: HTMLElement) {
  await waitForAgentRunPanel(() => {
    const listbox = container.querySelector("[role='listbox']");
    return Boolean(listbox) && !(listbox?.textContent ?? "").includes("Loading commands...");
  });
}

function queuedPromptButton(position: number, action: "제거" | "즉시 전송" | "재시도") {
  return document.querySelector<HTMLButtonElement>(`button[aria-label='${position}번 대기 prompt ${action}']`);
}

function invocationsFor(command: string) {
  return invokeMock.mock.calls
    .filter(([calledCommand]) => calledCommand === command)
    .map(([, args]) => args);
}

it("opens the CLI run in its original bench and displays retained terminal output and gaps", async () => {
  const fallback = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation(async (command, args) => {
    if (command === "window_worktree_benches") return [{ benchId: "cli", owner: "local:owner", runs: [{ runId: "r", agentId: "codex", state: "idle" }] }];
    if (command === "window_cli_replay" && args?.afterSequence === 0) {
      return { events: [{ sequence: 1, event: { type: "userMessage", text: "expired prefix" } }], lastSequence: 1, gapDetected: false, terminal: false };
    }
    if (command === "window_cli_replay") return { events: [{ sequence: 514, event: { type: "terminal", operation: "output", message: "one\ntwo" } }], lastSequence: 514, gapDetected: true, terminal: true };
    return fallback(command, args);
  });
  const panel = await renderAgentRunPanel({ panelId: "primary-agent-run", workingDirectory: "/repo" });
  await panel.clickButton("CLI 세션 열기 · codex · r · idle");
  await waitForAgentRunPanel(() => document.body.textContent?.includes("expired prefix") === true);
  await waitForAgentRunPanel(() => document.body.textContent?.includes("one\ntwo") === true);
  expect(document.body.textContent).not.toContain("expired prefix");
  expect(document.body.textContent).toContain("terminal output");
  const visible = document.body.textContent ?? "";
  expect(visible.match(/앞부분 생략/g)).toHaveLength(1);
  expect(visible.indexOf("앞부분 생략")).toBeLessThan(visible.indexOf("terminal output"));
  expect(invokeMock).toHaveBeenCalledWith("window_cli_replay", { benchId: "cli", runId: "r", afterSequence: 0 });
});

it("holds the scroll position while reading and restores following with the latest button", async () => {
  const panel = await renderAgentRunPanel({ panelId: "scroll", workingDirectory: "/repo" });
  const log = panel.container.querySelector('[role="log"]')!;
  const scroller = log.closest(".overflow-auto") as HTMLElement;
  Object.defineProperties(scroller, { scrollHeight: { configurable: true, value: 1000 }, clientHeight: { configurable: true, value: 200 } });
  await act(async () => { scroller.scrollTop = 200; scroller.dispatchEvent(new Event("scroll")); });
  await panel.rerender({ timelineItems: [toTimelineItem("run", { type: "agentMessage", text: "new output" })] });
  expect(scroller.scrollTop).toBe(200);
  await act(async () => { panel.container.querySelector<HTMLButtonElement>('button[aria-label="최신으로"]')!.click(); });
  expect(scroller.scrollTop).toBe(1000);
});

it("shows tool output and settlement alongside the first three locations", async () => {
  const panel = await renderAgentRunPanel({ panelId: "paths", workingDirectory: "/repo", timelineItems: [
    toTimelineItem("r", { type: "tool", title: "Edit files", status: "ended_without_result", output: "first line\nsecond line", locations: ["one", "two", "three", "four", "five"] })
  ] });
  await waitForAgentRunPanel(() => panel.container.textContent?.includes("외 2개") === true);
  expect(panel.container.textContent).not.toContain("four");
  expect(panel.container.textContent).toContain("first line\nsecond line");
  expect(panel.container.textContent).toContain("Ended without result");
});

it("shows a pending permission when its tab becomes active", async () => {
  const timelineItems = [toTimelineItem("run", {
    type: "permission", permissionId: "perm", title: "Write", requiresResponse: true,
    options: [{ optionId: "allow", kind: "allow_once", name: "Allow" }],
  })];
  const panel = await renderAgentRunPanel({ workingDirectory: "/repo", timelineItems, isActive: false });
  expect(document.querySelector('[data-option-id="allow"]')).toBeNull();
  await panel.rerender({ isActive: true });
  await waitForAgentRunPanel(() => Boolean(document.querySelector('[data-option-id="allow"]')));
});
