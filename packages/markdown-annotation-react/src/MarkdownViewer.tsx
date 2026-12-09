import { Fragment, type ElementType, type MouseEvent, type ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Circle, CircleCheck, MessageSquare, Pencil, StickyNote, Trash2, X, Zap } from "lucide-react";
import type { MarkdownBlock } from "@yoophi/markdown-annotation-core/types";
import { transformWikilinks } from "@yoophi/markdown-annotation-core";
import { cn } from "./cn";
import { MermaidExpandedView } from "./MermaidExpandedView";
import { MarkdownList } from "./markdown-components";
import { rehypeInlineAnnotations } from "./rehype-inline-annotations";
import { segmentTextByAnnotations } from "./segment-text";
import type {
  MarkdownViewerBlockNote,
  MarkdownViewerBlockQuickPromptAction,
  MarkdownViewerComponents,
  MarkdownViewerInlineAnnotation,
} from "./types";

export type MarkdownViewerProps = {
  blocks: MarkdownBlock[];
  components: MarkdownViewerComponents;
  annotatedBlockIds?: Set<string>;
  deletedBlockIds?: Set<string>;
  inlineAnnotationsByBlock?: ReadonlyMap<string, MarkdownViewerInlineAnnotation[]>;
  noteAnnotationsByBlock?: ReadonlyMap<string, MarkdownViewerBlockNote[]>;
  onCancelInlineAnnotation?: (annotationId: string) => void;
  onEditInlineAnnotation?: (annotationId: string) => void;
  onRequestBlockComment?: (block: MarkdownBlock) => void;
  onRequestBlockDelete?: (block: MarkdownBlock) => void;
  onLinkActivate?: (href: string) => void;
  blockQuickPromptAction?: MarkdownViewerBlockQuickPromptAction;
};

const deleteAnnotationClassName =
  "text-destructive line-through decoration-destructive decoration-2 [&_*]:text-destructive";

function InlineAnnotationMark({
  annotation,
  children,
  components,
  onCancelInlineAnnotation,
  onEditInlineAnnotation,
}: {
  annotation: MarkdownViewerInlineAnnotation;
  children: ReactNode;
  components: MarkdownViewerComponents;
  onCancelInlineAnnotation?: (annotationId: string) => void;
  onEditInlineAnnotation?: (annotationId: string) => void;
}) {
  const { Button, Tooltip } = components;
  const isDelete = annotation.type === "delete";
  const isNote = annotation.type === "note";
  const handleActionMouseDown = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
  };
  const mark = (
    <mark
      className={cn(
        "group/inline-annotation relative inline-block px-0.5",
        isDelete && cn("bg-transparent", deleteAnnotationClassName),
        isNote &&
          "relative bg-yellow-200 text-foreground after:absolute after:right-0 after:top-0 after:size-0 after:border-l-[7px] after:border-t-[7px] after:border-l-transparent after:border-t-yellow-600",
      )}
      data-annotation-id={annotation.id}
    >
      {children}
      <span
        className="absolute -right-3 top-0 z-10 hidden translate-x-full -translate-y-1/2 items-center gap-1 rounded-lg border bg-popover p-1 shadow-sm before:absolute before:-left-3 before:top-0 before:h-full before:w-3 before:content-[''] group-hover/inline-annotation:inline-flex group-focus-within/inline-annotation:inline-flex"
        onMouseDown={handleActionMouseDown}
        onMouseUp={(event) => event.stopPropagation()}
        onClick={(event) => event.stopPropagation()}
      >
        {isNote ? (
          <Button
            aria-label="Edit note annotation"
            size="icon-xs"
            type="button"
            variant="ghost"
            onClick={() => onEditInlineAnnotation?.(annotation.id)}
          >
            <Pencil aria-hidden="true" />
          </Button>
        ) : null}
        <Button
          aria-label={isDelete ? "Cancel delete annotation" : "Delete note annotation"}
          size="icon-xs"
          type="button"
          variant={isDelete ? "destructive" : "ghost"}
          onClick={() => onCancelInlineAnnotation?.(annotation.id)}
        >
          {isDelete ? <X aria-hidden="true" /> : <Trash2 aria-hidden="true" />}
        </Button>
      </span>
    </mark>
  );

  if (isDelete) {
    return mark;
  }

  return (
    <Tooltip content={<p>{annotation.comment}</p>}>
      {mark}
    </Tooltip>
  );
}

function AnnotatedText({
  annotations,
  children,
  components,
  onCancelInlineAnnotation,
  onEditInlineAnnotation,
}: {
  annotations: MarkdownViewerInlineAnnotation[];
  children: string;
  components: MarkdownViewerComponents;
  onCancelInlineAnnotation?: (annotationId: string) => void;
  onEditInlineAnnotation?: (annotationId: string) => void;
}) {
  const segments = segmentTextByAnnotations(children, annotations);

  return (
    <>
      {segments.map((segment, index) =>
        segment.kind === "text" ? (
          // eslint-disable-next-line react/no-array-index-key
          <span key={`text-${index}`}>{segment.text}</span>
        ) : (
          <InlineAnnotationMark
            annotation={segment.annotation}
            components={components}
            key={segment.annotation.id}
            onCancelInlineAnnotation={onCancelInlineAnnotation}
            onEditInlineAnnotation={onEditInlineAnnotation}
          >
            {segment.text}
          </InlineAnnotationMark>
        ),
      )}
    </>
  );
}

function InlineMarkdown({
  annotations = [],
  children,
  components,
  onCancelInlineAnnotation,
  onEditInlineAnnotation,
  onLinkActivate,
}: {
  annotations?: MarkdownViewerInlineAnnotation[];
  children: string;
  components: MarkdownViewerComponents;
  onCancelInlineAnnotation?: (annotationId: string) => void;
  onEditInlineAnnotation?: (annotationId: string) => void;
  onLinkActivate?: (href: string) => void;
}) {
  // 주석이 있어도 같은 ReactMarkdown 경로로 그린다. 하이라이트는 렌더 결과(hast)의
  // text node에 끼워 넣으므로 서식이 남고 offset이 선택 기준(렌더 텍스트)과 맞는다.
  const annotationsById = new Map(annotations.map((annotation) => [annotation.id, annotation]));

  return (
    <ReactMarkdown
      components={{
        mark: ({ children: markChildren, ...props }) => {
          const annotation = annotationsById.get(
            String((props as Record<string, unknown>)["data-annotation-id"] ?? ""),
          );
          if (!annotation) {
            return <mark>{markChildren}</mark>;
          }
          return (
            <InlineAnnotationMark
              annotation={annotation}
              components={components}
              onCancelInlineAnnotation={onCancelInlineAnnotation}
              onEditInlineAnnotation={onEditInlineAnnotation}
            >
              {markChildren}
            </InlineAnnotationMark>
          );
        },
        a: ({ children: linkChildren, href }) => (
          <a
            href={href}
            onClick={(event) => {
              if (href?.startsWith("./") && onLinkActivate) {
                event.preventDefault();
                onLinkActivate(href);
              }
            }}
          >
            {linkChildren}
          </a>
        ),
        p: ({ children: inlineChildren }) => <>{inlineChildren}</>,
      }}
      rehypePlugins={annotations.length > 0 ? [rehypeInlineAnnotations(annotations)] : undefined}
      remarkPlugins={[remarkGfm]}
    >
      {transformWikilinks(children)}
    </ReactMarkdown>
  );
}

function BlockShell({
  block,
  annotated,
  deleted,
  notes,
  children,
  components,
  as: Shell = "div",
  onRequestBlockComment,
  onRequestBlockDelete,
  blockQuickPromptAction,
}: {
  block: MarkdownBlock;
  annotated: boolean;
  deleted: boolean;
  notes: MarkdownViewerBlockNote[];
  children: ReactNode;
  components: MarkdownViewerComponents;
  as?: ElementType;
  onRequestBlockComment?: (block: MarkdownBlock) => void;
  onRequestBlockDelete?: (block: MarkdownBlock) => void;
  blockQuickPromptAction?: MarkdownViewerBlockQuickPromptAction;
}) {
  const { Button, Tooltip } = components;
  const hasNotes = notes.length > 0;

  const handleToolbarMouseDown = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
  };

  const handleToolbarInteraction = (event: MouseEvent) => {
    event.stopPropagation();
  };

  return (
    <Shell
      className={cn(
        "group/markdown-block relative border-r-4 border-transparent bg-transparent pr-12 transition-colors",
        "hover:border-border",
      )}
      data-annotated={annotated || undefined}
      data-block-id={block.id}
      data-block-type={block.type}
      data-start-line={block.startLine}
      data-end-line={block.endLine}
      data-source-start={block.sourceRange?.startOffset}
      data-source-end={block.sourceRange?.endOffset}
    >
      {hasNotes ? (
        <div
          className="absolute right-2 top-0 z-20"
          onMouseDown={handleToolbarMouseDown}
          onMouseUp={handleToolbarInteraction}
          onClick={handleToolbarInteraction}
        >
          <Tooltip
            align="end"
            content={
              <div className="flex flex-col gap-2">
                {notes.map((note) => (
                  <p key={note.id}>{note.comment}</p>
                ))}
              </div>
            }
          >
            <Button
              aria-label="Show note annotations"
              className="relative"
              size="icon-sm"
              type="button"
              variant="secondary"
            >
              <StickyNote aria-hidden="true" />
              {notes.length > 1 ? (
                <span className="absolute -right-1 -top-1 flex size-4 items-center justify-center rounded-full bg-primary text-[0.625rem] font-medium text-primary-foreground">
                  {notes.length}
                </span>
              ) : null}
            </Button>
          </Tooltip>
        </div>
      ) : null}

      <div
        className={cn(
          "absolute right-2 top-0 z-30 hidden items-center gap-1 rounded-lg border bg-popover p-1 shadow-sm",
          "group-hover/markdown-block:flex group-focus-within/markdown-block:flex",
          hasNotes && "right-11",
        )}
        onMouseDown={handleToolbarMouseDown}
        onMouseUp={handleToolbarInteraction}
        onClick={handleToolbarInteraction}
      >
        {blockQuickPromptAction ? (
          <Tooltip
            content={
              blockQuickPromptAction.disabled
                ? blockQuickPromptAction.disabledReason ?? blockQuickPromptAction.tooltip ?? "Quick prompt unavailable"
                : blockQuickPromptAction.tooltip ?? "Quick prompt"
            }
          >
            <Button
              aria-label={blockQuickPromptAction.accessibleName ?? "Create quick prompt from block"}
              disabled={blockQuickPromptAction.disabled}
              size="icon-sm"
              type="button"
              variant="ghost"
              onClick={() => blockQuickPromptAction.onRequest(block)}
            >
              <Zap aria-hidden="true" />
            </Button>
          </Tooltip>
        ) : null}
        <Tooltip content={deleted ? "Cancel delete" : "Delete block"}>
          <Button
            aria-label="Delete block"
            aria-pressed={deleted}
            size="icon-sm"
            type="button"
            variant={deleted ? "destructive" : "ghost"}
            onClick={() => onRequestBlockDelete?.(block)}
          >
            <Trash2 aria-hidden="true" />
          </Button>
        </Tooltip>
        <Tooltip content="Comment on block">
          <Button
            aria-label="Comment on block"
            size="icon-sm"
            type="button"
            variant="ghost"
            onClick={() => onRequestBlockComment?.(block)}
          >
            <MessageSquare aria-hidden="true" />
          </Button>
        </Tooltip>
      </div>
      <div className={cn("relative z-0", deleted && deleteAnnotationClassName)}>{children}</div>
    </Shell>
  );
}

function MarkdownBlockRenderer({
  block,
  annotated,
  deleted,
  inlineAnnotations,
  notes,
  components,
  onCancelInlineAnnotation,
  onEditInlineAnnotation,
  onRequestBlockComment,
  onRequestBlockDelete,
  onLinkActivate,
  nestedList,
  orderedNumber,
  blockQuickPromptAction,
}: {
  block: MarkdownBlock;
  annotated: boolean;
  deleted: boolean;
  inlineAnnotations: MarkdownViewerInlineAnnotation[];
  notes: MarkdownViewerBlockNote[];
  components: MarkdownViewerComponents;
  onCancelInlineAnnotation?: (annotationId: string) => void;
  onEditInlineAnnotation?: (annotationId: string) => void;
  onRequestBlockComment?: (block: MarkdownBlock) => void;
  onRequestBlockDelete?: (block: MarkdownBlock) => void;
  onLinkActivate?: (href: string) => void;
  nestedList?: ReactNode;
  orderedNumber?: number;
  blockQuickPromptAction?: MarkdownViewerBlockQuickPromptAction;
}) {
  const shellProps = {
    annotated,
    block,
    components,
    deleted,
    notes,
    blockQuickPromptAction,
    onRequestBlockComment,
    onRequestBlockDelete,
  };

  const inline = (
    <InlineMarkdown
      annotations={inlineAnnotations}
      components={components}
      onCancelInlineAnnotation={onCancelInlineAnnotation}
      onEditInlineAnnotation={onEditInlineAnnotation}
      onLinkActivate={onLinkActivate}
    >
      {block.content}
    </InlineMarkdown>
  );

  switch (block.type) {
    case "heading": {
      const Tag = `h${block.level ?? 1}` as ElementType;
      return (
        <BlockShell {...shellProps}>
          <Tag data-block-content>{inline}</Tag>
        </BlockShell>
      );
    }

    case "blockquote":
      return (
        <BlockShell {...shellProps}>
          <blockquote data-block-content>{inline}</blockquote>
        </BlockShell>
      );

    case "list-item":
      if (block.checked !== undefined) {
        const TaskIcon = block.checked ? CircleCheck : Circle;
        return (
          <BlockShell {...shellProps} as="li">
            <div
              className={cn(
                "flex min-w-0 items-start gap-3 rounded-md border px-3 py-2",
                block.checked
                  ? "border-border/60 bg-muted/50"
                  : "border-primary/30 bg-primary/5",
              )}
              data-task-checked={block.checked}
              data-task-list-item
              style={{ marginLeft: `${(block.level ?? 0) * 1.25}rem` }}
            >
              <TaskIcon
                aria-hidden="true"
                className={cn(
                  "mt-1 size-4 shrink-0",
                  block.checked ? "text-primary" : "text-muted-foreground",
                )}
              />
              <span className="sr-only">{block.checked ? "Completed task: " : "Open task: "}</span>
              <div
                className={cn(
                  "min-w-0 flex-1",
                  block.checked && "text-muted-foreground line-through decoration-1",
                )}
                data-block-content
              >
                {inline}
              </div>
            </div>
            {nestedList}
          </BlockShell>
        );
      }

      return (
        <BlockShell {...shellProps} as="li">
          <div
            className="flex items-start gap-3"
            style={{ marginLeft: `${(block.level ?? 0) * 1.25}rem` }}
          >
            <span className="mt-0.5 shrink-0 whitespace-nowrap text-muted-foreground">
              {block.ordered ? `${orderedNumber ?? block.orderedStart ?? 1}.` : "-"}
            </span>
            <div
              className={cn(block.checked && "text-muted-foreground line-through")}
              data-block-content
            >
              {inline}
            </div>
          </div>
          {nestedList}
        </BlockShell>
      );

    case "code":
      if (block.mermaid) {
        return (
          <BlockShell {...shellProps}>
            <MermaidExpandedView blockId={block.id} components={components} source={block.content} />
          </BlockShell>
        );
      }

      return (
        <BlockShell {...shellProps}>
          <pre>
            <code data-block-content>
              <AnnotatedText
                annotations={inlineAnnotations}
                components={components}
                onCancelInlineAnnotation={onCancelInlineAnnotation}
                onEditInlineAnnotation={onEditInlineAnnotation}
              >
                {block.content}
              </AnnotatedText>
            </code>
          </pre>
        </BlockShell>
      );

    case "table":
      return (
        <BlockShell {...shellProps}>
          <div data-block-content>
            <ReactMarkdown remarkPlugins={[remarkGfm]}>{transformWikilinks(block.content)}</ReactMarkdown>
          </div>
        </BlockShell>
      );

    case "hr":
      return (
        <BlockShell {...shellProps}>
          <hr />
        </BlockShell>
      );

    case "paragraph":
    default:
      return (
        <BlockShell {...shellProps}>
          <p data-block-content>{inline}</p>
        </BlockShell>
      );
  }
}

function TaskSummary({ completed, open }: { completed: number; open: number }) {
  return (
    <aside
      aria-label="Task summary"
      className="my-4 flex flex-wrap items-center gap-2 rounded-md border bg-muted/30 px-3 py-2 text-sm"
      data-task-summary
    >
      <span className="flex items-center gap-1.5 text-muted-foreground" data-task-summary-completed>
        <CircleCheck aria-hidden="true" className="size-4 text-primary" />
        <span>Completed</span>
        <strong className="font-semibold text-foreground">{completed}</strong>
      </span>
      <span aria-hidden="true" className="text-border">
        /
      </span>
      <span className="flex items-center gap-1.5 text-muted-foreground" data-task-summary-open>
        <Circle aria-hidden="true" className="size-4" />
        <span>Open</span>
        <strong className="font-semibold text-foreground">{open}</strong>
      </span>
    </aside>
  );
}

type TaskCounts = { completed: number; open: number };

function countTasksByH1Chapter(blocks: MarkdownBlock[]) {
  const countsByHeadingIndex = new Map<number, TaskCounts>();
  let chapterHeadingIndex = -1;

  blocks.forEach((block, index) => {
    if (block.type === "heading" && (block.level ?? 1) === 1) {
      chapterHeadingIndex = index;
      return;
    }
    if (block.checked === undefined) {
      return;
    }

    const counts = countsByHeadingIndex.get(chapterHeadingIndex) ?? { completed: 0, open: 0 };
    if (block.checked) {
      counts.completed += 1;
    } else {
      counts.open += 1;
    }
    countsByHeadingIndex.set(chapterHeadingIndex, counts);
  });

  return countsByHeadingIndex;
}

export function MarkdownViewer({
  blocks,
  components,
  annotatedBlockIds = new Set(),
  deletedBlockIds = new Set(),
  inlineAnnotationsByBlock = new Map(),
  noteAnnotationsByBlock = new Map(),
  onCancelInlineAnnotation,
  onEditInlineAnnotation,
  onRequestBlockComment,
  onRequestBlockDelete,
  onLinkActivate,
  blockQuickPromptAction,
}: MarkdownViewerProps) {
  const taskCountsByH1Chapter = countTasksByH1Chapter(blocks);
  const preambleTaskCounts = taskCountsByH1Chapter.get(-1);
  const blocksByParent = new Map<string | undefined, MarkdownBlock[]>();
  blocks.filter((block) => block.type === "list-item").forEach((block) => {
    const siblings = blocksByParent.get(block.parentId) ?? [];
    siblings.push(block);
    blocksByParent.set(block.parentId, siblings);
  });

  const renderBlock = (block: MarkdownBlock, nestedList?: ReactNode, orderedNumber?: number) => (
    <MarkdownBlockRenderer
      annotated={annotatedBlockIds.has(block.id)}
      block={block}
      components={components}
      deleted={deletedBlockIds.has(block.id)}
      inlineAnnotations={inlineAnnotationsByBlock.get(block.id) ?? []}
      nestedList={nestedList}
      notes={noteAnnotationsByBlock.get(block.id) ?? []}
      onCancelInlineAnnotation={onCancelInlineAnnotation}
      onEditInlineAnnotation={onEditInlineAnnotation}
      onRequestBlockComment={onRequestBlockComment}
      onRequestBlockDelete={onRequestBlockDelete}
      onLinkActivate={onLinkActivate}
      blockQuickPromptAction={blockQuickPromptAction}
      orderedNumber={orderedNumber}
    />
  );

  const renderItems = (items: MarkdownBlock[]): ReactNode => {
    if (items.length === 0) return null;
    const groups = items.reduce<MarkdownBlock[][]>((result, item) => {
      const current = result[result.length - 1];
      if (!current || current[0].ordered !== item.ordered) {
        result.push([item]);
      } else {
        current.push(item);
      }
      return result;
    }, []);

    return groups.map((itemsInList) => (
      <MarkdownList
        key={itemsInList[0].id}
        ordered={itemsInList[0].ordered}
        start={itemsInList[0].orderedStart}
      >
        {itemsInList.map((item, indexInList) => (
          <Fragment key={item.id}>
            {renderBlock(
              item,
              renderList(item.id),
              item.ordered ? (itemsInList[0].orderedStart ?? 1) + indexInList : undefined,
            )}
          </Fragment>
        ))}
      </MarkdownList>
    ));
  };

  const renderList = (parentId?: string): ReactNode =>
    renderItems(blocksByParent.get(parentId) ?? []);

  // 최상위 목록 런: 문서 순서에서 최상위 list-item이 이어지는 최대 구간.
  // 경계는 비-list-item 블록만이며, 중첩 list-item은 런을 시작하지도 끊지도 않는다.
  const topLevelRunByFirstId = new Map<string, MarkdownBlock[]>();
  let currentRun: MarkdownBlock[] | null = null;
  for (const block of blocks) {
    if (block.type === "list-item") {
      if (block.parentId === undefined) {
        if (currentRun) {
          currentRun.push(block);
        } else {
          currentRun = [block];
          topLevelRunByFirstId.set(block.id, currentRun);
        }
      }
    } else {
      currentRun = null;
    }
  }

  return (
    <article className="markdown-viewer max-w-none">
      {blocks.map((block, index) => (
        <Fragment key={block.id}>
          {index === 0 && preambleTaskCounts ? (
            <TaskSummary
              completed={preambleTaskCounts.completed}
              open={preambleTaskCounts.open}
            />
          ) : null}
          {block.type === "list-item"
            ? topLevelRunByFirstId.has(block.id)
              ? renderItems(topLevelRunByFirstId.get(block.id) ?? [])
              : null
            : renderBlock(block)}
          {taskCountsByH1Chapter.has(index) ? (
            <TaskSummary
              completed={taskCountsByH1Chapter.get(index)?.completed ?? 0}
              open={taskCountsByH1Chapter.get(index)?.open ?? 0}
            />
          ) : null}
        </Fragment>
      ))}
    </article>
  );
}
