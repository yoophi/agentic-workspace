import type { Mention } from "../message.js";
import { Icon } from "./icon.js";

/** `remove` is absent on a sent message. */
export type MentionProps = { mention: Mention; remove?: () => void };

export function MentionChip({ mention, remove }: MentionProps) {
  const title = mention.title || mention.id;
  return (
    <span className="agent-mention" title={mention.title}>
      <Icon name="at" size={12} /><span>{title}</span>
      {remove && <button type="button" aria-label={`${title} 첨부 빼기`} onClick={remove}><Icon name="close" size={12} /></button>}
    </span>
  );
}
