import { describe, expect, it } from "vitest";

import {
  MAIN_AGENT_RUN_PANEL_ID,
  MAX_AGENT_RUN_PANELS,
  addExtraPanel,
  closePanel,
  createInitialAgentRunWorkspaceState,
  routePromptToPanel,
  selectPanel,
  updatePanelRunState,
} from "./agent-run-workspace";

describe("agent run workspace", () => {
  it("starts with the required main tab selected", () => {
    const state = createInitialAgentRunWorkspaceState();

    expect(state.activePanelId).toBe(MAIN_AGENT_RUN_PANEL_ID);
    expect(state.slots.map((slot) => slot.id)).toEqual([MAIN_AGENT_RUN_PANEL_ID]);
  });

  it("opens and selects tabs up to the panel limit", () => {
    let state = createInitialAgentRunWorkspaceState();
    for (let count = 1; count < MAX_AGENT_RUN_PANELS; count += 1) {
      state = addExtraPanel(state);
      expect(state.activePanelId).toBe(`extra-agent-run-${count}`);
    }

    expect(state.slots).toHaveLength(MAX_AGENT_RUN_PANELS);
    expect(addExtraPanel(state)).toBe(state);
  });

  it("preserves the run while switching tabs and selects the adjacent tab on close", () => {
    const opened = addExtraPanel(addExtraPanel(createInitialAgentRunWorkspaceState()));
    const running = updatePanelRunState(opened, {
      panelId: "extra-agent-run-2",
      isRunning: true,
      activeRunId: "run-extra",
    });
    const selected = selectPanel(running, MAIN_AGENT_RUN_PANEL_ID);
    const closed = closePanel(running, "extra-agent-run-2");

    expect(selected.slots).toBe(running.slots);
    expect(selected.slots[2]).toMatchObject({ isRunning: true, activeRunId: "run-extra" });
    expect(closed.slots.map((slot) => slot.id)).toEqual([
      MAIN_AGENT_RUN_PANEL_ID,
      "extra-agent-run-1",
    ]);
    expect(closed.activePanelId).toBe("extra-agent-run-1");
  });

  it("routes delivery requests to an exact open panel without changing focus", () => {
    const state = addExtraPanel(createInitialAgentRunWorkspaceState());
    const focusedMain = selectPanel(state, MAIN_AGENT_RUN_PANEL_ID);
    const result = routePromptToPanel(
      focusedMain,
      "extra-agent-run-1",
      {
        id: "exchange-1",
        text: "  review this  ",
        delivery: "queue",
      },
    );

    expect(result.routed).toBe(true);
    expect(result.state.activePanelId).toBe(MAIN_AGENT_RUN_PANEL_ID);
    expect(result.state.slots[1].externalPromptRequest).toEqual({
      id: "exchange-1",
      text: "review this",
      delivery: "queue",
    });
  });
});
