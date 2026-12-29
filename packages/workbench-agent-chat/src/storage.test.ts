import { expect, test } from "vitest";
import { bindDocumentSession, documentSession } from "./document-session.js";
import { loadSelection, saveSelection } from "./selection.js";

function memory(initial: Record<string, string> = {}) {
  const values = new Map(Object.entries(initial));
  return { getItem: (key: string) => values.get(key) ?? null, setItem: (key: string, value: string) => void values.set(key, value) };
}

test("a document's session is found again, per app", () => {
  const store = memory();
  bindDocumentSession("fluffy-mind", "/a.yaml", { agent: "claude", session: "s-1" }, store);
  bindDocumentSession("fluffy-mind", "/b.yaml", { agent: "codex", session: "s-2" }, store);
  bindDocumentSession("fluffy-mind", "/a.yaml", { agent: "claude", session: "s-3" }, store);
  expect(documentSession("fluffy-mind", "/a.yaml", store)).toEqual({ agent: "claude", session: "s-3" });
  expect(documentSession("fluffy-mind", "/b.yaml", store)).toEqual({ agent: "codex", session: "s-2" });
  expect(documentSession("fluffy-mind", "/c.yaml", store)).toBeNull();
  expect(documentSession("prompt-dag", "/a.yaml", store)).toBeNull();
});

test("damaged stored values read as empty", () => {
  expect(documentSession("app", "/a", memory({ "app.agent-sessions": "[" }))).toBeNull();
  expect(documentSession("app", "/a", memory({ "app.agent-sessions": '{"/a":{"agent":1}}' }))).toBeNull();
  expect(loadSelection("app", memory({ "app.agent-selection": "nope" }))).toEqual({ agent: "", model: "" });
});

test("the picked agent and model are kept under the app's own key", () => {
  const store = memory();
  saveSelection("app", { agent: "claude", model: "opus" }, store);
  expect(loadSelection("app", store)).toEqual({ agent: "claude", model: "opus" });
  expect(loadSelection("other", store)).toEqual({ agent: "", model: "" });
});
