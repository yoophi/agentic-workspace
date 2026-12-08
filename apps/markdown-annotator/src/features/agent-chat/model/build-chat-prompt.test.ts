import { describe, expect, it } from "vitest";
import { parseMarkdownToBlocks } from "@yoophi/markdown-annotation-core";
import type { AnnotationDraft } from "@/entities/annotation";
import { ANNOTATION_PROMPT_HEADING, buildChatPrompt } from "./build-chat-prompt";

const blocks = parseMarkdownToBlocks("Buy onions\n\nKeep receipt");
const annotation: AnnotationDraft = {
  id: "a1",
  fileName: "shopping.md",
  anchor: { blockId: blocks[0].id, startOffset: 4, endOffset: 10, selectedText: "onions", startLine: 1, endLine: 1 },
  selectedText: "onions",
  comment: "shallots",
  type: "change-request",
  createdAt: "2026-12-08T00:00:00.000Z",
};
const base = { blocks, fileName: "shopping.md", filePath: "/tmp/shopping.md" };

describe("buildChatPrompt", () => {
  it("sends the typed text as is when nothing is attached", () => {
    expect(buildChatPrompt({ ...base, text: "  요약해줘  ", annotations: [] })).toBe("요약해줘");
  });

  it("puts attached annotations and the typed text into one prompt", () => {
    const prompt = buildChatPrompt({ ...base, text: "수정 요청만 반영해줘", annotations: [annotation] });

    expect(prompt.startsWith(ANNOTATION_PROMPT_HEADING)).toBe(true);
    expect(prompt).toContain("File: /tmp/shopping.md");
    expect(prompt).toContain("[change-request]");
    expect(prompt).toContain("shallots");
    expect(prompt).toContain("수정 요청만 반영해줘");
  });

  it("sends annotations alone as a document edit request", () => {
    const prompt = buildChatPrompt({ ...base, text: "", annotations: [annotation] });

    expect(prompt).toContain("[change-request]");
    expect(prompt).not.toContain("사용자 지침");
  });
});
