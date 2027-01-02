type Option = { optionId: string; kind: string };

/**
 * For the MCP server an app gave its own sessions: picks the option that allows a permission request for one of
 * that server's tools, or null to ask the user.
 */
export function allowMcpTools(serverName: string) {
  const name = serverName.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  // Claude names an MCP tool `mcp__<server>__<tool>`; Codex shows `Tool: <server>/<tool>` or, through codex-acp,
  // `<server>: <tool>` or `mcp.<server>.<tool>` (the server copies it onto the approval request, which arrives without a title).
  // The whole title must match, so a shell command that merely mentions the server still asks.
  const tool = new RegExp(`^(mcp__${name}__|mcp\\.${name}\\.|(Tool: )?${name}[./]|${name}: )[a-z_]+$`);
  return (title: string, options: readonly Option[]): string | null => {
    if (!tool.test(title)) return null;
    // Once first: `allow_always` may leave a permission behind in the agent's own settings, outside this app.
    const allow = options.find(option => option.kind === "allow_once") ?? options.find(option => option.kind === "allow_always");
    return allow?.optionId ?? null;
  };
}
