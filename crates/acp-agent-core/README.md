# acp-agent-core

Runs coding agents that speak the [Agent Client Protocol](https://agentclientprotocol.com): starts the agent process, keeps its session, streams messages, tool calls and usage, and relays permission requests. The Agentic Workbench server is built on it.

`domain` and `ports` are free of I/O, `application` holds the use cases and `infrastructure` the ACP and process adapters. An app that only needs a chat should connect to the server with `workbench-desktop-client` instead of embedding this crate.
