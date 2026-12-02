import { ProgressTicker } from "@/features/chat/progress-ticker";
import { useEffect, useRef, useState } from "react";
import {
  ArrowUp,
  CornerDownRight,
  FolderOpen,
  Paperclip,
  Plus,
  Terminal as TerminalIcon,
  X,
  ListOrdered,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@/components/ui/input-group";
import {
  MessageScroller,
  MessageScrollerProvider,
  MessageScrollerViewport,
  MessageScrollerContent,
  MessageScrollerButton,
} from "@/components/ui/message-scroller";
import { TraceLine, TraceTitle } from "@/components/ui/trace";
import { output } from "@/entities/session/workspace";
import { ModelSelector } from "@/features/chat/model-selector";
import { Context, FileTree } from "@/features/chat/references";
import { Thread } from "@/features/chat/thread";
import { Detail } from "@/features/chat/trace";
import { useWorkspace } from "@/features/chat/use-workspace";
type Pending = { id: string; text: string };
const statusLabel = {
  creating: "세션 여는 중",
  ready: "입력 대기",
  busy: "응답 중",
  closing: "세션 닫는 중",
  uncertain: "연결 확인 필요",
  failed: "세션 오류",
  closed: "종료됨",
  lost: "연결 끊김",
};
export function ChatPage() {
  const ws = useWorkspace();
  const [showAllActivity, setShowAllActivity] = useState(false);
  const [draft, setDraft] = useState("");
  const [queue, setQueue] = useState<Pending[]>([]);
  const [browse, setBrowse] = useState(false);
  const [sending, setSending] = useState(false);
  const flight = useRef(false);
  const input = useRef<HTMLTextAreaElement>(null);
  const runRef = useRef(ws.run);
  runRef.current = ws.run;
  const { session, client, run, loading, setError } = ws;
  const ended =
    session &&
    ["failed", "closed", "lost", "uncertain"].includes(session.status);
  useEffect(() => {
    if (!run || ended) setQueue([]);
  }, [run, ended]);
  useEffect(() => {
    setBrowse(false);
    setDraft("");
    setQueue([]);
  }, [ws.workspace]);
  useEffect(() => {
    const next = queue[0];
    if (
      !client ||
      !run ||
      loading ||
      sending ||
      flight.current ||
      !next ||
      session?.status !== "ready" ||
      session.streamError
    )
      return;
    flight.current = true;
    setSending(true);
    setQueue((list) => list.filter((item) => item.id !== next.id));
    client
      .send(run, next.text)
      .then(output)
      .catch((e) => {
        if (runRef.current === run) {
          setError(String(e));
          setDraft((text) => text || next.text);
          setQueue([]);
        }
      })
      .finally(() => {
        flight.current = false;
        setSending(false);
      });
  }, [client, run, session, queue, loading, sending, setError]);
  async function submit() {
    const text = draft.trim();
    if (!text || !ws.agent || loading || ended) return;
    setDraft("");
    if (!run && !(await ws.start())) {
      setDraft(text);
      return;
    }
    setQueue((list) => [...list, { id: crypto.randomUUID(), text }]);
  }
  const usage = session?.events.findLast(
    ({ event }) => event.type === "usage",
  )?.event;
  const agent = ws.agents.find((a) => a.id === ws.agent);
  const message = ws.error || session?.error || session?.streamError;
  return (
    <main className="flex h-dvh min-h-0 flex-col pb-7">
      <header className="flex h-14 shrink-0 items-center justify-between border-b px-6">
        <h1 className="flex items-center gap-2 text-base font-semibold tracking-tight">
          <TerminalIcon className="size-5 text-primary" />
          aw-mini
        </h1>
        {run && (
          <Button
            size="sm"
            variant="ghost"
            disabled={loading}
            onClick={() => void ws.end()}
          >
            <Plus />새 대화
          </Button>
        )}
      </header>
      <MessageScrollerProvider autoScroll>
        <MessageScroller data-element="Chat" className="flex-1">
          <MessageScrollerViewport>
            <MessageScrollerContent className="mx-auto w-full max-w-3xl px-7 py-7">
              {!session && (
                <div className="my-auto py-12">
                  <h2 className="text-3xl font-semibold tracking-tight">
                    {ws.workspace
                      ? "어떤 작업을 할까요?"
                      : "어느 폴더에서 작업할까요?"}
                  </h2>
                  <p className="mt-2 text-sm text-muted-foreground">
                    {ws.workspace
                      ? "에이전트와 모델을 선택하고 메시지를 보내세요."
                      : "작업 폴더를 선택하면 코딩 에이전트와 대화할 수 있습니다."}
                  </p>
                  {ws.workspace && (
                    <div className="mt-5 flex flex-wrap gap-2">
                      {[
                        "프로젝트 구조를 설명해 줘",
                        "테스트 실행 방법을 찾아줘",
                      ].map((s) => (
                        <Button
                          data-element="Suggestion"
                          size="sm"
                          variant="outline"
                          key={s}
                          onClick={() => {
                            setDraft(s);
                            input.current?.focus();
                          }}
                        >
                          <CornerDownRight />
                          {s}
                        </Button>
                      ))}
                    </div>
                  )}
                </div>
              )}
              {session && (
                <Thread
                  session={session}
                  showAllActivity={showAllActivity}
                  onPermission={(id, option) => {
                    client
                      ?.respondPermission(run, id, option)
                      .then(output)
                      .catch((e) => setError(String(e)));
                  }}
                />
              )}
            </MessageScrollerContent>
          </MessageScrollerViewport>
          <MessageScrollerButton />
        </MessageScroller>
      </MessageScrollerProvider>
      <footer className="mx-auto w-full max-w-3xl shrink-0 px-5 pb-3">
        {message && (
          <p className="mb-2 text-sm text-destructive" role="alert">
            {message}
          </p>
        )}
        {queue.length > 0 && (
          <Detail
            title={`대기 중인 메시지 ${queue.length}개`}
            icon={ListOrdered}
            element="Queue"
          >
            {queue.map((item) => (
              <TraceLine key={item.id}>
                <TraceTitle>{item.text}</TraceTitle>
                <Button
                  aria-label="대기 메시지 제거"
                  size="icon-xs"
                  variant="ghost"
                  onClick={() =>
                    setQueue((q) => q.filter((i) => i.id !== item.id))
                  }
                >
                  <X />
                </Button>
              </TraceLine>
            ))}
          </Detail>
        )}
        {browse && (
          <div className="max-h-52 overflow-auto rounded-lg border bg-card p-2">
            <FileTree
              key={ws.workspace}
              onFile={(path) => {
                setDraft((s) => s + (s ? " " : "") + path);
                setBrowse(false);
                input.current?.focus();
              }}
            />
          </div>
        )}
        {session && (
          <div className="relative h-10">
            <Button
              type="button"
              variant="outline"
              size="sm"
              aria-pressed={showAllActivity}
              className="absolute right-0 bottom-2 rounded-full bg-card shadow-sm aria-pressed:bg-secondary aria-pressed:text-secondary-foreground"
              onClick={() => setShowAllActivity((active) => !active)}
            >
              <ListOrdered />전체 작업 기록
            </Button>
          </div>
        )}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          <InputGroup
            data-element="Prompt Input"
            className="rounded-2xl bg-card p-1 shadow-sm"
          >
            <InputGroupTextarea
              className="text-neutral-950 placeholder:text-neutral-600"
              ref={input}
              value={draft}
              aria-label="메시지"
              placeholder="에이전트에게 메시지 보내기…"
              rows={2}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (
                  e.key === "Enter" &&
                  !e.shiftKey &&
                  !e.nativeEvent.isComposing &&
                  e.nativeEvent.keyCode !== 229
                ) {
                  e.preventDefault();
                  void submit();
                }
              }}
            />
            <InputGroupAddon align="block-end" className="flex-wrap gap-1">
              <InputGroupButton
                disabled={loading}
                size="sm"
                title={ws.workspace || "작업 폴더 선택"}
                onClick={() => void ws.selectFolder()}
              >
                <FolderOpen />
                {ws.workspace.split("/").at(-1) || "폴더 선택"}
              </InputGroupButton>
              {ws.workspace && (
                <InputGroupButton
                  disabled={loading}
                  aria-expanded={browse}
                  aria-label="파일 경로 첨부"
                  onClick={() => setBrowse(!browse)}
                >
                  <Paperclip />
                </InputGroupButton>
              )}
              <ModelSelector
                label="에이전트"
                options={ws.agents}
                value={ws.agent}
                onChange={(id) => void ws.selectAgent(id)}
                disabled={loading || !!run || !agent}
              />
              <ModelSelector
                label="모델"
                options={[
                  { id: "", label: "기본 모델" },
                  ...(agent?.models ?? []),
                ]}
                value={ws.model}
                onChange={ws.setModel}
                disabled={loading || !!run || !agent}
              />
              <InputGroupButton
                type="submit"
                aria-label="메시지 보내기"
                size="icon-sm"
                variant="default"
                className="ml-auto rounded-full"
                disabled={loading || !agent || !draft.trim() || !!ended}
              >
                <ArrowUp />
              </InputGroupButton>
            </InputGroupAddon>
          </InputGroup>
        </form>
        <div role="status" aria-live="polite" className="session-statusline">
          <span className="flex items-center gap-2"><span className="status-dot" aria-hidden="true" />
          {ws.connection === "reconnecting" ? "서버 재연결 중" :
           ws.connection === "disconnected" ? "서버 연결 끊김" :
           session ? statusLabel[session.status] : loading ? "연결 중" :
           ws.workspace ? "대화 준비" : "폴더 선택 대기"}</span>
          {session && <ProgressTicker key={session.id} events={session.events} />}
          <span aria-label="컨텍스트 사용량" className="ml-auto">
            {usage?.type === "usage" ? <Context used={usage.used} size={usage.size}/> :
              session ? "컨텍스트 · 집계 대기" : "컨텍스트 —"}
          </span>
        </div>
      </footer>
    </main>
  );
}
