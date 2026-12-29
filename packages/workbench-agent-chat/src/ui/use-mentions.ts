import { useState } from "react";
import type { Mention } from "../message.js";

/** What the next message is about: `selected` without what the user removed. A removal lasts until the selection changes. */
export function useMentions(selected: readonly Mention[]) {
  const selection = selected.map(item => item.id).join("\n");
  const [detached, setDetached] = useState<{ selection: string; ids: string[] }>({ selection: "", ids: [] });
  const ids = detached.selection === selection ? detached.ids : [];
  return {
    mentions: selected.filter(item => !ids.includes(item.id)),
    detach: (mention: Mention) => setDetached({ selection, ids: [...ids, mention.id] }),
  };
}
