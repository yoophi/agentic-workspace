import {
  appendOneTimelineItem,
  readAgentThreadStatus,
  isSessionInfoUpdateEvent,
  normalizeSessionUpdatedAt,
  readAvailableCommandMetadata,
  readSessionInfoUpdateMetadata,
  toTimelineItem,
} from "@/entities/agent-run/model";
import type {
  RunEvent,
  RunEventEnvelope,
  TimelineItem,
  TimelineRunEvent,
} from "@/entities/agent-run/model";
import type {
  AgentThreadStatus,
  AgentCommandOverrides,
  AgentDescriptor,
  AgentProfile,
  AvailableCommandMetadata,
} from "@/entities/agent-run/model/types";
import { resolveAgentProfileLaunch } from "@/features/agent-command-override/model/command-overrides";

export type QueuedPrompt = {
  id: string;
  text: string;
  source?: QueuedPromptSource;
  dispatchAfterRunStart?: boolean;
  deliveryState?: "retrying" | "failed";
  /** run 전송 멱등성 키(043: 교환 prompt는 `exchange-delivery:<requestId>`). */
  idempotencyKey?: string;
  /** 교환 전달 prompt면 그 교환 id(044: `run.sendPrompt`에 `continuation`으로 싣는다). */
  exchangeRequestId?: string;
  /** 교환 항목이 속한 run(Codex r11): 대기열에 들어올 때의 활성 run. 교환은 그 run이 대상이라 다른 run의 대기열에 들어가지
   *  않는다(서버가 다른 run으로의 전달을 거절한다). 활성 run 없이 들어온 교환은 비어 있다(묶인 run 없음). */
  exchangeRunId?: string;
};

export type QueuedPromptSource =
  | "first-run"
  | "manual-queue"
  | "saved-prompt"
  | "external-request";

export type UsageContext = {
  used: number;
  size: number;
};

const RUN_EVENT_TYPES = new Set<RunEvent["type"]>([
  "lifecycle",
  "userMessage",
  "agentMessage",
  "thought",
  "plan",
  "tool",
  "usage",
  "sessionInfo",
  "permission",
  "fileSystem",
  "terminal",
  "diagnostic",
  "ralphLoop",
  "raw",
  "error",
]);

function isRunEvent(value: unknown): value is RunEvent {
  if (!value || typeof value !== "object") {
    return false;
  }
  const type = (value as { type?: unknown }).type;
  return typeof type === "string" && RUN_EVENT_TYPES.has(type as RunEvent["type"]);
}

export function partitionReplayedRunEvents(events: readonly unknown[]): {
  timelineEvents: TimelineRunEvent[];
  usageContext: UsageContext | null;
} {
  const timelineEvents: TimelineRunEvent[] = [];
  let usageContext: UsageContext | null = null;

  for (const value of events) {
    if (!isRunEvent(value)) {
      continue;
    }
    if (value.type === "usage") {
      usageContext = { used: value.used, size: value.size };
      continue;
    }
    timelineEvents.push(value);
  }

  return { timelineEvents, usageContext };
}

export type RunEventState = {
  items: TimelineItem[];
  usageContext: UsageContext | null;
  agentThreadStatus: AgentThreadStatus;
  sessionUpdatedAt: string | null;
  availableCommandMetadata: AvailableCommandMetadata | null;
  isAwaitingPromptResponse: boolean;
  isRunning: boolean;
  activeRunId: string | null;
  queuedPrompts: QueuedPrompt[];
};

export type PromptHistoryEntry = {
  text: string;
  sequence: number;
};

export type PromptHistoryCursor =
  | {
      status: "idle";
    }
  | {
      status: "viewing";
      index: number;
    };

export type PromptHistoryState = {
  entries: PromptHistoryEntry[];
  cursor: PromptHistoryCursor;
  preservedDraft: string | null;
};

export type PromptHistoryDirection = "previous" | "next";

export type PromptHistoryNavigationResult = {
  handled: boolean;
  nextInput: string;
  nextState: PromptHistoryState;
};

/**
 * 저장된 선택(profile id)이 enabled 프로필이 아니면 첫 enabled 프로필로
 * 폴백한다(specs/008 R6). enabled 프로필이 없으면 빈 문자열.
 */
export function resolveSelectedProfileId(
  enabledProfiles: AgentProfile[],
  candidateId: string,
): string {
  if (enabledProfiles.some((profile) => profile.id === candidateId)) {
    return candidateId;
  }
  return enabledProfiles[0]?.id ?? "";
}

/**
 * 세션 시작 request에 담을 실행 구성(specs/008). 선택된 프로필의 command/env를
 * 해석하되, catalog 기본 command는 request에 싣지 않는다(백엔드가 기본을 안다).
 */
export function resolveRequestAgentLaunch({
  profileId,
  agents,
  overrides,
}: {
  profileId: string;
  agents: AgentDescriptor[];
  overrides: AgentCommandOverrides | null | undefined;
}): {
  agentId: string;
  agentCommand?: string;
  agentEnv?: Record<string, string>;
} | null {
  const launch = resolveAgentProfileLaunch({ profileId, overrides, agents });
  if (!launch) {
    return null;
  }

  return {
    agentId: launch.agentId,
    ...(launch.source === "defaultCommand" ? {} : { agentCommand: launch.command }),
    ...(Object.keys(launch.env).length > 0 ? { agentEnv: launch.env } : {}),
  };
}

export function isOverrideCommandFailure(message: string) {
  const normalized = message.toLowerCase();
  return (
    normalized.includes("agent command") ||
    normalized.includes("spawning acp agent") ||
    normalized.includes("failed to spawn acp agent") ||
    normalized.includes("cannot be parsed")
  );
}

export const initialPromptHistoryState: PromptHistoryState = {
  entries: [],
  cursor: { status: "idle" },
  preservedDraft: null,
};

export function promptHistoryEntries(items: TimelineItem[]): PromptHistoryEntry[] {
  const entries: PromptHistoryEntry[] = [];
  for (const item of items) {
    if (item.event.type === "userMessage" && item.event.text.trim()) {
      entries.push({ text: item.event.text, sequence: entries.length + 1 });
    }
  }
  return entries;
}

export function resetPromptHistoryCursor(
  state: PromptHistoryState,
): PromptHistoryState {
  if (state.cursor.status === "idle" && state.preservedDraft === null) {
    return state;
  }

  return {
    ...state,
    cursor: { status: "idle" },
    preservedDraft: null,
  };
}

export function navigatePromptHistory({
  state,
  direction,
  currentInput,
  isEditableBoundary,
  hasModifierKey,
}: {
  state: PromptHistoryState;
  direction: PromptHistoryDirection;
  currentInput: string;
  isEditableBoundary: boolean;
  hasModifierKey: boolean;
}): PromptHistoryNavigationResult {
  if (hasModifierKey || !isEditableBoundary || state.entries.length === 0) {
    return { handled: false, nextInput: currentInput, nextState: state };
  }

  if (state.cursor.status === "idle") {
    if (direction === "next") {
      return { handled: false, nextInput: currentInput, nextState: state };
    }

    const nextIndex = state.entries.length - 1;
    return {
      handled: true,
      nextInput: state.entries[nextIndex].text,
      nextState: {
        ...state,
        cursor: { status: "viewing", index: nextIndex },
        preservedDraft: currentInput,
      },
    };
  }

  const currentEntry = state.entries[state.cursor.index];
  if (currentEntry && currentInput !== currentEntry.text) {
    return navigatePromptHistory({
      state: resetPromptHistoryCursor(state),
      direction,
      currentInput,
      isEditableBoundary,
      hasModifierKey,
    });
  }

  if (direction === "previous") {
    const nextIndex = Math.max(0, state.cursor.index - 1);
    return {
      handled: true,
      nextInput: state.entries[nextIndex].text,
      nextState: {
        ...state,
        cursor: { status: "viewing", index: nextIndex },
      },
    };
  }

  const nextIndex = state.cursor.index + 1;
  if (nextIndex >= state.entries.length) {
    return {
      handled: true,
      nextInput: state.preservedDraft ?? "",
      nextState: {
        ...state,
        cursor: { status: "idle" },
        preservedDraft: null,
      },
    };
  }

  return {
    handled: true,
    nextInput: state.entries[nextIndex].text,
    nextState: {
      ...state,
      cursor: { status: "viewing", index: nextIndex },
    },
  };
}

export function isPromptHistoryNavigationBoundary({
  value,
  selectionStart,
  selectionEnd,
  direction,
}: {
  value: string;
  selectionStart: number;
  selectionEnd: number;
  direction: PromptHistoryDirection;
}) {
  if (direction === "previous") {
    return !value.slice(0, selectionStart).includes("\n");
  }

  return !value.slice(selectionEnd).includes("\n");
}

export function applyRunEvent(
  state: RunEventState,
  envelope: RunEventEnvelope,
): RunEventState {
  if (envelope.runId !== state.activeRunId) {
    return state;
  }

  if (envelope.event.type === "usage") {
    return {
      ...state,
      usageContext: { used: envelope.event.used, size: envelope.event.size },
    };
  }

  if (isSessionInfoUpdateEvent(envelope.event)) {
    const agentThreadStatus = readAgentThreadStatus(envelope.event);
    const sessionUpdatedAt = normalizeSessionUpdatedAt(
      readSessionInfoUpdateMetadata(envelope.event)?.updatedAt,
    );
    return {
      ...state,
      ...(agentThreadStatus ? { agentThreadStatus } : {}),
      ...(sessionUpdatedAt ? { sessionUpdatedAt } : {}),
    };
  }

  if (envelope.event.type === "raw") {
    const availableCommandMetadata = readAvailableCommandMetadata(
      envelope.event.payload,
    );
    if (availableCommandMetadata) {
      return {
        ...state,
        availableCommandMetadata,
      };
    }
  }

  const nextState = {
    ...state,
    items: appendOneTimelineItem(
      state.items,
      toTimelineItem(envelope.runId, envelope.event),
    ),
  };

  if (envelope.event.type === "error") {
    return finishRun(nextState);
  }

  if (envelope.event.type !== "lifecycle") {
    return nextState;
  }

  if (envelope.event.status === "promptSent") {
    return {
      ...nextState,
      queuedPrompts: dequeueRunStartQueuedPrompt(nextState.queuedPrompts).queue,
      isAwaitingPromptResponse: true,
    };
  }
  if (envelope.event.status === "promptCompleted") {
    return { ...nextState, isAwaitingPromptResponse: false };
  }
  if (["completed", "cancelled"].includes(envelope.event.status)) {
    return finishRun(nextState);
  }

  return nextState;
}

export function createQueuedPrompt({
  id,
  text,
  source = "manual-queue",
  dispatchAfterRunStart = false,
  idempotencyKey,
  exchangeRequestId,
  exchangeRunId,
}: {
  id: string;
  text: string;
  source?: QueuedPromptSource;
  dispatchAfterRunStart?: boolean;
  idempotencyKey?: string;
  exchangeRequestId?: string;
  exchangeRunId?: string;
}): QueuedPrompt | null {
  const normalizedText = text.trim();
  if (!normalizedText) {
    return null;
  }

  return {
    id,
    text: normalizedText,
    source,
    ...(dispatchAfterRunStart ? { dispatchAfterRunStart: true } : {}),
    ...(idempotencyKey ? { idempotencyKey } : {}),
    ...(exchangeRequestId ? { exchangeRequestId } : {}),
    ...(exchangeRequestId && exchangeRunId ? { exchangeRunId } : {}),
  };
}

export function createRunStartQueuedPrompt({
  id,
  text,
  source = "first-run",
}: {
  id: string;
  text: string;
  source?: QueuedPromptSource;
}) {
  return createQueuedPrompt({
    id,
    text,
    source,
    dispatchAfterRunStart: true,
  });
}

export function appendQueuedPrompt(
  queue: QueuedPrompt[],
  queuedPrompt: QueuedPrompt | null,
) {
  if (!queuedPrompt || queue.some((item) => item.id === queuedPrompt.id)) {
    return queue;
  }

  return [...queue, queuedPrompt];
}

export function shouldAutoDispatchQueuedPrompt(queue: QueuedPrompt[]) {
  return queue.length > 0 && !queue[0].dispatchAfterRunStart && queue[0].deliveryState !== "failed";
}

export function dequeueRunStartQueuedPrompt(queue: QueuedPrompt[]) {
  const [firstPrompt, ...remainingQueue] = queue;
  if (!firstPrompt?.dispatchAfterRunStart) {
    return { queue, queuedPrompt: null };
  }

  return { queue: remainingQueue, queuedPrompt: firstPrompt };
}

export function moveQueuedPrompt(
  queue: QueuedPrompt[],
  fromIndex: number,
  toIndex: number,
) {
  if (
    fromIndex === toIndex ||
    fromIndex < 0 ||
    toIndex < 0 ||
    fromIndex >= queue.length ||
    toIndex >= queue.length
  ) {
    return queue;
  }

  const next = [...queue];
  const [movedPrompt] = next.splice(fromIndex, 1);
  next.splice(toIndex, 0, movedPrompt);
  return next;
}

export function updateQueuedPrompt(
  queue: QueuedPrompt[],
  promptId: string,
  text: string,
) {
  let updated = false;
  const nextQueue = queue.map((queuedPrompt) => {
    if (queuedPrompt.id !== promptId) {
      return queuedPrompt;
    }
    updated = true;
    return { ...queuedPrompt, text };
  });

  return { queue: nextQueue, updated };
}

export function removeQueuedPrompt(queue: QueuedPrompt[], promptId: string) {
  const index = queue.findIndex((queuedPrompt) => queuedPrompt.id === promptId);
  if (index < 0) {
    return { queue, queuedPrompt: null, index: -1 };
  }

  return {
    queue: [...queue.slice(0, index), ...queue.slice(index + 1)],
    queuedPrompt: queue[index],
    index,
  };
}

export function insertQueuedPrompt(
  queue: QueuedPrompt[],
  queuedPrompt: QueuedPrompt,
  index: number,
) {
  if (queue.some((item) => item.id === queuedPrompt.id)) {
    return queue;
  }

  const nextQueue = [...queue];
  nextQueue.splice(Math.max(0, Math.min(index, nextQueue.length)), 0, queuedPrompt);
  return nextQueue;
}

function finishRun(state: RunEventState): RunEventState {
  return {
    ...state,
    isAwaitingPromptResponse: false,
    queuedPrompts: [],
    isRunning: false,
    activeRunId: null,
  };
}

export type JournalRecord = { sequence: number; eventId?: string | null; event: unknown };

/** Keep raw records so losing the start of a merged item can be projected exactly as on late attach. */
export class RetainedRunRecords {
  private records: JournalRecord[] = [];
  private runId = "";

  apply(runId: string, fresh: JournalRecord[], floor?: number | null, gap = false) {
    if (this.runId !== runId || gap) {
      this.records = [];
      this.runId = runId;
    }
    const expired = floor != null && this.records.length > 0 && this.records[0].sequence < floor;
    if (expired) this.records = this.records.filter(record => record.sequence >= floor);
    if (floor != null) this.records.push(...fresh.filter(record => record.sequence >= floor));
    return { reset: gap || expired, records: expired ? [...this.records] : fresh };
  }
}
