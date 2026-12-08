import { invoke, isTauri } from "@tauri-apps/api/core";
import { homeDir } from "@tauri-apps/api/path";
import { useAgent } from "@yoophi/workbench-agent-chat";
import type { ConnectionInfo } from "@yoophi/workbench-client";

const sessionNote = (path: string) =>
  `[markdown-annotator] 이 대화는 Markdown Annotator에 열린 문서 ${path} 에 대한 것입니다. 메시지가 "# Markdown Annotations"로 시작하면 사용자가 이 문서에 단 annotation 목록입니다.\n\n`;

/** 세션 첫 메시지 앞에 붙는 안내. 화면에는 보여주지 않는다. */
export const sessionNotePattern = /^\[markdown-annotator\][^\n]*\n\n/;

const isExample = (path: string) => path.startsWith("examples/");

/**
 * 이 창에 열린 문서 하나에 대한 에이전트 세션. 문서 경로로 저장해 다시 열면 이어진다.
 * 에이전트는 문서가 있는 폴더에서 일하고, 예제 문서는 실제 파일이 없어 홈 폴더를 쓴다.
 */
export const useDocumentAgent = (path: string) =>
  useAgent(
    {
      // ACP 에이전트는 Agentic Workbench 서버가 실행한다. 일반 브라우저에는 서버가 없다.
      connection: isTauri() ? () => invoke<ConnectionInfo>("agent_connection") : null,
      storagePrefix: "markdown-annotator",
      sessionKey: path,
      cwd: () => (isExample(path) ? homeDir() : path.replace(/[/\\][^/\\]*$/, "")),
      intro: () => sessionNote(path),
    },
    // 세션은 문서를 따라간다. 이 창에서 다른 문서를 열면 새로 시작한다.
    generationOf(path),
  );

const generations = new Map<string, number>();
function generationOf(path: string) {
  if (!generations.has(path)) generations.set(path, generations.size);
  return generations.get(path)!;
}
