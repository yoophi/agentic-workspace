import { HorizontalScrollFade } from "@/shared/ui/horizontal-scroll-fade";
import { Bot, Bug, CheckCheck, TerminalSquare, Wrench } from "lucide-react";
import { CodeBlock, CodeBlockContent } from "@/components/ui/code-block";
import { TraceLine, TraceTitle } from "@/components/ui/trace";
import { FileContent } from "./file-content";
import { Detail } from "./trace";
import { testAssertions, type ToolEvent } from "@/entities/session/timeline";

export function Terminal({ text }: { text: string }) {
  return (
    <CodeBlock data-element="Terminal" size="sm">
      <HorizontalScrollFade><CodeBlockContent wrap>
        <code>{text}</code>
      </CodeBlockContent></HorizontalScrollFade>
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
  const changes = tool.fileChanges ?? [];
  const readPath = /^(?:read(?:ing)?(?:[ _-]file)?|cat)\s/i.test(tool.title)
    ? tool.locations[0] ?? tool.title.match(/(?:read(?:ing)?(?:[ _-]file)?|cat)\s+(.+?\.[a-z0-9]+)(?:$|[:\s])/i)?.[1]
    : undefined;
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
      {tool.locations.filter(path => !changes.some(change => change.path === path)).map((path) => (
        <p key={path}>
          <code className="activity-filename">{path}</code>
        </p>
      ))}
      {changes.map((change,i)=><div key={i}>
        <code className="activity-filename">{change.path}</code>
        {!change.binary && (change.diff || change.content) && <FileContent path={change.path} diff={!!change.diff} text={change.diff || change.content || ""}/>}
      </div>)}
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
          readPath ? <FileContent path={readPath} text={tool.output}/> : <Terminal text={tool.output} />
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
