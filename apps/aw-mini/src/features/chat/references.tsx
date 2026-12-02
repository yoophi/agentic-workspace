import { HorizontalScrollFade } from "@/shared/ui/horizontal-scroll-fade";
import { useEffect, useState } from "react";
import { MermaidDiagram } from "@yoophi/markdown-annotation-react";
import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { File, Folder, Globe } from "lucide-react";
import {
  HoverCard,
  HoverCardContent,
  HoverCardTrigger,
} from "@/components/ui/hover-card";
import { Progress } from "@/components/ui/progress";
import { Button } from "@/components/ui/button";
import {
  Collapsible,
  CollapsibleTrigger,
  CollapsibleContent,
} from "@/components/ui/collapsible";
import { listFolder, type Entry } from "@/entities/session/workspace";
import { Detail } from "./trace";
function http(url: string | undefined): url is string {
  return !!url && /^https?:\/\//i.test(url);
}
export function Answer({ text }: { text: string }) {
  const links = [
    ...new Set(
      text
        .match(/https?:\/\/[^\s<>)\]]+/g)
        ?.map((x) => x.replace(/[.,;!?]+$/, "")),
    ),
  ];
  return (
    <div className="answer">
      <MarkdownText text={text} />
      {links.length > 0 && (
        <Detail
          title={`참조 링크 ${links.length}개`}
          element="Sources"
          icon={Globe}
        >
          {links.map((url) => (
            <a
              className="block break-all"
              key={url}
              href={url}
              target="_blank"
              rel="noreferrer"
            >
              {url}
            </a>
          ))}
        </Detail>
      )}
    </div>
  );
}
// Keep the component types stable across token updates so React preserves diagram instances.
const markdownComponents: Components = {
        pre: ({ node, children }) => {
          const code = node?.children[0];
          if (code?.type === "element" && code.tagName === "code" &&
              Array.isArray(code.properties.className) && code.properties.className.includes("language-mermaid")) {
            const source = code.children.map(part => part.type === "text" ? part.value : "").join("");
            return <StreamingDiagram blockId={String(node?.position?.start.offset ?? 0)} source={source}/>;
          }
          return <HorizontalScrollFade><pre>{children}</pre></HorizontalScrollFade>;
        },
        table: ({ children }) => (
          <HorizontalScrollFade><div className="table-scroll">
            <table>{children}</table>
          </div></HorizontalScrollFade>
        ),
        img: ({ alt }) => <span>{alt}</span>,
        a: ({ href, children }) =>
          http(href) ? (
            <HoverCard>
              <HoverCardTrigger
                data-element="Inline Citation"
                render={<a href={href} target="_blank" rel="noreferrer" />}
              >
                {children}
              </HoverCardTrigger>
              <HoverCardContent>{href}</HoverCardContent>
            </HoverCard>
          ) : (
            <span>{children}</span>
          ),
};
const remarkPlugins = [remarkGfm];

function StreamingDiagram({blockId, source}:{blockId:string;source:string}) {
  const [settled, setSettled] = useState("");
  useEffect(() => {
    const timer = window.setTimeout(() => setSettled(source), 250);
    return () => window.clearTimeout(timer);
  }, [source]);
  return settled ? <MermaidDiagram blockId={blockId} source={settled}/> : <span role="status">차트 작성 중…</span>;
}
export function MarkdownText({ text }: { text: string }) {
  return <Markdown remarkPlugins={remarkPlugins} components={markdownComponents}>{text}</Markdown>;
}
export function Context({ used, size }: { used: number; size: number }) {
  return (
    <HoverCard>
      <HoverCardTrigger
        data-element="Context"
        render={<Button variant="ghost" size="xs" />}
      >
        컨텍스트{" "}
        {size > 0
          ? Math.round((used / size) * 100) + "%"
          : used.toLocaleString()}
      </HoverCardTrigger>
      <HoverCardContent>
        {used.toLocaleString()} 토큰 사용
        {size > 0 && (
          <>
            {" "}
            / {size.toLocaleString()}
            <Progress
              value={Math.min(100, (used / size) * 100)}
              aria-label="컨텍스트 사용량"
            />
          </>
        )}
      </HoverCardContent>
    </HoverCard>
  );
}
export function FileTree({
  relative = "",
  onFile,
}: {
  relative?: string;
  onFile: (path: string) => void;
}) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    listFolder(relative).then(
      (list) => {
        if (active) setEntries(list);
      },
      (e) => {
        if (active) setError(String(e));
      },
    );
    return () => {
      active = false;
    };
  }, [relative]);
  return (
    <div data-element="File Tree" className="pl-2">
      {error && <p role="alert">{error}</p>}
      {entries.map((entry) =>
        entry.directory ? (
          <Directory key={entry.path} path={entry.path} onFile={onFile} />
        ) : (
          <Button
            key={entry.path}
            className="flex"
            size="sm"
            variant="ghost"
            onClick={() => onFile(entry.path)}
          >
            <File />
            {entry.path.split("/").at(-1)}
          </Button>
        ),
      )}
    </div>
  );
}
function Directory({
  path,
  onFile,
}: {
  path: string;
  onFile: (p: string) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <Collapsible open={open} onOpenChange={setOpen}>
      <CollapsibleTrigger render={<Button size="sm" variant="ghost" />}>
        <Folder />
        {path.split("/").at(-1)}
      </CollapsibleTrigger>
      <CollapsibleContent>
        {open && <FileTree relative={path} onFile={onFile} />}
      </CollapsibleContent>
    </Collapsible>
  );
}
