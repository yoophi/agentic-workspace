import { homeDir, join } from "@tauri-apps/api/path";
import { useEffect, useRef, useState } from "react";
import type {
  AgentChatClient,
  AgentDescriptor,
  AgentChatSnapshot,
} from "@yoophi/workbench-agent-client";
import {
  chooseFolder,
  output,
  workspaceClient,
} from "@/entities/session/workspace";

export function useWorkspace() {
  const live = useRef<AgentChatClient | null>(null);
  const [workspace, setWorkspace] = useState("");
  const [agents, setAgents] = useState<AgentDescriptor[]>([]);
  const [agent, setAgent] = useState("");
  const [model, setModel] = useState("");
  const [snapshot, setSnapshot] = useState<AgentChatSnapshot>();
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const locked = useRef(false);
  const [run, setRun] = useState("");
  const session = snapshot?.sessions.find((s) => s.id === run);
  useEffect(
    () => () => {
      live.current?.dispose();
    },
    [],
  );
  async function selectFolder() {
    if (locked.current) return;
    locked.current = true;
    setLoading(true);
    setError("");
    try {
      const path = await chooseFolder();
      if (!path) return;
      if (live.current) output(await live.current.closeWorkspace());
      setAgents([]);
      setSnapshot(undefined);
      setRun("");
      setModel("");
      setWorkspace(path);
      setAgent("");
      const client = workspaceClient(path);
      live.current = client;
      client.subscribe(setSnapshot);
      output(await client.connect());
      const catalog = output(await client.listAgents());
      setAgents(catalog);
      setAgent(catalog[0]?.id ?? "");
      if (!catalog.length) setError("사용할 수 있는 에이전트가 없습니다.");
    } catch (e) {
      setError(String(e));
    } finally {
      locked.current = false;
      setLoading(false);
    }
  }
  async function selectAgent(id: string) {
    if (locked.current || !live.current) return;
    setAgent(id);
    setModel("");
    locked.current = true;
    setLoading(true);
    try {
      setAgents(output(await live.current.listAgents()));
    } catch (e) {
      setError(String(e));
    } finally {
      locked.current = false;
      setLoading(false);
    }
  }
  async function start() {
    if (!live.current || locked.current || !agent) return false;
    locked.current = true;
    setLoading(true);
    setError("");
    const runId = crypto.randomUUID();
    setRun(runId);
    try {
      output(
        await live.current.createSession({
          runId,
          agentId: agent,
          // The managed Pi installer puts its launcher here. AW appends its
          // normal search path when spawning the ACP adapter.
          ...(agent === "pi-coding-agent" && {
            agentEnv: { PATH: await join(await homeDir(), ".local", "bin") },
          }),
          modelId: model || null,
          permissionMode: "default",
        }),
      );
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      locked.current = false;
      setLoading(false);
    }
  }
  async function end() {
    if (!live.current || !run || locked.current) return;
    locked.current = true;
    setLoading(true);
    try {
      output(await live.current.closeSession(run));
      setRun("");
      setError("");
    } catch (e) {
      setError(String(e));
    } finally {
      locked.current = false;
      setLoading(false);
    }
  }
  return {
    workspace,
    agents,
    agent,
    model,
    session,
    run,
    client: live.current,
    loading,
    error,
    connection: snapshot?.connection,
    setError,
    selectFolder,
    selectAgent,
    setModel,
    start,
    end,
  };
}
