# @yoophi/workbench-agent-client

ACP agent sessions without a UI framework: create or resume a session, send prompts, answer permission requests and subscribe to one snapshot of the conversation. It talks to a local Agentic Workbench server, which runs the agents.

```ts
import { createAgentChatClient } from "@yoophi/workbench-agent-client";

const client = createAgentChatClient({ workspace: "/path/to/project", connectionProvider });
client.subscribe(snapshot => render(snapshot.sessions));
await client.connect();
```

`connectionProvider` returns the server address and a short-lived window token. In a desktop app the Rust crate `workbench-desktop-client` issues it.
