// @vitest-environment happy-dom

import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it, vi } from "vitest";
import { syncAgentWorkspace } from "@/entities/agent-run/api/agent-exchange-repository";
import type { AgentPanelRunState } from "@/entities/agent-run/model/agent-run-workspace";

import { WorktreeAgentRunArea } from "./worktree-agent-run-area";

vi.mock("./agent-run-panel", () => ({
  AgentRunPanel: ({ panelId, onRunStateChange }: {
    panelId: string;
    onRunStateChange: (state: AgentPanelRunState) => void;
  }) => (
    <>
      <textarea aria-label={`Draft for ${panelId}`} />
      {[true, false].map((startPending) => (
        <button key={String(startPending)} onClick={() => onRunStateChange({
          panelId, isRunning: true, activeRunId: "run-1", startPending,
        })}>
          {startPending ? "start" : "confirm"}
        </button>
      ))}
    </>
  ),
}));

vi.mock("@/entities/agent-run/api/agent-exchange-repository", () => ({
  syncAgentWorkspace: vi.fn(() => Promise.resolve()),
  listenAgentExchangeRequests: vi.fn(() => Promise.resolve(() => undefined)),
  listenAgentExchangeStatus: vi.fn(() => Promise.resolve(() => undefined)),
}));

it("publishes only confirmed IDs and ignores late sync failures after recovery", async () => {
  const container = document.createElement("div");
  const root = createRoot(container);
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  const sync = vi.mocked(syncAgentWorkspace);
  sync.mockClear();
  let rejectFirst!: (error: Error) => void;
  sync.mockImplementationOnce(() => new Promise((_, reject) => { rejectFirst = reject; }));
  sync.mockRejectedValueOnce(new Error("offline"));
  try {
    await act(async () => {
      root.render(<WorktreeAgentRunArea worktree={{ path: "/tmp/worktree", status: "clean", canDelete: false }} />);
    });
    const [start, confirm] = container.querySelectorAll<HTMLButtonElement>('[role="tabpanel"] button');
    await act(async () => start.click());
    expect(sync.mock.lastCall?.[0].panels[0]).toMatchObject({ runId: null, status: "idle" });
    expect(container.textContent).toContain("offline");
    await act(async () => confirm.click());
    expect(sync.mock.lastCall?.[0].panels[0]).toMatchObject({ runId: "run-1", status: "running" });
    expect(container.textContent).not.toContain("offline");
    await act(async () => rejectFirst(new Error("late")));
    expect(container.textContent).not.toContain("동기화 실패");
  } finally {
    await act(async () => root.unmount());
    vi.unstubAllGlobals();
  }
});

it("displays the selected session and retains the hidden session's draft", async () => {
  const container = document.createElement("div");
  const root = createRoot(container);
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  document.body.append(container);
  const visiblePanels = () =>
    [...container.querySelectorAll<HTMLElement>('[role="tabpanel"]')].filter(
      (panel) => !panel.hidden,
    );
  const click = async (button: HTMLButtonElement | null) => {
    expect(button).not.toBeNull();
    await act(async () => button?.click());
  };

  try {
    await act(async () => {
      root.render(
        <WorktreeAgentRunArea
          worktree={{ path: "/tmp/worktree", status: "clean", canDelete: false }}
        />,
      );
    });
    const mainPanel = visiblePanels()[0];
    const draft = mainPanel.querySelector("textarea")!;
    draft.value = "unsent draft";
    const mainTab = container.querySelector<HTMLButtonElement>('[role="tab"]');

    await click(container.querySelector('button[aria-label="Extra agent panel 추가"]'));
    expect(visiblePanels()).toHaveLength(1);
    expect(visiblePanels()[0]).not.toBe(mainPanel);
    expect(mainPanel.hidden).toBe(true);

    await click(mainTab);
    expect(visiblePanels()).toEqual([mainPanel]);
    expect(mainPanel.querySelector("textarea")?.value).toBe("unsent draft");

    await click(container.querySelectorAll<HTMLButtonElement>('[role="tab"]')[1]);
    await click(container.querySelector('button[aria-label="Extra 1 닫기"]'));
    expect(container.querySelectorAll('[role="tab"]')).toHaveLength(1);
    expect(visiblePanels()).toEqual([mainPanel]);
  } finally {
    await act(async () => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }
});
