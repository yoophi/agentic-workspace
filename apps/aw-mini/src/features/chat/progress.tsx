import {
  Activity as ActivityIcon,
  Bookmark,
  Check,
  Circle,
  ListChecks,
} from "lucide-react";
import { Marker, MarkerContent } from "@/components/ui/marker";
import { Button } from "@/components/ui/button";
import { TraceLine, TraceTitle, TraceIcon } from "@/components/ui/trace";
import type { Activity } from "@/entities/session/timeline";
import { Detail, ExpandedActivity } from "./trace";
import {
  CommandResult,
  ErrorOutput,
  ToolResult,
  Terminal,
} from "./tool-result";

export function Progress({ items, showAll = false }: { items: Activity[]; showAll?: boolean }) {
  const visible = showAll ? items : items.slice(0, 3);
  return (
    <ExpandedActivity.Provider key={showAll ? "all" : "preview"} value={true}>
    <Detail
      element="Chain of Thought"
      title={`작업 기록 ${items.length}건`}
      icon={ActivityIcon}
    >
      {visible.map((item, i) => {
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
      {!showAll && items.length >= 3 && <div aria-label="전체 작업 기록 보기에서 확인">...</div>}
    </Detail>
    </ExpandedActivity.Provider>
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
