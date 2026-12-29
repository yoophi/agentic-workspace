# @yoophi/workbench-agent-chat

Agent chat for a desktop app: a React hook that keeps one ACP agent session per document, and the chat UI built on it.

```tsx
import { useAgent, useGeneration } from "@yoophi/workbench-agent-chat";
import { AgentBar, AgentChat, useMentions } from "@yoophi/workbench-agent-chat/ui";

const intro = /^\[my-app\][^\n]*\n\n/;

function DocumentChat({ path, selected }) {
  const agent = useAgent({
    connection: () => invoke("agent_connection"),     // null in a plain browser
    sessionKey: path,                                 // reopening the document continues its conversation
    cwd: () => folderOf(path),
    storagePrefix: "my-app",                          // prefix of the localStorage keys; do not change it later
    mcp: { name: "my-app", url: () => invoke("mcp_url") },
    intro: () => "[my-app] This conversation is about the open document.\n\n",
  }, useGeneration(path));
  const { mentions, detach } = useMentions(selected);
  return <>
    <AgentChat agent={agent} intro={intro} mentions={mentions} detach={detach}
      answer={text => <Markdown text={text} />} placeholder="Ask about this document" />
    <AgentBar agent={agent} />
  </>;
}
```

- `.` holds the hook and pure helpers (`threadRows`, `toolCalls`, `readMessage`, `agentState`). Use these alone to draw your own UI.
- `./ui` holds components without styles. Style the `agent-*` class names; the components bring no CSS. Labels are in Korean.
- The tools of the server passed as `mcp` are allowed without asking. Pass only your own app's server.
- `answer` renders model output. Use a renderer that does not run raw HTML, and open links outside the webview.

The agents run in the Agentic Workbench server, which must be installed or built separately. On the Rust side, connect with the `workbench-desktop-client` crate.
