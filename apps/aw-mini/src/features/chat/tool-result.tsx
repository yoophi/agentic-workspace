import { Bot, Bug, CheckCheck, TerminalSquare, Wrench } from "lucide-react";
import { CodeBlock, CodeBlockContent } from "@/components/ui/code-block";
import { TraceLine, TraceTitle } from "@/components/ui/trace";
import { Detail } from "./trace";
import { testAssertions, type ToolEvent } from "@/entities/session/timeline";

export function Terminal({ text }: { text: string }) {
  return (
    <CodeBlock data-element="Terminal" size="sm">
      <CodeBlockContent wrap>
        <code>{text}</code>
      </CodeBlockContent>
    </CodeBlock>
  );
}
export function ErrorOutput({ text }: { text: string }) {
  const frames = text
    .split("\n")
    .filter((line) => /^\s*(at |File ".+", line |\d+:\s)/.test(line));
  return frames.length ? (
    <Detail title={text.split("\n")[0]} icon={Bug} element="Stack Trace">
      <Terminal text={frames.join("\n")} />
    </Detail>
  ) : (
    <Terminal text={text} />
  );
}
export function ToolResult({ tool }: { tool: ToolEvent }) {
  const tests = testAssertions(tool.output);
  const delegated = /\b(spawn_agent|subagent|delegate_task|agent task)\b/i.test(
    tool.title,
  );
  return (
    <Detail
      title={[tool.title, tool.status].filter(Boolean).join(" · ")}
      icon={Wrench}
      element="Tool"
    >
      {tool.locations.map((path) => (
        <p key={path}>
          <code className="activity-filename">{path}</code>
        </p>
      ))}
      {delegated && (
        <Detail title={tool.title} icon={Bot} element="Subagent">
          <p>{tool.status}</p>
        </Detail>
      )}
      {tests.length ? (
        <Detail
          title={`테스트 ${tests.length}개`}
          icon={CheckCheck}
          element="Test Results"
        >
          {tests.map((t, i) => (
            <TraceLine
              key={i}
              status={t.status === "failed" ? "error" : undefined}
            >
              <TraceTitle>
                {t.title} · {t.status}
              </TraceTitle>
            </TraceLine>
          ))}
        </Detail>
      ) : tool.output ? (
        tool.status === "failed" ? (
          <ErrorOutput text={tool.output} />
        ) : (
          <Terminal text={tool.output} />
        )
      ) : null}
    </Detail>
  );
}
export function CommandResult({
  title,
  text,
}: {
  title: string;
  text: string;
}) {
  return (
    <Detail title={title} icon={TerminalSquare} element="Tool">
      <Terminal text={text} />
    </Detail>
  );
}
