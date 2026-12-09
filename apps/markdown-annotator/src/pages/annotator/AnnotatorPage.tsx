import {
  ClipboardCopy,
  FileText,
  FolderOpen,
  PanelLeftClose,
  PanelLeftOpen,
  StickyNote,
  Terminal,
  Trash2,
  Zap,
} from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useMemo, useRef, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { AnnotationAnchor, AnnotationDraft, AnnotationType } from "@/entities/annotation";
import {
  extractTocEntries,
  formatAnnotationsForAgent,
  parseMarkdownToBlocks,
  type TocEntry,
  buildBlockQuickPromptContext,
  buildDocumentQuickPromptContext,
  buildSelectionQuickPromptContext,
  type QuickPromptContext,
} from "@yoophi/markdown-annotation-core";
import {
  checkCliInstalled,
  installCli,
  readMarkdownDocument,
  startMarkdownDocumentWatcher,
  stopMarkdownDocumentWatcher,
} from "@/entities/document/api/documentApi";
import { exampleMarkdownDocuments } from "@/entities/document/model/examples";
import type { MarkdownDocument } from "@/entities/document";
import type { MarkdownBlock } from "@/entities/markdown-block";
import {
  getDocumentPathFromWindowQuery,
  openMarkdownDocumentTab,
} from "@/features/open-document/openMarkdownDocument";
import { resolveWikilinkTarget } from "@/features/open-document/resolveWikilinkTarget";
import { shouldSwapDocument } from "./model/document-reload";
import {
  AnnotationInputDialog,
  MarkdownToc,
  MarkdownViewer,
  buildViewerAnnotationMaps,
  getSelectionAnchors,
  getSelectionRects,
  requiresComment,
  scrollToBlock,
  type SelectionRect,
} from "@yoophi/markdown-annotation-react";
import {
  AUTO_REFRESH_INTERVAL_MS,
  MARKDOWN_DOCUMENT_CHANGED_EVENT,
  findStaleMarkdownDocument,
  type MarkdownDocumentChangedEvent,
  type StaleSelection,
} from "@yoophi/workspace-auto-refresh";
import { annotationDialogComponents } from "@/shared/ui/annotation-dialog-components";
import { markdownViewerComponents } from "@/shared/ui/markdown-viewer-components";
import { AgentChatPanel, buildChatPrompt, useDocumentAgent } from "@/features/agent-chat";
import { standaloneQuickPromptTarget } from "@/features/quick-prompt/model/quick-prompt-target";
import { QuickPromptDialog, type QuickPromptDialogStatus } from "@/features/quick-prompt/ui/QuickPromptDialog";

const WINDOW_HIGHLIGHT_EVENT = "markdown-annotator://window-highlight";

type SelectionToolbarPosition = {
  left: number;
  top: number;
};

function isTauriRuntime() {
  return "__TAURI_INTERNALS__" in window;
}

export function AnnotatorPage() {
  const documentPaneRef = useRef<HTMLDivElement>(null);
  const [selectedExampleId, setSelectedExampleId] = useState(exampleMarkdownDocuments[0]?.id ?? "");
  const [document, setDocument] = useState<MarkdownDocument>(() => {
    const initial = exampleMarkdownDocuments[0];
    return {
      fileName: initial.fileName,
      absolutePath: `examples/markdown-annotator/${initial.fileName}`,
      markdownText: initial.markdownText,
    };
  });
  const latestDocumentRef = useRef(document);
  const [selection, setSelection] = useState("");
  const [selectionAnchor, setSelectionAnchor] = useState<AnnotationAnchor | null>(null);
  const [selectionAnchors, setSelectionAnchors] = useState<AnnotationAnchor[]>([]);
  const [annotationType, setAnnotationType] = useState<AnnotationType>("change-request");
  const [comment, setComment] = useState("");
  const [annotations, setAnnotations] = useState<AnnotationDraft[]>([]);
  const [editingAnnotationId, setEditingAnnotationId] = useState<string | null>(null);
  const [noteDialogOpen, setNoteDialogOpen] = useState(false);
  const [isCliInstalled, setCliInstalled] = useState(false);
  const [isCliInstalling, setCliInstalling] = useState(false);
  const [selectionHighlightRects, setSelectionHighlightRects] = useState<SelectionRect[]>([]);
  const [selectionToolbarPosition, setSelectionToolbarPosition] = useState<SelectionToolbarPosition | null>(null);
  const [status, setStatus] = useState("예제 문서를 선택하거나 로컬 Markdown 파일을 열 수 있습니다.");
  const [isDocumentRefreshing, setDocumentRefreshing] = useState(false);
  const [documentReloadError, setDocumentReloadError] = useState<string | null>(null);
  const [staleDocument, setStaleDocument] = useState<StaleSelection | null>(null);
  const [isTocOpen, setTocOpen] = useState(true);

  latestDocumentRef.current = document;
  const [quickPromptContext, setQuickPromptContext] = useState<QuickPromptContext | null>(null);
  const [quickPromptText, setQuickPromptText] = useState("");
  const [quickPromptStatus, setQuickPromptStatus] = useState<QuickPromptDialogStatus>("editing");
  const [quickPromptError, setQuickPromptError] = useState<string | null>(null);

  const title = document.fileName;
  const isReloadableDocument =
    isTauriRuntime() && !document.absolutePath.startsWith("examples/markdown-annotator/");
  const blocks = useMemo(() => parseMarkdownToBlocks(document.markdownText), [document.markdownText]);
  const tocEntries = useMemo(() => extractTocEntries(blocks), [blocks]);
  const agent = useDocumentAgent(document.absolutePath);
  const exportText = useMemo(
    () =>
      formatAnnotationsForAgent(document.fileName, annotations, blocks, {
        filePath: document.absolutePath,
      }),
    [annotations, blocks, document.absolutePath, document.fileName],
  );
  const { annotatedBlockIds, deletedBlockIds, inlineAnnotationsByBlock, noteAnnotationsByBlock } =
    useMemo(() => buildViewerAnnotationMaps(annotations, blocks), [annotations, blocks]);
  const visibleAnnotations = useMemo(() => {
    const seen = new Set<string>();

    return annotations.filter((annotation) => {
      const key = annotation.groupId ?? annotation.id;
      if (seen.has(key)) {
        return false;
      }

      seen.add(key);
      return true;
    });
  }, [annotations]);

  function resetSelectionState() {
    setSelection("");
    setSelectionAnchor(null);
    setSelectionAnchors([]);
    setSelectionHighlightRects([]);
    setSelectionToolbarPosition(null);
    window.getSelection()?.removeAllRanges();
  }

  function documentRevisionLabel() {
    return `${document.fileName}:${document.markdownText.length}:${blocks.length}`;
  }

  function resetQuickPromptState() {
    setQuickPromptContext(null);
    setQuickPromptText("");
    setQuickPromptStatus("editing");
    setQuickPromptError(null);
  }

  function openQuickPrompt(context: QuickPromptContext, defaultPrompt = "") {
    setQuickPromptContext(context);
    setQuickPromptText(defaultPrompt);
    setQuickPromptStatus("editing");
    setQuickPromptError(null);
  }

  function quickPromptOptions() {
    return {
      sourceLabel: document.fileName,
      documentPath: document.absolutePath,
      documentRevisionLabel: documentRevisionLabel(),
    };
  }

  function loadDocumentIntoWindow(opened: MarkdownDocument, message: string) {
    setSelectedExampleId("");
    setDocument(opened);
    setAnnotations([]);
    setDocumentReloadError(null);
    setStaleDocument(null);
    resetSelectionState();
    setEditingAnnotationId(null);
    setNoteDialogOpen(false);
    setComment("");
    resetQuickPromptState();
    setStatus(message);
  }

  function activeSelectionAnchors() {
    if (selectionAnchors.length > 0) {
      return selectionAnchors;
    }

    return selectionAnchor ? [selectionAnchor] : [];
  }

  function makeAnnotationsFromSelection(type: AnnotationType, annotationComment: string) {
    const anchors = activeSelectionAnchors();
    const groupId = anchors.length > 1 ? crypto.randomUUID() : undefined;
    const createdAt = new Date().toISOString();

    return anchors.map((anchor) => ({
      id: crypto.randomUUID(),
      groupId,
      fileName: document.fileName,
      anchor,
      selectedText: anchor.selectedText ?? selection,
      comment: annotationComment,
      type,
      createdAt,
    }));
  }

  function loadExample(exampleId: string | null) {
    if (!exampleId) {
      return;
    }

    const example = exampleMarkdownDocuments.find((candidate) => candidate.id === exampleId);
    if (!example) {
      return;
    }

    setSelectedExampleId(example.id);
    setDocument({
      fileName: example.fileName,
      absolutePath: `examples/markdown-annotator/${example.fileName}`,
      markdownText: example.markdownText,
    });
    setAnnotations([]);
    setDocumentReloadError(null);
    setStaleDocument(null);
    resetSelectionState();
    setEditingAnnotationId(null);
    setNoteDialogOpen(false);
    setComment("");
    resetQuickPromptState();
    setStatus(`${example.fileName} 예제를 불러왔습니다.`);
  }

  async function handleWikilinkActivate(href: string) {
    try {
      const target = resolveWikilinkTarget(document.absolutePath, href);
      const example = exampleMarkdownDocuments.find(
        (candidate) => candidate.fileName === target.fileName,
      );

      if (document.absolutePath.startsWith("examples/markdown-annotator/")) {
        if (!example) {
          throw new Error(`예제 wikilink 대상을 찾을 수 없습니다: ${target.fileName}`);
        }
        loadExample(example.id);
        return;
      }

      if (!isTauriRuntime()) {
        throw new Error("브라우저에서 연 로컬 문서의 연결 파일은 데스크톱 앱에서 열 수 있습니다.");
      }

      const opened = await readMarkdownDocument(target.path);
      loadDocumentIntoWindow(opened, `${opened.fileName} wikilink 문서를 열었습니다.`);
    } catch (error) {
      setStatus(error instanceof Error ? error.message : "wikilink 문서를 열 수 없습니다.");
    }
  }

  async function handleOpenFileAsTab() {
    try {
      const opened = await openMarkdownDocumentTab();
      if (!opened) {
        return;
      }

      loadDocumentIntoWindow(opened, `${opened.fileName} 파일을 열었습니다.`);
    } catch (error) {
      setStatus(error instanceof Error ? error.message : "파일을 탭으로 열 수 없습니다.");
    }
  }

  async function handleInstallCli() {
    setCliInstalling(true);
    try {
      const status = await installCli();
      setCliInstalled(status.installed);
      setStatus(`CLI를 설치했습니다: ${status.path}`);
    } catch (error) {
      setStatus(error instanceof Error ? error.message : "CLI를 설치할 수 없습니다.");
    } finally {
      setCliInstalling(false);
    }
  }

  async function reloadActiveDocument({ announceSuccess = false }: { announceSuccess?: boolean } = {}) {
    const activeDocument = latestDocumentRef.current;
    const isActiveDocumentReloadable =
      isTauriRuntime() && !activeDocument.absolutePath.startsWith("examples/markdown-annotator/");

    if (!isActiveDocumentReloadable) {
      return;
    }

    setDocumentRefreshing(true);
    try {
      const reloaded = await readMarkdownDocument(activeDocument.absolutePath);
      setDocumentReloadError(null);
      setStaleDocument(null);
      // Only swap document state when the content actually changed. Re-setting an
      // identical document on every poll would re-parse the markdown and reset the
      // reader's annotation/selection context unnecessarily.
      if (shouldSwapDocument(latestDocumentRef.current, reloaded)) {
        latestDocumentRef.current = reloaded;
        setDocument(reloaded);
      }
      if (announceSuccess) {
        setStatus(`${reloaded.fileName} 파일을 다시 불러왔습니다.`);
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : "Markdown 파일을 다시 읽을 수 없습니다.";
      setDocumentReloadError(message);
      setStaleDocument(
        findStaleMarkdownDocument({
          absolutePath: activeDocument.absolutePath,
          readable: false,
        }),
      );
      setStatus(message);
    } finally {
      setDocumentRefreshing(false);
    }
  }

  function blockAnchor(block: MarkdownBlock): AnnotationAnchor {
    return {
      blockId: block.id,
      startOffset: 0,
      endOffset: block.content.length,
      selectedText: block.content,
      startLine: block.startLine,
      endLine: block.endLine,
    };
  }

  function requestBlockComment(block: MarkdownBlock) {
    const anchor = blockAnchor(block);
    setSelection(block.content);
    setSelectionAnchor(anchor);
    setSelectionAnchors([anchor]);
    setSelectionHighlightRects([]);
    setSelectionToolbarPosition(null);
    setEditingAnnotationId(null);
    setAnnotationType("note");
    setComment("");
    setNoteDialogOpen(true);
    setStatus("블록 코멘트 입력을 시작했습니다.");
  }

  function requestBlockDelete(block: MarkdownBlock) {
    const existingDelete = annotations.find(
      (annotation) => annotation.type === "delete" && annotation.anchor.blockId === block.id,
    );

    if (existingDelete) {
      deleteAnnotation(existingDelete.id);
      setStatus("블록 삭제 annotation을 취소했습니다.");
      return;
    }

    const anchor = blockAnchor(block);
    setAnnotations((current) => [
      ...current,
      {
        id: crypto.randomUUID(),
        fileName: document.fileName,
        anchor,
        selectedText: block.content,
        comment: "Remove this block.",
        type: "delete",
        createdAt: new Date().toISOString(),
      },
    ]);
    setStatus("블록 삭제 annotation을 추가했습니다.");
  }

  function requestBlockQuickPrompt(block: MarkdownBlock) {
    try {
      openQuickPrompt(
        buildBlockQuickPromptContext({
          ...quickPromptOptions(),
          block,
        }),
        "",
      );
      setStatus("블럭 quick prompt를 열었습니다.");
    } catch (error) {
      const message = error instanceof Error ? error.message : "블럭 quick prompt를 열 수 없습니다.";
      setStatus(message);
    }
  }

  function captureSelection() {
    const anchors = getSelectionAnchors(documentPaneRef.current);
    if (anchors.length > 0) {
      const highlightRects = getSelectionRects(documentPaneRef.current);
      const lastRect = highlightRects[highlightRects.length - 1];
      const selectedText =
        window.getSelection()?.toString().trim() ?? anchors.map((anchor) => anchor.selectedText).join("\n");

      setSelection(selectedText);
      setSelectionAnchor(anchors[0] ?? null);
      setSelectionAnchors(anchors);
      setSelectionHighlightRects(highlightRects);
      setSelectionToolbarPosition(
        lastRect ? { left: lastRect.left + lastRect.width + 8, top: lastRect.top } : null,
      );
      setStatus("선택 anchor를 저장했습니다.");
      return;
    }

    setSelectionAnchor(null);
    setSelectionToolbarPosition(null);
    setSelectionHighlightRects([]);
    setSelectionAnchors([]);
  }

  function scheduleCaptureSelection() {
    window.setTimeout(captureSelection, 10);
  }

  useEffect(() => {
    function handleDocumentMouseUp() {
      window.setTimeout(() => {
        const selection = window.getSelection();
        const pane = documentPaneRef.current;
        if (
          !selection ||
          selection.isCollapsed ||
          selection.rangeCount === 0 ||
          !pane ||
          (!selection.anchorNode || !pane.contains(selection.anchorNode)) ||
          (!selection.focusNode || !pane.contains(selection.focusNode))
        ) {
          return;
        }

        captureSelection();
      }, 10);
    }

    globalThis.document.addEventListener("mouseup", handleDocumentMouseUp);
    return () => globalThis.document.removeEventListener("mouseup", handleDocumentMouseUp);
  });

  useEffect(() => {
    const documentPath = getDocumentPathFromWindowQuery();
    if (!documentPath || !isTauriRuntime()) {
      return;
    }

    let cancelled = false;
    void readMarkdownDocument(documentPath)
      .then((opened) => {
        if (!cancelled) {
          loadDocumentIntoWindow(opened, `${opened.fileName} 파일을 열었습니다.`);
        }
      })
      .catch((error) => {
        if (!cancelled) {
          setStatus(error instanceof Error ? error.message : "파일을 열 수 없습니다.");
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }

    let timeoutId: number | undefined;
    const unlistenPromise = listen(WINDOW_HIGHLIGHT_EVENT, () => {
      setStatus("이미 열린 문서 창을 전면으로 가져왔습니다.");
      if (timeoutId !== undefined) {
        window.clearTimeout(timeoutId);
      }
      timeoutId = window.setTimeout(() => setStatus("문서 창을 사용할 수 있습니다."), 900);
    });

    return () => {
      if (timeoutId !== undefined) {
        window.clearTimeout(timeoutId);
      }
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  useEffect(() => {
    if (!isReloadableDocument) {
      return;
    }

    let disposed = false;
    let unlisten: (() => void) | undefined;

    startMarkdownDocumentWatcher(document.absolutePath).catch((error) => {
      console.error("Failed to start markdown document watcher", error);
    });

    listen<MarkdownDocumentChangedEvent>(MARKDOWN_DOCUMENT_CHANGED_EVENT, (event) => {
      if (!disposed && event.payload.path === document.absolutePath) {
        void reloadActiveDocument();
      }
    })
      .then((dispose) => {
        unlisten = dispose;
      })
      .catch((error) => {
        console.error("Failed to listen for markdown document changes", error);
      });

    return () => {
      disposed = true;
      unlisten?.();
      stopMarkdownDocumentWatcher().catch((error) => {
        console.error("Failed to stop markdown document watcher", error);
      });
    };
  }, [document.absolutePath, isReloadableDocument]);

  useEffect(() => {
    if (!isReloadableDocument) {
      return;
    }

    let cancelled = false;
    const intervalId = window.setInterval(() => {
      if (!cancelled && !globalThis.document.hidden) {
        void reloadActiveDocument();
      }
    }, AUTO_REFRESH_INTERVAL_MS);

    return () => {
      cancelled = true;
      window.clearInterval(intervalId);
    };
  }, [document.absolutePath, isReloadableDocument]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }

    void checkCliInstalled()
      .then((status) => setCliInstalled(status.installed))
      .catch(() => setCliInstalled(false));
  }, []);

  function handleTocEntrySelect(entry: TocEntry) {
    scrollToBlock(documentPaneRef.current, entry.blockId);
  }

  function requestSelectionNote() {
    if (!selection || activeSelectionAnchors().length === 0) {
      setStatus("텍스트를 선택하세요.");
      return;
    }

    setAnnotationType("note");
    setComment("");
    setEditingAnnotationId(null);
    setSelectionToolbarPosition(null);
    setNoteDialogOpen(true);
    setStatus("선택 영역 노트 입력을 시작했습니다.");
  }

  function requestSelectionDelete() {
    if (!selection || activeSelectionAnchors().length === 0) {
      setStatus("텍스트를 선택하세요.");
      return;
    }

    const nextAnnotations = makeAnnotationsFromSelection("delete", "Remove this selection.");
    setAnnotations((current) => [...current, ...nextAnnotations]);
    resetSelectionState();
    setEditingAnnotationId(null);
    setNoteDialogOpen(false);
    setStatus(
      nextAnnotations.length > 1
        ? `${nextAnnotations.length}개 블록에 선택 영역 삭제 annotation을 추가했습니다.`
        : "선택 영역 삭제 annotation을 추가했습니다.",
    );
  }

  function requestSelectionQuickPrompt() {
    const anchors = activeSelectionAnchors();
    if (!selection.trim() || anchors.length === 0) {
      setStatus("Quick prompt로 보낼 선택 영역이 없습니다.");
      return;
    }

    try {
      openQuickPrompt(
        buildSelectionQuickPromptContext({
          ...quickPromptOptions(),
          anchors,
          selectedText: selection,
        }),
        "",
      );
      setSelectionToolbarPosition(null);
      setStatus("선택 영역 quick prompt를 열었습니다.");
    } catch (error) {
      const message = error instanceof Error ? error.message : "선택 영역 quick prompt를 열 수 없습니다.";
      setStatus(message);
    }
  }

  function requestDocumentQuickPrompt() {
    try {
      openQuickPrompt(
        buildDocumentQuickPromptContext({
          ...quickPromptOptions(),
          markdownText: document.markdownText,
        }),
        "",
      );
      setStatus("전체 문서 quick prompt를 열었습니다.");
    } catch (error) {
      const message = error instanceof Error ? error.message : "전체 문서 quick prompt를 열 수 없습니다.";
      setStatus(message);
    }
  }

  function editInlineAnnotation(annotationId: string) {
    const annotation = annotations.find((candidate) => candidate.id === annotationId);
    if (!annotation || annotation.type !== "note") {
      return;
    }
    const groupAnnotations = annotation.groupId
      ? annotations.filter((candidate) => candidate.groupId === annotation.groupId)
      : [annotation];

    setSelection(groupAnnotations.map((candidate) => candidate.selectedText).join("\n"));
    setSelectionAnchor(groupAnnotations[0]?.anchor ?? annotation.anchor);
    setSelectionAnchors(groupAnnotations.map((candidate) => candidate.anchor));
    setAnnotationType("note");
    setComment(annotation.comment);
    setEditingAnnotationId(annotation.id);
    setSelectionHighlightRects([]);
    setSelectionToolbarPosition(null);
    setNoteDialogOpen(true);
    setStatus("노트 annotation 수정 모드입니다.");
  }

  function closeNoteDialog() {
    setNoteDialogOpen(false);
    setEditingAnnotationId(null);
    setComment("");
    resetSelectionState();
  }

  function saveDialogAnnotation() {
    if (!selection || activeSelectionAnchors().length === 0 || (requiresComment(annotationType) && !comment.trim())) {
      setStatus("Annotation 내용을 입력하세요.");
      return;
    }

    if (editingAnnotationId) {
      const editingAnnotation = annotations.find((annotation) => annotation.id === editingAnnotationId);
      const editingGroupId = editingAnnotation?.groupId;

      setAnnotations((current) =>
        current.map((annotation) =>
          annotation.id === editingAnnotationId || (editingGroupId !== undefined && annotation.groupId === editingGroupId)
            ? {
                ...annotation,
                comment: comment.trim(),
                type: annotationType,
              }
            : annotation,
        ),
      );
      setStatus("Annotation을 수정했습니다.");
    } else {
      const nextAnnotations = makeAnnotationsFromSelection(annotationType, comment.trim());
      setAnnotations((current) => [...current, ...nextAnnotations]);
      setStatus(
        nextAnnotations.length > 1
          ? `${nextAnnotations.length}개 블록에 annotation을 추가했습니다.`
          : "Annotation을 추가했습니다.",
      );
    }

    setComment("");
    resetSelectionState();
    setEditingAnnotationId(null);
    setNoteDialogOpen(false);
  }

  function deleteAnnotation(annotationId: string) {
    const target = annotations.find((annotation) => annotation.id === annotationId);
    const targetGroupId = target?.groupId;

    setAnnotations((current) =>
      current.filter((annotation) =>
        targetGroupId ? annotation.groupId !== targetGroupId : annotation.id !== annotationId,
      ),
    );
    if (editingAnnotationId === annotationId) {
      setEditingAnnotationId(null);
      resetSelectionState();
      setComment("");
    }
    setStatus(targetGroupId ? "묶음 annotation을 삭제했습니다." : "Annotation을 삭제했습니다.");
  }

  async function copyExport() {
    await navigator.clipboard.writeText(exportText);
    setStatus("Agent용 Markdown 출력을 클립보드에 복사했습니다.");
  }

  return (
    <main className="flex h-screen min-h-0 flex-col bg-background text-foreground">
      <header className="flex min-h-16 items-center justify-between border-b bg-card px-4">
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex size-9 items-center justify-center rounded-lg bg-muted">
            <FileText aria-hidden="true" />
          </div>
          <div>
            <h1 className="text-base font-semibold">Markdown Annotator</h1>
            <p className="max-w-[56vw] truncate text-sm text-muted-foreground">{title}</p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Select value={selectedExampleId} onValueChange={loadExample}>
            <SelectTrigger className="w-[260px]">
              <SelectValue placeholder="예제 선택" />
            </SelectTrigger>
            <SelectContent>
              <SelectGroup>
                <SelectLabel>Examples</SelectLabel>
                {exampleMarkdownDocuments.map((example) => (
                  <SelectItem key={example.id} value={example.id}>
                    {example.title}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
          <Button type="button" variant="outline" onClick={handleOpenFileAsTab}>
            <FolderOpen data-icon="inline-start" aria-hidden="true" />
            Open
          </Button>
          {isTauriRuntime() ? (
            <Button
              type="button"
              variant={isCliInstalled ? "default" : "outline"}
              onClick={handleInstallCli}
              disabled={isCliInstalling}
            >
              <Terminal data-icon="inline-start" aria-hidden="true" />
              {isCliInstalling ? "Installing" : isCliInstalled ? "CLI installed" : "Install CLI"}
            </Button>
          ) : null}
          <Tooltip>
            <TooltipTrigger
              render={
              <Button
                aria-label="Create quick prompt from entire document"
                type="button"
                variant="outline"
                disabled={!document.markdownText.trim()}
                onClick={requestDocumentQuickPrompt}
              >
                <Zap data-icon="inline-start" aria-hidden="true" />
                Quick prompt
              </Button>
              }
            />
            <TooltipContent>
              {document.markdownText.trim() ? "전체 문서를 quick prompt 컨텍스트로 첨부" : "문서가 비어 있습니다."}
            </TooltipContent>
          </Tooltip>
          <Button type="button" onClick={copyExport}>
            <ClipboardCopy data-icon="inline-start" aria-hidden="true" />
            Copy prompt
          </Button>
        </div>
      </header>

      <section
        className={
          tocEntries.length > 0
            ? "grid min-h-0 flex-1 grid-cols-[auto_minmax(0,1fr)_420px]"
            : "grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_420px]"
        }
      >
        {tocEntries.length > 0 ? (
          <div className="flex min-h-0 border-r bg-card">
            {isTocOpen ? (
              <div className="flex min-h-0 w-64 flex-col">
                <div className="flex items-center justify-between border-b px-3 py-2">
                  <h2 className="text-sm font-medium">Contents</h2>
                  <Button
                    aria-label="Collapse table of contents"
                    size="icon-sm"
                    type="button"
                    variant="ghost"
                    onClick={() => setTocOpen(false)}
                  >
                    <PanelLeftClose aria-hidden="true" />
                  </Button>
                </div>
                <div className="min-h-0 flex-1 overflow-y-auto p-2">
                  <MarkdownToc entries={tocEntries} onEntrySelect={handleTocEntrySelect} />
                </div>
              </div>
            ) : (
              <div className="p-2">
                <Button
                  aria-label="Expand table of contents"
                  size="icon-sm"
                  type="button"
                  variant="ghost"
                  onClick={() => setTocOpen(true)}
                >
                  <PanelLeftOpen aria-hidden="true" />
                </Button>
              </div>
            )}
          </div>
        ) : null}
        <div className="min-h-0 bg-muted/30">
          <ScrollArea className="h-full">
            <div className="relative mx-auto max-w-5xl p-6" ref={documentPaneRef} onMouseUp={scheduleCaptureSelection}>
              <Card>
                <CardHeader>
                  <CardTitle>{title}</CardTitle>
                  <CardDescription>{document.absolutePath}</CardDescription>
                  <CardAction>
                    <div className="flex items-center gap-2">
                      {isDocumentRefreshing ? <Badge variant="outline">Refreshing</Badge> : null}
                      {staleDocument ? <Badge variant="destructive">Stale</Badge> : null}
                      {documentReloadError ? (
                        <Button
                          type="button"
                          size="sm"
                          variant="outline"
                          onClick={() => void reloadActiveDocument({ announceSuccess: true })}
                        >
                          Retry
                        </Button>
                      ) : null}
                      <Badge variant="secondary">{annotations.length} annotations</Badge>
                    </div>
                  </CardAction>
                </CardHeader>
                <CardContent>
                  <MarkdownViewer
                    components={markdownViewerComponents}
                    blocks={blocks}
                    annotatedBlockIds={annotatedBlockIds}
                    deletedBlockIds={deletedBlockIds}
                    inlineAnnotationsByBlock={inlineAnnotationsByBlock}
                    noteAnnotationsByBlock={noteAnnotationsByBlock}
                    onLinkActivate={(href) => void handleWikilinkActivate(href)}
                    onCancelInlineAnnotation={deleteAnnotation}
                    onEditInlineAnnotation={editInlineAnnotation}
                    onRequestBlockComment={requestBlockComment}
                    onRequestBlockDelete={requestBlockDelete}
                    blockQuickPromptAction={{
                      accessibleName: "Create quick prompt from Markdown block",
                      tooltip: "블럭을 quick prompt 컨텍스트로 첨부",
                      onRequest: requestBlockQuickPrompt,
                    }}
                  />
                </CardContent>
              </Card>
              {selectionHighlightRects.map((rect, index) => (
                <div
                  aria-hidden="true"
                  className="pointer-events-none absolute bg-yellow-200/50"
                  key={`${rect.left}-${rect.top}-${index}`}
                  style={{
                    height: rect.height,
                    left: rect.left,
                    top: rect.top,
                    width: rect.width,
                  }}
                />
              ))}
              {selectionToolbarPosition ? (
                <div
                  className="absolute flex items-center gap-1 rounded-lg border bg-popover p-1 shadow-sm"
                  style={{
                    left: selectionToolbarPosition.left,
                    top: selectionToolbarPosition.top,
                  }}
                  onMouseDown={(event) => {
                    event.preventDefault();
                    event.stopPropagation();
                  }}
                  onMouseUp={(event) => event.stopPropagation()}
                  onClick={(event) => event.stopPropagation()}
                >
                  <Button
                    aria-label="Delete selected text"
                    size="icon-sm"
                    type="button"
                    variant="ghost"
                    onClick={requestSelectionDelete}
                  >
                    <Trash2 aria-hidden="true" />
                  </Button>
                  <Button
                    aria-label="Add note to selected text"
                    size="icon-sm"
                    type="button"
                    variant="ghost"
                    onClick={requestSelectionNote}
                  >
                    <StickyNote aria-hidden="true" />
                  </Button>
                  <Tooltip>
                    <TooltipTrigger
                      render={
                      <Button
                        aria-label="Create quick prompt from selected text"
                        size="icon-sm"
                        type="button"
                        variant="ghost"
                        onClick={requestSelectionQuickPrompt}
                      >
                        <Zap aria-hidden="true" />
                      </Button>
                      }
                    />
                    <TooltipContent>선택 영역을 quick prompt 컨텍스트로 첨부</TooltipContent>
                  </Tooltip>
                </div>
              ) : null}
            </div>
          </ScrollArea>
        </div>

        <aside className="min-h-0 border-l bg-card">
          <AgentChatPanel
            agent={agent}
            attachments={visibleAnnotations.map((annotation) => ({
              id: annotation.id,
              type: annotation.type,
              comment: annotation.comment,
              selectedText: (annotation.groupId
                ? annotations.filter((candidate) => candidate.groupId === annotation.groupId)
                : [annotation]
              )
                .map((candidate) => candidate.selectedText)
                .join("\n"),
            }))}
            buildPrompt={(text) =>
              buildChatPrompt({
                text,
                annotations,
                blocks,
                fileName: document.fileName,
                filePath: document.absolutePath,
              })
            }
            onRemoveAttachment={deleteAnnotation}
            onSent={() => {
              setAnnotations([]);
              setStatus("메시지를 에이전트에 보냈습니다.");
            }}
          />
        </aside>
      </section>

      <AnnotationInputDialog
        open={noteDialogOpen}
        onOpenChange={(open) => {
          if (open) {
            setNoteDialogOpen(true);
            return;
          }

          closeNoteDialog();
        }}
        isEditing={editingAnnotationId !== null}
        selectedText={selection}
        type={annotationType}
        onTypeChange={setAnnotationType}
        comment={comment}
        onCommentChange={setComment}
        onSubmit={saveDialogAnnotation}
        components={annotationDialogComponents}
      />

      <QuickPromptDialog
        open={quickPromptContext !== null}
        context={quickPromptContext}
        promptText={quickPromptText}
        onPromptTextChange={setQuickPromptText}
        onOpenChange={(open) => {
          if (!open) {
            resetQuickPromptState();
          }
        }}
        target={standaloneQuickPromptTarget}
        status={quickPromptStatus}
        errorMessage={quickPromptError}
        onSend={async () => {
          setQuickPromptStatus("failed");
          setQuickPromptError(standaloneQuickPromptTarget.unavailableReason ?? "Agent target is unavailable.");
        }}
      />

      <footer className="border-t bg-card px-4 py-2 text-xs text-muted-foreground">{status}</footer>
    </main>
  );
}
