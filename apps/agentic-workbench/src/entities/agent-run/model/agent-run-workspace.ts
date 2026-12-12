import type { AgentPromptDelivery } from "./agent-exchange";
export const MAIN_AGENT_RUN_PANEL_ID = "primary-agent-run";
export const MAX_AGENT_RUN_PANELS = 8;

export type AgentRunPanelKind = "main" | "extra";
export type AgentRunPanelCloseState = "open" | "confirmingClose" | "closing";

export type AgentPromptRequest = {
  id: string;
  text: string;
  delivery?: AgentPromptDelivery;
  /** agent 사이 교환에서 온 prompt면 그 요청 id(043: run 전송 멱등성 키 `exchange-delivery:<id>`). */
  exchangeRequestId?: string;
};

export type AgentRunPanelSlot = {
  id: string;
  kind: AgentRunPanelKind;
  title: string;
  externalPromptRequest: AgentPromptRequest | null;
  isRunning: boolean;
  activeRunId: string | null;
  startPending: boolean;
  closeState: AgentRunPanelCloseState;
};

export type AgentPanelRunState = {
  panelId: string;
  isRunning: boolean;
  activeRunId: string | null;
  startPending?: boolean;
};

export type AgentRunWorkspaceState = {
  slots: AgentRunPanelSlot[];
  activePanelId: string;
  nextExtraSequence: number;
};

export type RoutedPromptResult =
  | {
      routed: true;
      state: AgentRunWorkspaceState;
      target: { id: string; title: string };
    }
  | {
      routed: false;
      state: AgentRunWorkspaceState;
      reason: "empty" | "missing-target" | "closing-target";
    };

function createSlot(
  kind: AgentRunPanelKind,
  id: string,
  title: string,
): AgentRunPanelSlot {
  return {
    id,
    kind,
    title,
    externalPromptRequest: null,
    isRunning: false,
    activeRunId: null,
    startPending: false,
    closeState: "open",
  };
}

export function createInitialAgentRunWorkspaceState(): AgentRunWorkspaceState {
  return {
    slots: [createSlot("main", MAIN_AGENT_RUN_PANEL_ID, "Main")],
    activePanelId: MAIN_AGENT_RUN_PANEL_ID,
    nextExtraSequence: 1,
  };
}

export const createInitialAgentRunAreaState = createInitialAgentRunWorkspaceState;
export type WorktreeAgentRunAreaState = AgentRunWorkspaceState;

export function selectPanel(
  state: AgentRunWorkspaceState,
  panelId: string,
): AgentRunWorkspaceState {
  if (
    state.activePanelId === panelId ||
    !state.slots.some((slot) => slot.id === panelId)
  ) {
    return state;
  }
  return { ...state, activePanelId: panelId };
}

export function addExtraPanel(state: AgentRunWorkspaceState): AgentRunWorkspaceState {
  if (state.slots.length >= MAX_AGENT_RUN_PANELS) {
    return state;
  }
  const sequence = state.nextExtraSequence;
  const panelId = `extra-agent-run-${sequence}`;
  return {
    ...state,
    slots: [...state.slots, createSlot("extra", panelId, `Extra ${sequence}`)],
    activePanelId: panelId,
    nextExtraSequence: sequence + 1,
  };
}

export function updatePanelRunState(
  state: AgentRunWorkspaceState,
  report: AgentPanelRunState,
): AgentRunWorkspaceState {
  const target = state.slots.find((slot) => slot.id === report.panelId);
  if (!target) {
    return state;
  }
  const nextActiveRunId = report.isRunning ? report.activeRunId : null;
  const startPending = report.isRunning && report.startPending === true;
  if (
    target.isRunning === report.isRunning &&
    target.activeRunId === nextActiveRunId &&
    target.startPending === startPending
  ) {
    return state;
  }
  return {
    ...state,
    slots: state.slots.map((slot) =>
      slot.id === report.panelId
        ? { ...slot, isRunning: report.isRunning, activeRunId: nextActiveRunId, startPending }
        : slot,
    ),
  };
}

export function routePromptToPanel(
  state: AgentRunWorkspaceState,
  panelId: string,
  request: AgentPromptRequest,
): RoutedPromptResult {
  const text = request.text.trim();
  if (!text) {
    return { routed: false, state, reason: "empty" };
  }
  const target = state.slots.find((slot) => slot.id === panelId);
  if (!target) {
    return { routed: false, state, reason: "missing-target" };
  }
  if (target.closeState !== "open") {
    return { routed: false, state, reason: "closing-target" };
  }
  const normalized = { ...request, text };
  return {
    routed: true,
    state: {
      ...state,
      slots: state.slots.map((slot) =>
        slot.id === panelId ? { ...slot, externalPromptRequest: normalized } : slot,
      ),
    },
    target: { id: target.id, title: target.title },
  };
}

export function routePromptToActivePanel(
  state: AgentRunWorkspaceState,
  text: string,
  requestId: string,
  delivery?: AgentPromptDelivery,
): RoutedPromptResult {
  return routePromptToPanel(state, state.activePanelId, {
    id: requestId,
    text,
    delivery,
  });
}

export function closePanel(
  state: AgentRunWorkspaceState,
  panelId: string,
): AgentRunWorkspaceState {
  const index = state.slots.findIndex((slot) => slot.id === panelId && slot.kind === "extra");
  if (index < 0) {
    return state;
  }
  const slots = state.slots.filter((slot) => slot.id !== panelId);
  const fallback = slots[index - 1]?.id ?? MAIN_AGENT_RUN_PANEL_ID;
  return {
    ...state,
    slots,
    activePanelId: state.activePanelId === panelId ? fallback : state.activePanelId,
  };
}

export function requestClosePanel(
  state: AgentRunWorkspaceState,
  panelId: string,
): AgentRunWorkspaceState {
  const slot = state.slots.find(
    (item) => item.id === panelId && item.kind === "extra",
  );
  if (!slot || slot.closeState !== "open") {
    return state;
  }
  if (!slot.isRunning || !slot.activeRunId) {
    return closePanel(state, panelId);
  }
  return setSlotCloseState(state, panelId, "confirmingClose");
}

export function cancelClosePanel(
  state: AgentRunWorkspaceState,
  panelId: string,
  expected: "confirmingClose" | "closing" = "confirmingClose",
): AgentRunWorkspaceState {
  const slot = state.slots.find(
    (item) => item.id === panelId && item.kind === "extra",
  );
  return slot?.closeState === expected
    ? setSlotCloseState(state, panelId, "open")
    : state;
}

export function confirmClosePanel(
  state: AgentRunWorkspaceState,
  panelId: string,
): { state: AgentRunWorkspaceState; activeRunId: string | null } {
  const slot = state.slots.find(
    (item) => item.id === panelId && item.kind === "extra",
  );
  if (!slot || slot.closeState === "closing") {
    return { state, activeRunId: null };
  }
  if (!slot.isRunning || !slot.activeRunId) {
    return { state: closePanel(state, panelId), activeRunId: null };
  }
  return {
    state: setSlotCloseState(state, panelId, "closing"),
    activeRunId: slot.activeRunId,
  };
}

export const removeClosedPanel = closePanel;

export function getRunningPanelCount(state: AgentRunWorkspaceState): number {
  return state.slots.filter((slot) => slot.isRunning).length;
}

function setSlotCloseState(
  state: AgentRunWorkspaceState,
  panelId: string,
  closeState: AgentRunPanelCloseState,
): AgentRunWorkspaceState {
  return {
    ...state,
    slots: state.slots.map((slot) =>
      slot.id === panelId ? { ...slot, closeState } : slot,
    ),
  };
}
