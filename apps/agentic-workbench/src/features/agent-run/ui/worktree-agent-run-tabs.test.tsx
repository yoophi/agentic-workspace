// @vitest-environment happy-dom

import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it, vi } from "vitest";

import { WorktreeAgentRunArea } from "./worktree-agent-run-area";

vi.mock("./agent-run-panel", () => ({
  AgentRunPanel: ({ panelId }: { panelId: string }) => (
    <textarea aria-label={`Draft for ${panelId}`} />
  ),
}));

vi.mock("@/entities/agent-run/api/agent-exchange-repository", () => ({
  syncAgentWorkspace: vi.fn(() => Promise.resolve()),
  listenAgentExchangeRequests: vi.fn(() => Promise.resolve(() => undefined)),
  listenAgentExchangeStatus: vi.fn(() => Promise.resolve(() => undefined)),
}));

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
