import { invoke } from "@tauri-apps/api/core";
import { createAgentChatClient } from "@yoophi/workbench-agent-client";
import {
  faultToString,
  type CallOutcome,
  type ConnectionInfo,
} from "@yoophi/workbench-client";

export const chooseFolder = () => invoke<string | null>("choose_folder");
export type Entry = { path: string; directory: boolean };
export const listFolder = (relative: string) =>
  invoke<Entry[]>("list_folder", { relative });
export function workspaceClient(workspace: string) {
  return createAgentChatClient({
    workspace,
    connectionProvider: () => invoke<ConnectionInfo>("connection"),
  });
}
export function output<T>(result: CallOutcome<T>): T {
  if (result.kind === "ok") return result.output;
  if (result.kind === "fault") throw new Error(faultToString(result.fault));
  throw new Error(
    result.kind === "unknown"
      ? "연결이 끊겨 요청 결과를 확인할 수 없습니다."
      : "서버에 연결하지 못했습니다.",
  );
}
