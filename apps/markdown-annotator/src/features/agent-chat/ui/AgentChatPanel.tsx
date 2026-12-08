import { ArrowUp, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { threadRows, type Agent } from "@yoophi/workbench-agent-chat";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { ANNOTATION_PROMPT_HEADING } from "../model/build-chat-prompt";
import { sessionNotePattern } from "../model/use-document-agent";

/** 다음 메시지에 함께 보낼 annotation 하나(여러 블록에 걸친 묶음은 하나로 본다). */
export type ChatAttachment = {
  id: string;
  type: string;
  selectedText: string;
  comment: string;
};

const sessionLabel = {
  creating: "세션 여는 중",
  ready: "입력 대기",
  busy: "응답 중",
  closing: "세션 닫는 중",
  uncertain: "연결 확인 필요",
  failed: "세션 오류",
  closed: "종료됨",
  lost: "연결 끊김",
};

// 에이전트와 모델을 Select 값 하나로 묶는다. 둘 다 줄바꿈을 담지 않는다.
const choice = (agent: string, model: string) => `${agent}\n${model}`;

function UserMessage({ sent, pending }: { sent: string; pending?: boolean }) {
  const text = sent.replace(sessionNotePattern, "");
  const className = `ml-6 rounded-lg bg-muted px-3 py-2 text-sm ${pending ? "opacity-60" : ""}`;

  // annotation 프롬프트는 길어서 접어 둔다. 보낸 내용은 펼치면 그대로 볼 수 있다.
  if (text.startsWith(ANNOTATION_PROMPT_HEADING)) {
    const count = text.match(/^## \d+\. /gm)?.length ?? 0;
    return (
      <details className={className}>
        <summary className="cursor-pointer">annotation {count}건을 보냈습니다</summary>
        <pre className="mt-2 max-h-64 overflow-auto whitespace-pre-wrap text-xs">{text}</pre>
      </details>
    );
  }

  return <p className={`${className} whitespace-pre-wrap`}>{text}</p>;
}

/**
 * 문서 옆 에이전트 대화. 작성한 annotation은 입력란에 첨부로 쌓였다가 다음 메시지와 함께 전송된다.
 * `buildPrompt`가 입력과 첨부를 메시지 하나로 만들고, 전송되면 `onSent`로 첨부를 비운다.
 */
export function AgentChatPanel({
  agent,
  attachments,
  buildPrompt,
  onRemoveAttachment,
  onSent,
}: {
  agent: Agent;
  attachments: readonly ChatAttachment[];
  buildPrompt: (text: string) => string;
  onRemoveAttachment: (id: string) => void;
  onSent: () => void;
}) {
  const [draft, setDraft] = useState("");
  const thread = useRef<HTMLDivElement>(null);
  const { session } = agent;
  const rows = useMemo(() => threadRows(session?.events ?? []), [session?.events]);
  const canSend = !!agent.agent && (draft.trim() !== "" || attachments.length > 0);

  useEffect(() => {
    thread.current?.scrollTo({ top: thread.current.scrollHeight });
  }, [rows, agent.queue.length, agent.asking.length]);

  const state =
    agent.connection === "reconnecting"
      ? "서버 재연결 중"
      : agent.connection === "disconnected"
        ? "서버 연결 끊김"
        : agent.loading
          ? "연결 중"
          : session
            ? sessionLabel[session.status]
            : agent.agent
              ? "대화 준비"
              : "에이전트 없음";

  async function send() {
    if (!canSend) return;
    const text = draft;
    setDraft("");
    if (await agent.submit(buildPrompt(text))) {
      onSent();
    } else {
      setDraft((current) => current || text);
    }
  }

  const labels = new Map(
    agent.agents.flatMap((item) => [
      [choice(item.id, ""), item.label],
      ...(item.models ?? []).map((model) => [choice(item.id, model.id), `${item.label} · ${model.label}`] as const),
    ]),
  );

  return (
    <section aria-label="에이전트 대화" className="flex h-full min-h-0 flex-col">
      <header className="flex items-center gap-2 border-b p-3">
        <Select
          disabled={!agent.agent}
          value={agent.agent ? choice(agent.agent.id, agent.model) : ""}
          onValueChange={(value) => {
            if (!value) return;
            const [id, model = ""] = value.split("\n");
            agent.select({ agent: id, model });
          }}
        >
          <SelectTrigger aria-label="에이전트와 모델" className="min-w-0 flex-1">
            <SelectValue placeholder="에이전트">{(value: string) => labels.get(value) ?? "에이전트"}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            {agent.agents.map((item) => (
              <SelectGroup key={item.id}>
                <SelectLabel>{item.label}</SelectLabel>
                <SelectItem value={choice(item.id, "")}>기본 모델</SelectItem>
                {(item.models ?? []).map((model) => (
                  <SelectItem key={model.id} value={choice(item.id, model.id)}>
                    {model.label}
                  </SelectItem>
                ))}
              </SelectGroup>
            ))}
          </SelectContent>
        </Select>
        <span className="shrink-0 text-xs text-muted-foreground" role="status">
          {state}
        </span>
      </header>

      <div aria-live="polite" className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3" ref={thread} role="log">
        {rows.length === 0 && agent.queue.length === 0 ? (
          <p className="m-auto max-w-64 text-center text-sm text-muted-foreground">
            문서에서 텍스트를 선택해 annotation을 달면 아래 입력란에 첨부됩니다. 메시지와 함께 에이전트에 보내세요.
          </p>
        ) : null}
        {session?.historyIncomplete ? (
          <p className="text-xs text-muted-foreground">일부 대화 기록을 가져오지 못했습니다.</p>
        ) : null}
        {rows.map((row) =>
          row.role === "user" ? (
            <UserMessage key={row.key} sent={row.text} />
          ) : (
            <div className="markdown-viewer text-sm" key={row.key}>
              <ReactMarkdown remarkPlugins={[remarkGfm]}>{row.text}</ReactMarkdown>
            </div>
          ),
        )}
        {agent.queue.map((sent, index) => (
          // eslint-disable-next-line react/no-array-index-key
          <UserMessage key={index} pending sent={sent} />
        ))}
        {agent.asking.map((permission) => (
          <div aria-label={permission.title} className="rounded-lg border p-3" key={permission.id} role="group">
            <p className="text-sm">{permission.title}</p>
            <div className="mt-2 flex flex-wrap gap-2">
              {permission.options.map((option) => (
                <Button
                  disabled={permission.responding}
                  key={option.optionId}
                  size="sm"
                  type="button"
                  variant="outline"
                  onClick={() => agent.respondPermission(permission.id, option.optionId)}
                >
                  {option.name}
                </Button>
              ))}
            </div>
          </div>
        ))}
        {session?.status === "busy" && agent.asking.length === 0 ? (
          <p className="text-xs text-muted-foreground">응답 중…</p>
        ) : null}
      </div>

      {agent.error ? (
        <p className="border-t px-3 py-2 text-xs text-destructive" role="alert">
          {agent.error}
        </p>
      ) : null}

      <form
        className="flex flex-col gap-2 border-t p-3"
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        {attachments.length > 0 ? (
          <ul aria-label="첨부한 annotation" className="flex max-h-40 flex-col gap-1 overflow-y-auto">
            {attachments.map((attachment) => (
              <li className="flex items-start gap-2 rounded-lg border bg-muted/50 px-2 py-1.5 text-xs" key={attachment.id}>
                <Badge className="shrink-0" variant="secondary">
                  {attachment.type}
                </Badge>
                <div className="min-w-0 flex-1">
                  <p className="truncate">{attachment.selectedText}</p>
                  {attachment.comment ? (
                    <p className="truncate text-muted-foreground">{attachment.comment}</p>
                  ) : null}
                </div>
                <Button
                  aria-label="annotation 첨부 빼기"
                  size="icon-xs"
                  type="button"
                  variant="ghost"
                  onClick={() => onRemoveAttachment(attachment.id)}
                >
                  <X aria-hidden="true" />
                </Button>
              </li>
            ))}
          </ul>
        ) : null}
        <div className="flex items-end gap-2">
          <Textarea
            aria-label="에이전트에게 보낼 메시지"
            className="max-h-40 min-h-9 flex-1 resize-none"
            disabled={!agent.agent}
            placeholder={
              agent.agent
                ? attachments.length > 0
                  ? "annotation과 함께 보낼 지침 (비워도 됩니다)"
                  : "이 문서에 대해 무엇이든 물어보세요"
                : agent.loading
                  ? "에이전트 연결 중…"
                  : "에이전트를 쓸 수 없습니다"
            }
            rows={2}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              // 한글 IME 조합을 확정하는 Enter는 전송이 아니다.
              if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) {
                return;
              }
              event.preventDefault();
              void send();
            }}
          />
          <Button aria-label="보내기" disabled={!canSend} size="icon" type="submit">
            <ArrowUp aria-hidden="true" />
          </Button>
        </div>
      </form>
    </section>
  );
}
