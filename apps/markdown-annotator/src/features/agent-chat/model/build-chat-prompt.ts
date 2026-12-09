import { formatAnnotationsForAgent } from "@yoophi/markdown-annotation-core";
import type { AnnotationDraft } from "@/entities/annotation";
import type { MarkdownBlock } from "@/entities/markdown-block";

/** 첨부된 annotation 묶음이 메시지에서 시작하는 제목. 대화 목록이 이걸로 첨부를 알아본다. */
export const ANNOTATION_PROMPT_HEADING = "# Markdown Annotations";

/**
 * 채팅 입력과 첨부된 annotation을 에이전트에 보낼 메시지 하나로 만든다.
 * annotation이 없으면 입력 그대로, 있으면 입력을 사용자 지침으로 넣은 annotation 프롬프트다.
 */
export function buildChatPrompt({
  text,
  annotations,
  blocks,
  fileName,
  filePath,
}: {
  text: string;
  annotations: AnnotationDraft[];
  blocks: MarkdownBlock[];
  fileName: string;
  filePath: string;
}) {
  const typed = text.trim();
  if (annotations.length === 0) {
    return typed;
  }

  return formatAnnotationsForAgent(fileName, annotations, blocks, {
    filePath,
    goal: typed ? "custom" : "edit-document",
    instruction: typed,
  });
}
