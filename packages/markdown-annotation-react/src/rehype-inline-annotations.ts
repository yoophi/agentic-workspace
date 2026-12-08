import { segmentTextByAnnotations } from "./segment-text";
import type { MarkdownViewerInlineAnnotation } from "./types";

/** 이 플러그인이 건드리는 만큼만 적은 hast 노드 모양. */
type HastNode = {
  type: string;
  value?: string;
  tagName?: string;
  properties?: Record<string, unknown>;
  children?: HastNode[];
};

/**
 * 겹치는 annotation 중 먼저 시작한 것만 남긴다(segmentTextByAnnotations와 같은 정책).
 * 블록 전체 텍스트 기준으로 먼저 정해야, 뒤쪽 text node에서 건너뛴 annotation의
 * 꼬리가 되살아나지 않는다.
 */
function resolveNonOverlapping(annotations: MarkdownViewerInlineAnnotation[]) {
  const accepted: MarkdownViewerInlineAnnotation[] = [];
  let cursor = 0;

  [...annotations]
    .filter((annotation) => annotation.endOffset > annotation.startOffset)
    .sort((a, b) => a.startOffset - b.startOffset)
    .forEach((annotation) => {
      const startOffset = Math.max(0, annotation.startOffset);
      if (startOffset < cursor || annotation.endOffset <= startOffset) {
        return;
      }
      accepted.push({ ...annotation, startOffset });
      cursor = annotation.endOffset;
    });

  return accepted;
}

/**
 * 렌더 결과(hast)의 text node에 `<mark data-annotation-id>`를 끼워 넣는 rehype 플러그인.
 *
 * offset 기준은 블록 안 text node를 문서 순서로 이어 붙인 **렌더 텍스트**이며,
 * getSelectionAnchors가 `Range.toString()`으로 세는 기준과 같다. 마크다운 소스 문자열을
 * 자르지 않으므로 굵게·링크·인라인 코드 같은 서식이 그대로 남는다. annotation이 여러
 * 요소에 걸치면 요소마다 `<mark>` 조각이 하나씩 생긴다.
 */
export function rehypeInlineAnnotations(annotations: MarkdownViewerInlineAnnotation[]) {
  const ranges = resolveNonOverlapping(annotations);

  return () => (tree: HastNode) => {
    let cursor = 0;

    const visit = (node: HastNode) => {
      if (!node.children) {
        return;
      }

      node.children = node.children.flatMap((child): HastNode[] => {
        if (child.type !== "text" || child.value === undefined) {
          visit(child);
          return [child];
        }

        const nodeStart = cursor;
        const nodeEnd = nodeStart + child.value.length;
        cursor = nodeEnd;

        const local = ranges
          .filter((range) => range.startOffset < nodeEnd && range.endOffset > nodeStart)
          .map((range) => ({
            ...range,
            startOffset: range.startOffset - nodeStart,
            endOffset: range.endOffset - nodeStart,
          }));
        if (local.length === 0) {
          return [child];
        }

        return segmentTextByAnnotations(child.value, local).map((segment) =>
          segment.kind === "text"
            ? { type: "text", value: segment.text }
            : {
                type: "element",
                tagName: "mark",
                properties: { dataAnnotationId: segment.annotation.id },
                children: [{ type: "text", value: segment.text }],
              },
        );
      });
    };

    visit(tree);
  };
}
