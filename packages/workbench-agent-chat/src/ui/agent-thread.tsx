import { Fragment, useEffect, useMemo, useRef, type ComponentType, type ReactNode } from "react";
import { readMessage } from "../message.js";
import { threadRows } from "../thread.js";
import { toolCalls, type ToolCall } from "../tools.js";
import type { Agent } from "../use-agent.js";
import { MentionChip, type MentionProps } from "./mention-chip.js";

export type AgentThreadProps = {
  agent: Agent;
  /** The app's Markdown for an answer. Links must open outside the webview. */
  answer: (text: string) => ReactNode;
  /** The `intro` a session's first message began with, to be left out of it. */
  intro?: string | RegExp;
  /** Said when the agent cannot use the app's MCP tools. */
  toolsUnavailable?: string;
  /** Shows what the agent called for each message. */
  showTools?: boolean;
  /** How an attachment looks; `MentionChip` unless the app has kinds of its own. */
  Mention?: ComponentType<MentionProps>;
  /** Shown before the conversation, such as an earlier transcript. */
  children?: ReactNode;
  /** Scrolls to the end when it changes, for `children` that arrive late. */
  scrollKey?: unknown;
};

const callLabel: Record<string, string> = { pending: "대기", in_progress: "진행 중", completed: "완료", failed: "실패" };

/** A call opens when it has a result to show. */
function ToolCalls({ calls }: { calls: ToolCall[] }) {
  return (
    <ul className="agent-tools" aria-label="도구 호출">
      {calls.map(call => {
        const head = <><span title={call.title}>{call.title || "도구"}</span><small data-status={call.status}>{callLabel[call.status] ?? call.status}</small></>;
        return <li key={call.key}>{call.output ? <details><summary>{head}</summary><pre>{call.output}</pre></details> : <p>{head}</p>}</li>;
      })}
    </ul>
  );
}

/** The conversation: messages, answers, permission requests and what is still waiting to be sent. */
export function AgentThread({ agent, answer, intro, toolsUnavailable, showTools, Mention = MentionChip, children, scrollKey }: AgentThreadProps) {
  const thread = useRef<HTMLDivElement>(null);
  const { session } = agent;
  const rows = useMemo(() => threadRows(session?.events ?? []), [session?.events]);
  const calls = useMemo(() => showTools ? toolCalls(session?.events ?? []) : undefined, [showTools, session?.events]);

  useEffect(() => {
    thread.current?.scrollTo?.({ top: thread.current.scrollHeight });
  }, [rows, calls, agent.queue.length, agent.asking.length, scrollKey]);

  const userMessage = (sent: string, pending?: boolean) => {
    const { text, mentions } = readMessage(sent, intro);
    return (
      <div className="agent-message-user" data-pending={pending || undefined}>
        {mentions.map(mention => <Mention key={mention.id} mention={mention} />)}
        {text}
      </div>
    );
  };

  return (
    <div className="agent-thread" ref={thread} role="log" aria-live="polite">
      {children}
      {session?.historyIncomplete && <p className="agent-thread-note">일부 대화 기록을 가져오지 못했습니다.</p>}
      {agent.mcpUnavailable && toolsUnavailable && <p className="agent-thread-note">{toolsUnavailable}</p>}
      {agent.resumeFailure && <p className="agent-thread-note" title={agent.resumeFailure}>이전 대화를 이어가지 못해 새 대화로 시작했습니다.</p>}
      {rows.map(row => {
        if (row.role === "agent") return <Fragment key={row.key}>{answer(row.text)}</Fragment>;
        const called = calls?.get(row.key);
        return <Fragment key={row.key}>{userMessage(row.text)}{!!called?.length && <ToolCalls calls={called} />}</Fragment>;
      })}
      {agent.queue.map((sent, index) => <Fragment key={index}>{userMessage(sent, true)}</Fragment>)}
      {agent.asking.map(permission => (
        <div key={permission.id} className="agent-permission" role="group" aria-label={permission.title}>
          <p>{permission.title}</p>
          <div>{permission.options.map(option => (
            <button type="button" key={option.optionId} disabled={permission.responding}
              onClick={() => agent.respondPermission(permission.id, option.optionId)}>{option.name}</button>
          ))}</div>
        </div>
      ))}
      {session?.status === "busy" && !agent.asking.length && (
        <p className="agent-thread-note">응답 중…{" "}
          <button type="button" className="agent-stop" onClick={agent.stop}
            title="진행 중인 응답을 중단합니다. 다음 메시지는 같은 대화를 이어 갑니다.">중단</button>
        </p>
      )}
    </div>
  );
}
