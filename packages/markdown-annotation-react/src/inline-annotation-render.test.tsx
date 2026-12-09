import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { parseMarkdownToBlocks } from "@yoophi/markdown-annotation-core";

import { MarkdownViewer } from "./MarkdownViewer";
import type {
  MarkdownViewerComponents,
  MarkdownViewerInlineAnnotation,
  ViewerButtonProps,
  ViewerTooltipProps,
} from "./types";

const components: MarkdownViewerComponents = {
  Button: ({ children, ...props }: ViewerButtonProps) => <button {...props}>{children}</button>,
  Tooltip: ({ children }: ViewerTooltipProps) => children as ReactElement,
};

/** 렌더 텍스트 offset 기준 inline annotation을 첫 블록에 걸어 렌더한 HTML을 돌려준다. */
function renderAnnotated(
  markdown: string,
  annotations: Array<Partial<MarkdownViewerInlineAnnotation> & { startOffset: number; endOffset: number }>,
) {
  const blocks = parseMarkdownToBlocks(markdown);
  return renderToStaticMarkup(
    <MarkdownViewer
      blocks={blocks}
      components={components}
      inlineAnnotationsByBlock={
        new Map([
          [
            blocks[0].id,
            annotations.map((annotation, index) => ({
              id: `annotation-${index}`,
              comment: "메모",
              type: "note" as const,
              ...annotation,
            })),
          ],
        ])
      }
    />,
  );
}

/** 이 패키지 테스트는 DOM 환경 없이 돌므로 HTML 문자열에서 직접 읽는다. */
function markedText(html: string, annotationId = "annotation-0") {
  const pattern = new RegExp(`<mark[^>]*data-annotation-id="${annotationId}"[^>]*>([^<]*)`, "g");
  return Array.from(html.matchAll(pattern)).map((match) => match[1]);
}

function blockText(html: string) {
  const content = html.slice(html.indexOf("data-block-content"));
  return content.slice(content.indexOf(">") + 1).replace(/<[^>]+>/g, "");
}

describe("inline annotation rendering (render-text offsets)", () => {
  it("highlights the selected rendered text after a bold run and keeps the formatting", () => {
    // 렌더 텍스트 "굵게 다음"에서 "다음"은 [3,5). 소스 문자열 기준으로 자르면 어긋난다.
    const html = renderAnnotated("**굵게** 다음", [{ startOffset: 3, endOffset: 5 }]);

    expect(markedText(html)).toEqual(["다음"]);
    expect(html).toContain("<strong>굵게</strong>");
    expect(blockText(html)).toBe("굵게 다음");
  });

  it("marks text inside a bold run without leaking markdown syntax", () => {
    const html = renderAnnotated("Hello **bold** world", [{ startOffset: 6, endOffset: 10 }]);

    expect(markedText(html)).toEqual(["bold"]);
    expect(html).toMatch(/<strong><mark[^>]*>bold/);
    expect(blockText(html)).toBe("Hello bold world");
  });

  it("splits one annotation across link, plain text and inline code while keeping each element", () => {
    // 렌더 텍스트: "See docs and code now" → "docs and co" = [4,15)
    const html = renderAnnotated("See [docs](./a.md) and `code` now", [
      { startOffset: 4, endOffset: 15 },
    ]);

    expect(markedText(html)).toEqual(["docs", " and ", "co"]);
    expect(html).toMatch(/<a href="\.\/a\.md"><mark[^>]*>docs/);
    expect(html).toMatch(/<code><mark[^>]*>co.*?<\/mark>de<\/code>/);
    expect(blockText(html)).toBe("See docs and code now");
  });

  it("applies delete styling to the selected rendered text only", () => {
    const html = renderAnnotated("앞 *기울임* 뒤", [
      { startOffset: 2, endOffset: 5, type: "delete" },
    ]);

    expect(markedText(html)).toEqual(["기울임"]);
    expect(html).toMatch(/<em><mark class="[^"]*line-through[^"]*"[^>]*>기울임/);
    expect(blockText(html)).toBe("앞 기울임 뒤");
  });

  it("keeps the overlap policy: the earlier annotation wins and the overlapping one is skipped", () => {
    const html = renderAnnotated("one **two** three", [
      { startOffset: 0, endOffset: 6 },
      { startOffset: 4, endOffset: 10 },
    ]);

    expect(markedText(html, "annotation-0")).toEqual(["one ", "tw"]);
    expect(markedText(html, "annotation-1")).toEqual([]);
  });

  it("highlights inside heading and list item content", () => {
    const heading = renderAnnotated("# 제목 `코드`", [{ startOffset: 3, endOffset: 5 }]);
    expect(markedText(heading)).toEqual(["코드"]);
    expect(heading).toMatch(/<code><mark[^>]*>코드/);

    const listItem = renderAnnotated("- 항목 **강조** 끝", [{ startOffset: 3, endOffset: 5 }]);
    expect(markedText(listItem)).toEqual(["강조"]);
    expect(listItem).toMatch(/<strong><mark[^>]*>강조/);
  });
});
