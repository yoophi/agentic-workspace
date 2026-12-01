import type { ChatSession } from "@yoophi/workbench-agent-client";
import { useMemo } from "react";
import {
  Message,
  MessageContent,
  MessageHeader,
} from "@/components/ui/message";
import { Bubble, BubbleContent } from "@/components/ui/bubble";
import { MessageScrollerItem } from "@/components/ui/message-scroller";
import {
  Item,
  ItemTitle,
  ItemContent,
  ItemActions,
} from "@/components/ui/item";
import { Button } from "@/components/ui/button";
import { timeline } from "@/entities/session/timeline";
import { Answer } from "./references";
import { Checkpoint, Progress, Reasoning } from "./progress";
export function Thread({
  session,
  onPermission,
}: {
  session: ChatSession;
  onPermission: (id: string, option: string) => void;
}) {
  const { rows } = useMemo(() => timeline(session), [session]);
  return (
    <>
      {session.historyIncomplete && (
        <p role="status">일부 대화 기록을 가져오지 못했습니다.</p>
      )}
      {rows.map((row) => (
        <MessageScrollerItem key={row.key} id={`row-${row.key}`}>
          {row.kind === "activity" ? (
            <Progress items={row.items} />
          ) : row.kind === "checkpoint" ? (
            <Checkpoint anchor={row.anchor} />
          ) : row.kind === "reasoning" ? (
            <Reasoning text={row.text} />
          ) : (
            <Message
              data-element="Message"
              align={row.kind === "user" ? "end" : "start"}
            >
              <MessageContent>
                {row.kind === "answer" && (
                  <MessageHeader>{session.agentId}</MessageHeader>
                )}
                <Bubble variant={row.kind === "user" ? "secondary" : "ghost"}>
                  <BubbleContent>
                    {row.kind === "user" ? (
                      <span className="whitespace-pre-wrap">{row.text}</span>
                    ) : (
                      <Answer text={row.text} />
                    )}
                  </BubbleContent>
                </Bubble>
              </MessageContent>
            </Message>
          )}
        </MessageScrollerItem>
      ))}
      {session.permissions.map((p) => (
        <Item variant="outline" key={p.id} data-element="Confirmation">
          <ItemContent>
            <ItemTitle>{p.title}</ItemTitle>
            {p.input != null && (
              <pre className="max-h-40 overflow-auto whitespace-pre-wrap">
                {JSON.stringify(p.input, null, 2)}
              </pre>
            )}
          </ItemContent>
          <ItemActions>
            {p.options.map((o) => (
              <Button
                size="sm"
                variant="outline"
                key={o.optionId}
                disabled={p.responding}
                onClick={() => onPermission(p.id, o.optionId)}
              >
                {o.name}
              </Button>
            ))}
          </ItemActions>
        </Item>
      ))}
    </>
  );
}
