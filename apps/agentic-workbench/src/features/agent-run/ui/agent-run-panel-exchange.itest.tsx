// @vitest-environment happy-dom
// 044 Codex r7(apps medium): **실제 AgentRunPanel**을 실제 시험 host(042 router + 실제 런타임 + 감시 루프)에 앱 transport
// (`createHttpTransport` → command 표)와 네트워크 이벤트 계층으로 붙인다. 교환은 043 원장(`createExchangeReconciler`)이 라우팅·
// 확인하고, 라우팅은 작업 영역 화면과 같이 패널의 `externalPromptRequest`로 넣는다(worktree-agent-run-area의 `route`). 패널
// 액션(프롬프트 전송·대기 항목 제거)은 사용자가 누르는 버튼을 그대로 누른다.
//
// 흐름: 패널 run의 첫 turn이 권한을 기다리는 동안(바쁨) 교환이 온다 → 원장이 패널 대기열에 넣고 확인 → 소유자가 wait-stop →
// (a) 제거: 패널의 제거 버튼 → 서버 전달 포기(C) → `pendingExchanges` 0 → 권한 응답으로 turn 끝 → 서버 정지. 지운 교환은 run에
// 가지 않는다. (b) 교환 항목은 대기열에 머문다 → turn이 끝나면 패널 자동 전송이 이어 가기 표지로 보낸다(K) →
// 서버 정지.
import { createEventClient, createWorkbenchClient, type OperationId } from "@yoophi/workbench-client";
import { connectTo, startHost, type HostInfo } from "@yoophi/workbench-client/test-host";
import { act } from "react";
import { afterEach, describe, expect, it, onTestFailed, vi } from "vitest";

import { createExchangeReconciler } from "@/features/agent-run/model/exchange-reconciler";
import { createHttpTransport } from "@/shared/api/transport/http-transport";
import {
  compatTransport,
  MESSAGE_NOT_APPLIED,
  MESSAGE_RESULT_UNKNOWN,
  setTransport,
} from "@/shared/api/transport";
import type { Transport } from "@/shared/api/transport/transport";
import {
  createNetworkEvents,
  EXCHANGE_REQUESTED_EVENT,
  EXCHANGE_STATUS_EVENT,
} from "@/shared/api/transport/network-events";

import {
  cleanupAgentRunPanelTests,
  renderAgentRunPanel,
  waitForAgentRunPanel,
} from "./agent-run-panel.test-harness";

let cleanup: Array<() => Promise<void> | void> = [];
afterEach(async () => {
  await cleanupAgentRunPanelTests();
  for (const step of cleanup.reverse()) {
    await step();
  }
  cleanup = [];
});

type Recorded = { command: string; args: Record<string, unknown> };
type SendPromptHttpAttempt = {
  input: unknown;
  idempotencyKey: string | undefined;
  outcome: { kind: string; replayed?: boolean };
};

function queuedPromptButton(position: number, action: "제거" | "즉시 전송") {
  return document.querySelector<HTMLButtonElement>(`button[aria-label='${position}번 대기 prompt ${action}']`);
}

/** 화면의 다음 `run.cancel` 한 번의 호출 결과(Codex r8): `notApplied`는 보내지 않고 "보내지 않음", `unknownNotApplied`는
 *  보내지 않고 "결과 모름", `unknownApplied`는 실제 서버에 보낸 뒤 답을 버리고 "결과 모름"(응답 유실). 그 밖의 호출과
 *  이벤트 스트림은 그대로 실제 서버로 간다. */
type CancelInjection = "notApplied" | "unknownNotApplied" | "unknownApplied";

async function scenario({ drainFirst = true }: { drainFirst?: boolean } = {}) {
  // 화면은 브라우저 환경(happy-dom)의 fetch·WebSocket으로 붙는다 — 데스크톱 webview처럼 출처를 싣고, 서버 허용 출처에 있다.
  // turn 경계 lifecycle(`promptSent`·`promptCompleted`)은 실제 ACP runner처럼 낸다 — 시험 host의 엔진은 scripted engine이다.
  const host = await startHost({
    HOST_PERMISSION_ID: "p1",
    HOST_ALLOWED_ORIGINS: window.location.origin,
    HOST_PROMPT_LIFECYCLE: "1",
  });
  cleanup.push(() => host.stop());
  // 실패 진단: host의 접근 기록(stderr — 거절된 출처·WebSocket 업그레이드 등)을 실패한 시험에만 보인다.
  const hostLog: string[] = [];
  host.process.stderr.on("data", (chunk: Buffer) => hostLog.push(chunk.toString("utf8")));
  onTestFailed(() => {
    console.error(`--- host stderr ---\n${hostLog.join("")}`);
  });
  const target = { current: host as HostInfo };
  const windowConnection = await connectTo(target);
  cleanup.push(() => windowConnection.close());
  const ownerConnection = await connectTo(target, "owner");
  cleanup.push(() => ownerConnection.close());
  const client = createWorkbenchClient({ connection: windowConnection });
  const sendPromptHttpAttempts: SendPromptHttpAttempt[] = [];
  let nextCancel: CancelInjection | undefined;
  let cancelGate: { gate: Promise<void>; held: () => void } | undefined;
  const cancelsReachingServer: unknown[] = [];
  /** Codex r11: 다음 전달 포기 한 번을 문이 열릴 때까지 붙잡고, 보내지 않은 채 "보내지 않음"(notApplied)으로 끝낸다. */
  let nextDiscard: { gate: Promise<void>; held: () => void } | undefined;
  /** Codex r12: 다음 교환 전달(`run.sendPrompt` + 이어 가기 표지) 한 번을 실제 서버에 보내 적용되게 한 뒤, 문이 열리면 답을 잃은
   *  것(unknown)으로 끝낸다. */
  let nextSend: { requestId: string; gate: Promise<void>; held: () => void } | undefined;
  const screenClient: typeof client = {
    call: async (operation, input, options) => {
      if (
        operation === ("run.sendPrompt" as OperationId) &&
        nextSend &&
        (input as { continuation?: { exchangeRequestId?: string } }).continuation?.exchangeRequestId === nextSend.requestId
      ) {
        const held = nextSend;
        nextSend = undefined;
        const applied = await client.call(operation, input, options);
        sendPromptHttpAttempts.push({ input: structuredClone(input), idempotencyKey: options?.idempotencyKey, outcome: applied });
        expect(applied.kind, "the injected delivery really reached the server").toBe("ok");
        held.held();
        await held.gate;
        return { kind: "unknown", reason: "lost" };
      }
      if (operation === ("exchange.discardDelivery" as OperationId) && nextDiscard) {
        const held = nextDiscard;
        nextDiscard = undefined;
        held.held();
        await held.gate;
        return { kind: "notApplied", reason: "offline" };
      }
      if (operation === ("run.cancel" as OperationId) && cancelGate) {
        const held = cancelGate;
        cancelGate = undefined;
        held.held();
        await held.gate;
      }
      if (operation === ("run.cancel" as OperationId) && nextCancel) {
        const mode = nextCancel;
        nextCancel = undefined;
        if (mode === "notApplied") {
          return { kind: "notApplied", reason: "offline" };
        }
        if (mode === "unknownApplied") {
          cancelsReachingServer.push(await client.call(operation, input, options));
        }
        return { kind: "unknown", reason: "lost" };
      }
      if (operation === ("run.cancel" as OperationId)) {
        cancelsReachingServer.push(input);
      }
      const outcome = await client.call(operation, input, options);
      if (operation === ("run.sendPrompt" as OperationId)) {
        sendPromptHttpAttempts.push({ input: structuredClone(input), idempotencyKey: options?.idempotencyKey, outcome });
      }
      return outcome;
    },
  };
  const ownerClient = createWorkbenchClient({ connection: ownerConnection });
  const callWith =
    (via: typeof client) =>
    async <T = Record<string, unknown>>(operation: string, input: unknown): Promise<T> => {
      const outcome = await via.call(operation as OperationId, input as never);
      if (outcome.kind !== "ok") {
        throw new Error(`${operation}: ${JSON.stringify(outcome)}`);
      }
      return outcome.output as T;
    };
  const call = callWith(client);
  const owner = callWith(ownerClient);
  const status = () => owner<{ state: string; activeWork: Record<string, number> }>("server.status", {});

  const bench = (await call<{ benchId: string }>("bench.open", { workingDirectory: host.workDir })).benchId;
  const events = createEventClient({ connection: windowConnection, graceMs: 0 });
  cleanup.push(() => events.close());
  const network = createNetworkEvents({ events, client });
  network.noteBench(bench);
  const http = createHttpTransport({ client: screenClient, ensureWindowBench: async () => bench, windowLabel: "session-a", events: network });
  // 패널이 보낸 command를 기록한다(전송은 그대로 실제 서버로).
  const recorded: Recorded[] = [];
  /** Codex r12: 패널이 받은 run lifecycle(`<runId>:<status>`). 패널 callback이 끝난 뒤 적는다 — 적혔으면 패널이 처리했다. */
  const lifecycleSeen: string[] = [];
  const recording: Transport = {
    kind: http.kind,
    invoke: (command, args, options) => {
      recorded.push({ command, args: args ?? {} });
      return http.invoke(command, args, options);
    },
    listen: <T,>(event: string, callback: (payload: T) => void | Promise<void>) =>
      http.listen<T>(event, async (payload) => {
        await callback(payload);
        const envelope = payload as { runId?: string; event?: { type?: string; status?: string } } | undefined;
        if (envelope?.event?.type === "lifecycle" && envelope.runId) {
          lifecycleSeen.push(`${envelope.runId}:${envelope.event.status}`);
        }
      }),
  };
  setTransport(recording);
  cleanup.push(() => setTransport(compatTransport));

  // 교환을 보내는 쪽 run(쉬는 상태).
  await call("run.start", { benchId: bench, request: { goal: "g", agentId: "codex", runId: "source" } });
  await call("run.respondPermission", { benchId: bench, runId: "source", permissionId: "p1", optionId: "allow" });

  // 실제 패널: 첫 prompt로 run을 시작한다. 첫 turn은 권한을 기다린다(바쁨).
  const panel = await renderAgentRunPanel({
    panelId: "p2",
    workingDirectory: host.workDir,
    externalPromptRequest: { id: "start-1", text: "Work on the task", delivery: "send" },
  });
  await waitForAgentRunPanel(() => recorded.some((item) => item.command === "start_agent_run"), 15_000);
  const start = recorded.find((item) => item.command === "start_agent_run");
  const panelRun = (start?.args.request as { runId: string }).runId;
  await vi.waitFor(async () => expect((await status()).activeWork.busyRuns).toBe(1), { timeout: 15_000, interval: 20 });

  await owner("lease.acquire", { clientKind: "desktop", clientId: "app" });
  await call("exchange.syncWorkspace", {
    benchId: bench,
    request: {
      worktreePath: host.workDir,
      revision: 1,
      focusedPanelId: "main",
      panels: [
        { panelId: "main", title: "Main", runId: "source", status: "running" },
        { panelId: "p2", title: "Panel", runId: panelRun, status: "running" },
      ],
    },
  });

  // 작업 영역 화면의 라우팅과 같다: 원장이 대상 패널의 `externalPromptRequest`로 넣고 확인한다.
  const acked: string[] = [];
  const reconciler = createExchangeReconciler({
    route: (request) => {
      void panel.rerender({
        externalPromptRequest: {
          id: request.requestId,
          text: request.message,
          delivery: request.delivery,
          exchangeRequestId: request.requestId,
        },
      });
      return { routed: true };
    },
    acknowledge: async (ack) => {
      await call("exchange.acknowledge", { benchId: bench, request: ack });
      acked.push(ack.requestId);
    },
  });
  await network.listen(EXCHANGE_REQUESTED_EVENT, (payload) => reconciler.handleRequested(payload as never));
  await network.listen(EXCHANGE_STATUS_EVENT, (payload) => reconciler.observeStatus(payload as never));

  await call("exchange.send", {
    benchId: bench,
    request: { requestId: "x-1", sourcePanelId: "main", targetPanelId: "p2", message: "hello peer", delivery: "queue" },
  });
  await vi.waitFor(() => expect(acked).toEqual(["x-1"]), { timeout: 15_000, interval: 20 });
  await waitForAgentRunPanel(() => queuedPromptButton(1, "제거") !== null, 15_000);

  const requestWaitStop = () => owner<{ state: string }>("server.stop", { mode: "wait" });
  const beginWaitStop = async () => {
    const draining = await requestWaitStop();
    expect(draining.state).toBe("drainingWait");
  };
  if (drainFirst) {
    await beginWaitStop();
    const before = await status();
    expect(before.activeWork.busyRuns).toBe(1);
    expect(before.activeWork.pendingExchanges).toBe(1);
  }

  const respondPermission = (runId: string) =>
    call("run.respondPermission", { benchId: bench, runId, permissionId: "p1", optionId: "allow" });
  const finishTurn = () => respondPermission(panelRun);
  const stopped = () =>
    vi.waitFor(
      async () => {
        const outcome = await ownerClient.call("server.status" as OperationId, {} as never);
        expect(outcome.kind === "fault" ? outcome.fault.code : outcome.kind).toBe("unavailable");
      },
      { timeout: 15_000, interval: 50 },
    );
  const exchangeSends = () =>
    recorded.filter(
      (item) =>
        item.command === "send_prompt_to_run" &&
        (item.args.continuation as { exchangeRequestId?: string } | undefined)?.exchangeRequestId === "x-1",
    );
  const injectNextCancel = (mode: CancelInjection) => {
    nextCancel = mode;
  };
  /** 다음 취소 한 번을 붙잡는다(`release`로 답을 돌려준다). `held`는 화면이 취소를 보냈고 답을 기다리는 중일 때 풀린다. */
  const holdNextCancel = (mode: CancelInjection) => {
    let release!: () => void;
    let markHeld!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const held = new Promise<void>((resolve) => {
      markHeld = resolve;
    });
    nextCancel = mode;
    cancelGate = { gate, held: markHeld };
    return { release, held };
  };
  /** 다음 전달 포기 한 번을 붙잡는다(`release`로 notApplied를 돌려준다). */
  const holdNextDiscard = () => {
    let release!: () => void;
    let markHeld!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const held = new Promise<void>((resolve) => {
      markHeld = resolve;
    });
    nextDiscard = { gate, held: markHeld };
    return { release, held };
  };
  /** 다음 교환 전달 한 번을 서버에 적용되게 한 뒤 답을 붙잡는다(`release`로 unknown을 돌려준다). */
  const holdNextSendApplied = (requestId: string) => {
    let release!: () => void;
    let markHeld!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const held = new Promise<void>((resolve) => {
      markHeld = resolve;
    });
    nextSend = { requestId, gate, held: markHeld };
    return { release, held };
  };
  const sendExchange = async (requestId: string, message: string) => {
    await call("exchange.send", {
      benchId: bench,
      request: { requestId, sourcePanelId: "main", targetPanelId: "p2", message, delivery: "queue" },
    });
    await vi.waitFor(() => expect(acked).toContain(requestId), { timeout: 15_000, interval: 20 });
  };
  const exchangeSendsOf = (requestId: string) =>
    recorded.filter(
      (item) =>
        item.command === "send_prompt_to_run" &&
        (item.args.continuation as { exchangeRequestId?: string } | undefined)?.exchangeRequestId === requestId,
    );
  return {
    panel,
    panelRun,
    recorded,
    status,
    finishTurn,
    stopped,
    exchangeSends,
    injectNextCancel,
    holdNextCancel,
    holdNextDiscard,
    holdNextSendApplied,
    lifecycleSeen,
    sendExchange,
    exchangeSendsOf,
    cancelsReachingServer,
    respondPermission,
    beginWaitStop,
    requestWaitStop,
    sendPromptHttpAttempts,
  };
}

function findButton(name: string) {
  return [...document.querySelectorAll("button")].find((button) => button.textContent?.trim() === name) ?? null;
}

async function press(name: string) {
  await act(async () => {
    findButton(name)?.click();
  });
}

describe("real server: AgentRunPanel queue actions on an acknowledged exchange during a wait-stop", () => {
  it("delivers Send and Enter behind an existing exchange after the permission wait ends", async () => {
    const s = await scenario({ drainFirst: false });
    await s.panel.enterPrompt("First follow-up");
    await s.panel.clickButton("Send");
    await s.panel.enterPrompt("Second follow-up");
    await s.panel.pressPromptKey("Enter");
    expect(queuedPromptButton(3, "제거")).not.toBeNull();
    const sends = () => s.recorded.filter((item) => item.command === "send_prompt_to_run");
    expect(sends()).toEqual([]);
    await s.finishTurn();
    await vi.waitFor(() => {
      expect(s.sendPromptHttpAttempts.map((attempt) => attempt.outcome.kind)).toEqual(["ok", "ok", "ok"]);
      expect(s.lifecycleSeen.filter((entry) => entry === `${s.panelRun}:promptCompleted`)).toHaveLength(4);
    }, { timeout: 15_000, interval: 20 });
    expect(sends().map((item) => item.args.prompt)).toEqual(["hello peer", "First follow-up", "Second follow-up"]);
    expect(s.recorded.filter((item) => item.command === "steer_prompt_to_run")).toEqual([]);
  });

  it.each(["notApplied", "unknownNotApplied"] as const)(
    "a cancel with result %s keeps the exchange, which is delivered after the turn, and the server stops",
    async (mode) => {
      const s = await scenario();
      s.injectNextCancel(mode);
      await press("Cancel");
      const shown = mode === "notApplied" ? MESSAGE_NOT_APPLIED : MESSAGE_RESULT_UNKNOWN;
      await waitForAgentRunPanel(() => s.panel.container.textContent?.includes(shown) ?? false, 15_000);

      expect(s.cancelsReachingServer, "the injected cancel never reached the server").toEqual([]);
      expect(s.recorded.filter((item) => item.command === "start_agent_run"), "no replacement run").toHaveLength(1);
      expect(s.recorded.filter((item) => item.command === "discard_agent_exchange_delivery")).toEqual([]);
      expect(queuedPromptButton(1, "제거"), "the exchange item is still queued").not.toBeNull();
      const held = await s.status();
      expect(held.activeWork.busyRuns).toBe(1);
      expect(held.activeWork.pendingExchanges).toBe(1);

      // turn이 끝나면 패널이 교환을 이어 가기 표지로 보낸다 → 교환 소비(pendingExchanges 0)·바쁜 run 없음 → 서버 정지.
      await s.finishTurn();
      await s.stopped();
      expect(s.exchangeSends(), "the exchange was delivered once with its continuation").toHaveLength(1);
    },
  );

  it("a cancel applied during a wait-stop lets the server stop without a duplicate run", async () => {
    const s = await scenario();
    s.injectNextCancel("unknownApplied");
    await press("Cancel");
    await vi.waitFor(() => expect(s.cancelsReachingServer, "the cancel reached the server").toHaveLength(1), {
      timeout: 15_000,
      interval: 20,
    });
    await s.stopped();
    await waitForAgentRunPanel(() => queuedPromptButton(1, "제거") === null, 15_000);
    expect(s.exchangeSends(), "nothing was sent to the cancelled run").toEqual([]);
    const starts = s.recorded.filter((item) => item.command === "start_agent_run");
    expect(starts).toHaveLength(1);
  });

  it("an exchange that arrived while a cancel was pending survives an unknown result and is delivered", async () => {
    const s = await scenario({ drainFirst: false });
    const hold = s.holdNextCancel("unknownNotApplied");
    await press("Cancel");
    await hold.held;
    await s.sendExchange("x-2", "second peer message");
    await waitForAgentRunPanel(() => s.panel.container.textContent?.includes("second peer message") ?? false, 15_000);
    await act(async () => {
      hold.release();
    });
    await waitForAgentRunPanel(() => s.panel.container.textContent?.includes(MESSAGE_RESULT_UNKNOWN) ?? false, 15_000);

    expect(s.cancelsReachingServer, "the injected cancel never reached the server").toEqual([]);
    expect(s.panel.container.textContent, "the exchange that arrived during the cancel is still queued").toContain(
      "second peer message",
    );
    expect(s.recorded.filter((item) => item.command === "discard_agent_exchange_delivery")).toEqual([]);
    await s.beginWaitStop();
    const held = await s.status();
    expect(held.activeWork.pendingExchanges).toBe(2);

    await s.finishTurn();
    await s.stopped();
    expect(s.exchangeSendsOf("x-1"), "the first exchange was delivered once").toHaveLength(1);
    expect(s.exchangeSendsOf("x-2"), "the exchange that arrived during the cancel was delivered once").toHaveLength(1);
    expect(s.recorded.filter((item) => item.command === "start_agent_run"), "no replacement run").toHaveLength(1);
  });

  it("a turn that ended while a cancel was pending does not block delivery after an unknown result", async () => {
    const s = await scenario({ drainFirst: false });
    const hold = s.holdNextCancel("unknownNotApplied");
    await press("Cancel");
    await hold.held;
    await s.finishTurn();
    await vi.waitFor(async () => expect((await s.status()).activeWork.busyRuns).toBe(0), { timeout: 15_000, interval: 20 });
    await s.sendExchange("x-2", "second peer message");
    await waitForAgentRunPanel(() => s.panel.container.textContent?.includes("second peer message") ?? false, 15_000);
    expect(s.exchangeSendsOf("x-1"), "nothing is sent into the run while its cancel is pending").toEqual([]);
    expect(s.exchangeSendsOf("x-2")).toEqual([]);
    await s.beginWaitStop();
    expect((await s.status()).activeWork.pendingExchanges, "both acknowledged exchanges wait for delivery").toBe(2);
    await act(async () => {
      hold.release();
    });
    await waitForAgentRunPanel(() => s.panel.container.textContent?.includes(MESSAGE_RESULT_UNKNOWN) ?? false, 15_000);

    await s.stopped();
    expect(s.cancelsReachingServer, "the injected cancel never reached the server").toEqual([]);
    expect(s.exchangeSendsOf("x-1"), "the queued exchange was delivered once").toHaveLength(1);
    expect(s.exchangeSendsOf("x-2"), "the exchange that arrived afterwards was delivered once").toHaveLength(1);
    expect(s.recorded.filter((item) => item.command === "start_agent_run"), "no replacement run").toHaveLength(1);
    expect(s.recorded.filter((item) => item.command === "discard_agent_exchange_delivery")).toEqual([]);
  });

  it("a discard that failed after the user starts another run does not revive the exchange; the next prompt reaches the new run", async () => {
    const s = await scenario({ drainFirst: false });
    const discard = s.holdNextDiscard();
    await act(async () => {
      queuedPromptButton(1, "제거")?.click();
    });
    await discard.held;
    await s.panel.clickButton("Cancel");
    await s.panel.enterPrompt("Replacement run");
    await s.panel.clickButton("Run");
    await waitForAgentRunPanel(
      () => s.recorded.filter((item) => item.command === "start_agent_run").length === 2,
      15_000,
    );
    const replacement = (s.recorded.filter((item) => item.command === "start_agent_run")[1].args.request as { runId: string })
      .runId;
    await vi.waitFor(async () => expect((await s.status()).activeWork.busyRuns).toBe(1), { timeout: 15_000, interval: 20 });
    await s.panel.rerender({ externalPromptRequest: { id: "manual-3", text: "Follow-up work", delivery: "queue" } });
    await waitForAgentRunPanel(() => s.panel.container.textContent?.includes("Follow-up work") ?? false, 15_000);
    await act(async () => {
      discard.release();
    });
    await waitForAgentRunPanel(() => s.panel.container.textContent?.includes(MESSAGE_NOT_APPLIED) ?? false, 15_000);
    expect(s.panel.container.textContent, "the old run's exchange is not revived in the new run's queue").not.toContain(
      "hello peer",
    );

    // 새 run의 첫 turn이 끝나면 다음 일반 prompt가 새 run에 전달된다(옛 교환이 선두를 막지 않는다).
    await s.respondPermission(replacement);
    await vi.waitFor(
      () =>
        expect(
          s.recorded.filter((item) => item.command === "send_prompt_to_run" && item.args.prompt === "Follow-up work"),
        ).toHaveLength(1),
      { timeout: 15_000, interval: 20 },
    );
    const follow = s.recorded.find((item) => item.command === "send_prompt_to_run" && item.args.prompt === "Follow-up work");
    expect(follow?.args.runId, "the follow-up goes to the new run").toBe(replacement);
    expect(s.exchangeSends(), "the old exchange never reached any run").toEqual([]);

    // 끝난 run이 대상인 교환은 서버가 세지 않는다: 활동이 없으니 wait-stop은 곧바로(또는 비운 뒤) 멈춘다.
    expect((await s.status()).activeWork.pendingExchanges, "an exchange whose target run ended is not counted").toBe(0);
    const stop = await s.requestWaitStop();
    expect(["drainingWait", "stopping"]).toContain(stop.state);
    await s.stopped();
    expect(s.exchangeSends()).toEqual([]);
  });

  // r12의 늦은 unknown 순서 + r13 stable-key 계약: 적용된 교환의 promptCompleted를 패널이 먼저 처리한 뒤 HTTP 응답을 잃어도
  // 같은 key·payload로 다시 보낸다. 서버의 replayed=true가 결과를 확정하고 실제 host turn은 한 번뿐이다. 같은 run의 unrelated
  // promptSent는 적용 판정에 쓰지 않는다.
  it("retries an unknown exchange with the same stable key; replay metadata confirms one host turn and the next exchange drains", async () => {
    const s = await scenario({ drainFirst: false });
    const send = s.holdNextSendApplied("x-1");
    await s.finishTurn();
    await send.held;
    // x-1의 실제 turn completion을 패널이 받은 뒤에야 첫 HTTP 호출을 unknown으로 끝낸다(초기 turn + x-1 = 2).
    await vi.waitFor(
      () => expect(s.lifecycleSeen.filter((entry) => entry === `${s.panelRun}:promptCompleted`)).toHaveLength(2),
      { timeout: 15_000, interval: 20 },
    );
    await act(async () => {
      send.release();
    });
    await vi.waitFor(() => expect(s.sendPromptHttpAttempts.filter((attempt) => attempt.idempotencyKey?.includes("x-1"))).toHaveLength(2), {
      timeout: 15_000,
      interval: 20,
    });
    const x1Attempts = s.sendPromptHttpAttempts.filter((attempt) => attempt.idempotencyKey?.includes("x-1"));
    expect(x1Attempts[0].idempotencyKey).toBe(x1Attempts[1].idempotencyKey);
    expect(x1Attempts[0].input).toEqual(x1Attempts[1].input);
    expect(x1Attempts.map((attempt) => attempt.outcome.kind)).toEqual(["ok", "ok"]);
    expect(x1Attempts[0].outcome.replayed ?? false).toBe(false);
    expect(x1Attempts[1].outcome.replayed).toBe(true);
    await vi.waitFor(
      () => {
        expect(s.lifecycleSeen.filter((entry) => entry === `${s.panelRun}:promptSent`)).toHaveLength(2);
        expect(s.lifecycleSeen.filter((entry) => entry === `${s.panelRun}:promptCompleted`)).toHaveLength(2);
      },
      { timeout: 15_000, interval: 20 },
    );
    await vi.waitFor(async () => expect((await s.status()).activeWork.busyRuns).toBe(0), { timeout: 15_000, interval: 20 });

    await s.sendExchange("x-2", "second peer message");
    await vi.waitFor(async () => expect((await s.status()).activeWork.pendingExchanges).toBe(0), { timeout: 15_000, interval: 20 });
    // 전달이 빨리 끝나면 정지 요청이 곧바로 `stopping`일 수 있다(활동 0) — 어느 쪽이든 서버가 멈춰야 한다.
    await s.requestWaitStop();
    await s.stopped();
    expect(s.exchangeSendsOf("x-1"), "the UI made one stable-key retry after the lost reply").toHaveLength(2);
    expect(s.exchangeSendsOf("x-2"), "the next exchange was delivered once").toHaveLength(1);
    expect(s.recorded.filter((item) => item.command === "start_agent_run"), "no replacement run").toHaveLength(1);
  });

  it("removing the queued exchange discards it on the server, so the wait-stop completes after the turn", async () => {
    const s = await scenario();
    await act(async () => {
      queuedPromptButton(1, "제거")?.click();
    });
    await waitForAgentRunPanel(() => queuedPromptButton(1, "제거") === null, 15_000);
    await vi.waitFor(async () => expect((await s.status()).activeWork.pendingExchanges).toBe(0), {
      timeout: 15_000,
      interval: 20,
    });
    expect(s.recorded.filter((item) => item.command === "discard_agent_exchange_delivery")).toEqual([
      { command: "discard_agent_exchange_delivery", args: { requestId: "x-1" } },
    ]);

    await s.finishTurn();
    await s.stopped();
    expect(s.exchangeSends(), "the discarded exchange never reached the run").toEqual([]);
  });

  it("does not steer a queued exchange; the panel sends it with its continuation after the turn and the server stops", async () => {
    const s = await scenario();
    expect(queuedPromptButton(1, "즉시 전송")).toBeNull();
    expect(s.recorded.filter((item) => item.command === "steer_prompt_to_run")).toEqual([]);
    expect((await s.status()).activeWork.pendingExchanges).toBe(1);

    await s.finishTurn();
    await s.stopped();
    expect(s.exchangeSends(), "the panel queue delivered the exchange once with its continuation").toHaveLength(1);
  });
});
