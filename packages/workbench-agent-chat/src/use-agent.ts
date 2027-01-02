import { useEffect, useRef, useState } from "react";
import { createAgentChatClient, type AgentChatClient, type AgentChatSnapshot } from "@yoophi/workbench-agent-client";
import { faultToString, type AgentDescriptor, type AgentRunRequest, type AgentUsage, type CallOutcome, type ConnectionInfo } from "@yoophi/workbench-client";
import { bindDocumentSession, documentSession, type DocumentSession } from "./document-session.js";
import { allowMcpTools } from "./map-permission.js";
import { withMentions, type Mention } from "./message.js";
import { loadSelection, saveSelection, type Selection } from "./selection.js";

export type AgentOptions = {
  /** The Agentic Workbench server's address and token for this window, or null where there is no server (a plain browser). */
  connection: (() => Promise<ConnectionInfo>) | null;
  /** What the document's session is stored under, or null while the document has no stable name yet. */
  sessionKey: string | null;
  /** The folder the agent works in. Read when the document opens. */
  cwd: () => string | Promise<string>;
  /** How much the agent may do without asking. Read when a session starts; default "default". */
  permissionMode?: AgentRunRequest["permissionMode"];
  /** The app's own MCP server, handed to each session; its tools are allowed without asking. */
  mcp?: { name: string; url: () => Promise<string | null> };
  /** Prefix of the localStorage keys, normally the app's name. */
  storagePrefix: string;
  /** A note put before the first message of each session, such as which window the conversation is about. */
  intro?: () => string;
};

/** What one message may ask of its session, over the app's options: other rights, or environment variables for the agent's process. */
export type SessionSetup = Pick<AgentRunRequest, "permissionMode" | "agentEnv">;

export type Agent = ReturnType<typeof useAgent>;

const ended = ["failed", "closed", "lost", "uncertain"];

function output<T>(result: CallOutcome<T>): T {
  if (result.kind === "ok") return result.output;
  if (result.kind === "fault") throw new Error(faultToString(result.fault));
  throw new Error(result.kind === "unknown" ? "연결이 끊겨 요청 결과를 확인할 수 없습니다." : "에이전트 서버에 연결하지 못했습니다.");
}

/** One agent session for this window's document. `generation` changes when the window opens another document. */
export function useAgent(options: AgentOptions, generation: number) {
  const { sessionKey, storagePrefix } = options;
  const live = useRef<AgentChatClient | null>(null);
  const [agents, setAgents] = useState<AgentDescriptor[]>([]);
  const [selection, setSelection] = useState(() => loadSelection(storagePrefix));
  const [limits, setLimits] = useState<AgentUsage[]>([]);
  const [snapshot, setSnapshot] = useState<AgentChatSnapshot>();
  const [run, setRun] = useState("");
  const [queue, setQueue] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const busy = useRef(false);
  const current = useRef(options);
  current.current = options;
  /** The agent's own session ID for this document, kept here until the document gets a session key. */
  const known = useRef<DocumentSession | null>(null);
  const runGeneration = useRef(-1);
  /** The close of the session a model change ended. The agent keeps the conversation locked until it is done. */
  const closing = useRef<Promise<unknown> | undefined>(undefined);
  /** The setup of the running session, as JSON. */
  const setUp = useRef("");
  const session = snapshot?.sessions.find(item => item.id === run);
  const over = !!session && ended.includes(session.status);

  useEffect(() => {
    const { connection, cwd } = current.current;
    if (!connection) return;
    let client: AgentChatClient | undefined;
    let cancelled = false;
    setAgents([]);
    setSnapshot(undefined);
    setRun("");
    setQueue([]);
    setError("");
    setLoading(true);
    known.current = null;
    void (async () => {
      try {
        const workspace = await cwd();
        if (cancelled) return;
        client = createAgentChatClient({ workspace, connectionProvider: connection });
        live.current = client;
        client.subscribe(next => { if (!cancelled) setSnapshot(next); });
        output(await client.connect());
        const catalog = output(await client.listAgents());
        if (cancelled) return;
        setAgents(catalog);
        if (!catalog.length) setError("사용할 수 있는 에이전트가 없습니다.");
        void refreshLimits();
      } catch (reason) {
        if (!cancelled) setError(String(reason));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
      if (live.current === client) live.current = null;
      // Closing the workspace ends its session on the server; dispose covers a client that never connected.
      void client?.closeWorkspace().catch(() => undefined).finally(() => client?.dispose());
    };
  }, [generation]);

  /** Reads each agent's account and plan usage. Slow the first time, so nothing waits on it. */
  async function refreshLimits() {
    const result = await live.current?.getAgentUsage().catch(() => undefined);
    if (result?.kind !== "ok") return;
    // A provider sometimes answers without its usage windows; keep the ones already shown.
    setLimits(previous => result.output.map(next => next.windows?.length ? next
      : { ...next, windows: previous.find(item => item.agentId === next.agentId)?.windows ?? [] }));
  }

  // A stored choice may name an agent or model this machine no longer offers.
  const agent = agents.find(item => item.id === selection.agent) ?? agents[0];
  const model = agent?.models?.some(item => item.id === selection.model) ? selection.model : "";

  function select(next: Selection) {
    if (next.agent === agent?.id && next.model === model) return;
    setSelection(next);
    saveSelection(storagePrefix, next);
    // A session keeps the agent and model it started with, so the next message starts a new one.
    if (run) closing.current = live.current?.closeSession(run).catch(() => undefined);
    setRun("");
    setQueue([]);
  }

  // The agent reports its session ID when the session is created or resumed.
  useEffect(() => {
    const created = session?.events.filter(({ event }) => event.type === "lifecycle" && event.status === "sessionCreated").pop()?.event;
    if (!session || created?.type !== "lifecycle" || runGeneration.current !== generation) return;
    known.current = { agent: session.agentId, session: created.message };
    // A document without a key yet (unsaved) is bound when this runs again with one.
    if (sessionKey) bindDocumentSession(storagePrefix, sessionKey, known.current);
  }, [session, sessionKey, generation]);

  async function start(setup: SessionSetup) {
    const client = live.current;
    if (!client || !agent) return false;
    const runId = crypto.randomUUID();
    setRun(runId);
    runGeneration.current = generation;
    setUp.current = JSON.stringify(setup);
    const { sessionKey, mcp } = current.current;
    const bound = sessionKey ? documentSession(storagePrefix, sessionKey) : known.current;
    try {
      // Resuming while the earlier session still holds the conversation fails, and a new conversation starts instead.
      await closing.current;
      const url = await mcp?.url();
      output(await client.createSession({
        // Lets the agent read and edit the app's documents. The server drops it for agents without HTTP MCP.
        ...(mcp && url && { mcpServers: [{ type: "http" as const, name: mcp.name, url }] }),
        runId, agentId: agent.id, modelId: model || null, permissionMode: current.current.permissionMode ?? "default", ...setup,
        // A session belongs to one agent; another agent starts fresh and replaces the binding.
        ...(bound?.agent === agent.id && { resumeSessionId: bound.session, resumePolicy: "resumeIfAvailable" as const }),
      }));
      return true;
    } catch (reason) {
      setError(String(reason));
      return false;
    }
  }

  /**
   * Queues a message; it is sent once the session is ready. Starts the session on the first message.
   * A session keeps its setup, so a message with another one continues the conversation in a new session, once the agent is done.
   */
  async function submit(text: string, mentions: readonly Mention[] = [], setup: SessionSetup = {}) {
    if (!text.trim() || busy.current || !live.current || !agent) return false;
    const moves = !!run && !over && JSON.stringify(setup) !== setUp.current;
    if (moves && (queue.length || session?.status !== "ready")) {
      setError("다른 권한으로 하던 일이 끝난 뒤에 보내세요.");
      return false;
    }
    busy.current = true;
    setError("");
    try {
      if (moves) closing.current = live.current.closeSession(run).catch(() => undefined);
      const fresh = !run || over || moves;
      if (fresh && !(await start(setup))) return false;
      const message = withMentions(text, mentions);
      setQueue(list => [...list, fresh ? (current.current.intro?.() ?? "") + message : message]);
      return true;
    } finally {
      busy.current = false;
    }
  }

  useEffect(() => {
    const client = live.current;
    const next = queue[0];
    if (!client || !run || next === undefined || session?.status !== "ready" || session.streamError) return;
    setQueue(list => list.slice(1));
    client.send(run, next).then(output).catch(reason => {
      setError(String(reason));
      setQueue([]);
    });
  }, [queue, run, session]);

  /** Ends the running session mid-response. The binding stays, so the next message resumes the conversation. */
  function stop() {
    if (!run) return;
    closing.current = live.current?.closeSession(run).catch(() => undefined);
    setRun("");
    setQueue([]);
  }

  function respondPermission(permissionId: string, optionId: string) {
    live.current?.respondPermission(run, permissionId, optionId).then(output).catch(reason => setError(String(reason)));
  }

  // The session was given the app's MCP server so the agent can edit the document; its tools need no further consent.
  const allowed = useRef(new Set<string>());
  const allowance = options.mcp && allowMcpTools(options.mcp.name);
  const asking = session?.permissions.filter(permission => {
    const option = allowance?.(permission.title, permission.options);
    if (!option) return true;
    if (!permission.responding && !permission.outcome && !allowed.current.has(permission.id)) {
      allowed.current.add(permission.id);
      queueMicrotask(() => respondPermission(permission.id, option));
    }
    return false;
  }) ?? [];

  const usage = session?.events.filter(({ event }) => event.type === "usage").pop()?.event;
  // shortcut: like `mcpUnavailable`, the server reports a failed resume only as a diagnostic message.
  const fresh = session?.events.filter(({ event }) => event.type === "diagnostic" && event.message.includes("starting a new session")).pop()?.event;

  const sessions = snapshot?.sessions ?? [];

  return {
    // This conversation's sessions, oldest first: a stop, another model or another setup goes on in a new one.
    sessions: sessions.slice(sessions.map(item => item.agentId === agent?.id).lastIndexOf(false) + 1),
    // How full the session's context window is, as the agent last reported it.
    usage: usage?.type === "usage" ? usage : undefined,
    limits, refreshLimits,
    agents, agent, model, select, session, asking, queue, loading, submit, stop, respondPermission,
    // shortcut: the server only reports this as a diagnostic message; match a typed event when it has one.
    mcpUnavailable: !!session?.events.some(({ event }) => event.type === "diagnostic" && event.message.includes("HTTP MCP")),
    // Why the document's earlier conversation could not be continued, when a new one was started instead.
    resumeFailure: fresh?.type === "diagnostic" ? fresh.message : "",
    connection: snapshot?.connection,
    error: error || session?.error || session?.streamError || "",
  };
}
