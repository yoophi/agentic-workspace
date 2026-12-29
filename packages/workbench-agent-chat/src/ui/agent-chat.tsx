import { useRef, useState, type RefObject } from "react";
import type { Mention as MentionData } from "../message.js";
import { AgentThread, type AgentThreadProps } from "./agent-thread.js";
import { Icon } from "./icon.js";
import { sendOnEnter, useAutosize } from "./input.js";
import { MentionChip } from "./mention-chip.js";

/** Floats over a document: a message box, with the conversation above it once it has started. */
export function AgentChat({ mentions, detach, takeMentions, placeholder, input, ...thread }: Omit<AgentThreadProps, "children" | "scrollKey"> & {
  /** Attached to the next message, such as the selected nodes. */
  mentions: readonly MentionData[];
  detach: (mention: MentionData) => void;
  /** Called when a message is sent; the returned function puts the attachments back if sending failed. */
  takeMentions?: () => () => void;
  /** Said in the empty box while the agent is ready. */
  placeholder: string;
  /** The message box, for an app that moves the focus to it. */
  input?: RefObject<HTMLTextAreaElement | null>;
}) {
  const { agent, Mention = MentionChip } = thread;
  const [draft, setDraft] = useState("");
  const [open, setOpen] = useState(true);
  const own = useRef<HTMLTextAreaElement>(null);
  const box = input ?? own;
  useAutosize(box, draft);

  async function send() {
    const text = draft.trim();
    if (!text) return;
    setDraft("");
    setOpen(true);
    const restore = takeMentions?.();
    if (await agent.submit(text, mentions)) return;
    setDraft(current => current || text);
    restore?.();
  }

  return (
    <section className="agent-chat" aria-label="에이전트 대화">
      {agent.session && open && <AgentThread {...thread} />}
      {agent.error && <p className="agent-chat-error" role="alert">{agent.error}</p>}
      <form className="agent-input" onSubmit={event => { event.preventDefault(); void send(); }}>
        {agent.session && (
          <button type="button" aria-label={open ? "대화 접기" : "대화 펼치기"} aria-expanded={open} onClick={() => setOpen(!open)}>
            <Icon name={open ? "down" : "up"} size={16} />
          </button>
        )}
        <div className="agent-input-field">
          {mentions.length > 0 && (
            <div className="agent-mentions">
              {mentions.map(mention => <Mention key={mention.id} mention={mention} remove={() => detach(mention)} />)}
            </div>
          )}
          <textarea ref={box} rows={1} value={draft} aria-label="에이전트에게 보낼 메시지" disabled={!agent.agent}
            placeholder={agent.agent ? placeholder : agent.loading ? "에이전트 연결 중…" : "에이전트를 쓸 수 없습니다"}
            onChange={event => setDraft(event.target.value)} onKeyDown={sendOnEnter(() => void send())} />
        </div>
        <button type="submit" className="agent-send" aria-label="보내기" disabled={!agent.agent || !draft.trim()}><Icon name="send" size={16} /></button>
      </form>
    </section>
  );
}
