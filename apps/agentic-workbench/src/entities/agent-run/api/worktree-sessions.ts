import { invoke } from "@tauri-apps/api/core";
import type { OperationMap } from "@yoophi/workbench-client";

export type WorktreeBenches = OperationMap["bench.list"]["output"];

export function listWindowWorktreeBenches() {
  return invoke<WorktreeBenches>("window_worktree_benches");
}

export type CliRun = { benchId: string; runId: string };
export function replayCliRun(run: CliRun, afterSequence: number) {
  return invoke<OperationMap["run.replay"]["output"]>("window_cli_replay", { ...run, afterSequence });
}
export function promptCliRun(run: CliRun, prompt: string, key: string) {
  return invoke<void>("window_cli_prompt", { ...run, prompt, key });
}
export function respondCliPermission(run: CliRun, permissionId: string, optionId: string) {
  return invoke<void>("window_cli_permission", { ...run, permissionId, optionId });
}
