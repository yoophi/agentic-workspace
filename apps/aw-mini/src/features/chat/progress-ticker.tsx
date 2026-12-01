import { useEffect, useMemo, useState } from "react";
import { fromMarkdown } from "mdast-util-from-markdown";
import type { ChatEvent } from "@yoophi/workbench-agent-client";
import { TraceTitle } from "@/components/ui/trace";

type TextNode = {
  type: string;
  value?: string;
  alt?: string | null;
  children?: TextNode[];
};

function plainText(node: TextNode): string {
  if (node.type === "html" || node.type === "definition") return "";
  if (node.type === "break") return " ";
  if (node.children) {
    const separator = ["root", "list", "listItem", "blockquote"].includes(node.type) ? " " : "";
    return node.children.map(plainText).join(separator);
  }
  return node.value ?? node.alt ?? "";
}

function latestProgress(events: readonly ChatEvent[]) {
  for (let i = events.length - 1; i >= 0; i--) {
    const { event, sequence } = events[i];
    if (event.type === "userMessage") break;
    if (event.type !== "thought") continue;
    let start = i;
    while (start > 0 && events[start - 1].event.type === "thought") start--;
    const source = events.slice(start, i + 1).map(({event}) => event.type === "thought" ? event.text : "").join("");
    const text = plainText(fromMarkdown(source)).replace(/\s+/g, " ").trim();
    return text ? { start: events[start].sequence, sequence, text } : undefined;
  }
}

// A new chunk extends the current line's dwell time. Other session updates do not.
export function ProgressTicker({ events }: { events: readonly ChatEvent[] }) {
  const progress = useMemo(() => latestProgress(events), [events]);
  const sequence = progress?.sequence;
  const [leaving, setLeaving] = useState<number>();
  const [expired, setExpired] = useState<number>();
  useEffect(() => {
    if (sequence === undefined) return;
    const exit = window.setTimeout(() => setLeaving(sequence), 3600);
    const clear = window.setTimeout(() => setExpired(sequence), 4000);
    return () => { window.clearTimeout(exit); window.clearTimeout(clear); };
  }, [sequence]);

  if (!progress || progress.sequence === expired) return null;
  return <span className="progress-ticker" data-element="Reasoning">
    <TraceTitle key={progress.start} className="progress-ticker-line" data-leaving={leaving === sequence}>
      {progress.text}
    </TraceTitle>
  </span>;
}
