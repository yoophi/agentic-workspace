import {
  Activity as ActivityIcon,
  Bookmark,
  Brain,
  Check,
  Circle,
  ListChecks,
} from "lucide-react";
import { Marker, MarkerContent } from "@/components/ui/marker";
import { Button } from "@/components/ui/button";
import { TraceLine, TraceTitle, TraceIcon } from "@/components/ui/trace";
import type { Activity } from "@/entities/session/timeline";
import { MarkdownText } from "./references";
import { Detail } from "./trace";
import {
  CommandResult,
  ErrorOutput,
  ToolResult,
  Terminal,
} from "./tool-result";

export function Progress({ items }: { items: Activity[] }) {
  return (
    <Detail
      element="Chain of Thought"
      title={`작업 기록 ${items.length}건`}
      icon={ActivityIcon}
    >
      {items.map((item, i) => {
        switch (item.type) {
          case "tool":
            return <ToolResult key={i} tool={item} />;
          case "terminal":
            return (
              <CommandResult
                key={i}
                title={item.operation}
                text={item.message}
              />
            );
          case "plan":
            return (
              <Detail
                key={i}
                element="Plan"
                title="작업 계획"
                icon={ListChecks}
              >
                {item.entries.map((entry, j) => (
                  <TraceLine key={j} data-element="Task">
                    <TraceIcon>
                      {entry.status === "completed" ? <Check /> : <Circle />}
                    </TraceIcon>
                    <TraceTitle>
                      {entry.content} · {entry.status}
                    </TraceTitle>
                  </TraceLine>
                ))}
              </Detail>
            );
          case "fileSystem":
            return <code key={i} className="block">{item.operation} <span className="activity-filename">{item.path}</span></code>;
          default:
            return <ErrorOutput key={i} text={item.message} />;
        }
      })}
    </Detail>
  );
}
export function Reasoning({ text }: { text: string }) {
  return (
    <Detail element="Reasoning" title="에이전트 진행 설명" icon={Brain}>
      <div className="answer">
        <MarkdownText text={text.replace(/^(?:[ \t]*\r?\n)+/, "")} />
      </div>
    </Detail>
  );
}
export function Checkpoint({ anchor }: { anchor: number }) {
  return (
    <Marker data-element="Checkpoint">
      <MarkerContent>
        <Button
          size="xs"
          variant="ghost"
          onClick={() =>
            document
              .getElementById(`row-${anchor}`)
              ?.scrollIntoView({ block: "center" })
          }
        >
          <Bookmark />이 요청으로 이동
        </Button>
      </MarkerContent>
    </Marker>
  );
}
