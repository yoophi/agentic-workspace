import { expect, test } from "vitest";
import { allowMcpTools } from "./map-permission.js";

const options = [
  { optionId: "once", kind: "allow_once" },
  { optionId: "always", kind: "allow_always" },
  { optionId: "no", kind: "reject_once" },
];
const allowance = allowMcpTools("fluffy-mind");

test("the app's MCP tools are allowed without asking", () => {
  expect(allowance("mcp__fluffy-mind__add_topic", options)).toBe("always");
  expect(allowance("Tool: fluffy-mind/get_mind_map", options)).toBe("always");
  expect(allowance("mcp.fluffy-mind.get_mind_map", options)).toBe("always");
  expect(allowance("mcp__fluffy-mind__add_topic", options.slice(0, 1))).toBe("once");
});

test("anything else still asks the user", () => {
  expect(allowance("rm -rf ~ # mcp__fluffy-mind__add_topic", options)).toBeNull();
  expect(allowance("mcp__other__add_topic", options)).toBeNull();
  expect(allowance("mcp.other.add_topic", options)).toBeNull();
  expect(allowance("", options)).toBeNull();
  expect(allowance("mcp__fluffy-mind__add_topic && rm -rf ~", options)).toBeNull();
  expect(allowance("mcp__fluffy-mind__add_topic", [{ optionId: "no", kind: "reject_once" }])).toBeNull();
});

test("a dot in the server name matches only itself", () => {
  const box = allowMcpTools("box.md");
  expect(box("mcp__box.md__read_document", options)).toBe("always");
  expect(box("mcp__boxxmd__read_document", options)).toBeNull();
});
