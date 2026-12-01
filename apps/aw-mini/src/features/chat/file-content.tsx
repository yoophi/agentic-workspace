import { HorizontalScrollFade } from "@/shared/ui/horizontal-scroll-fade";
import { CodeBlock, CodeBlockContent, CodeBlockLine } from "@/components/ui/code-block";
import { useHighlightedCode } from "@/shared/hooks/use-highlighted-code";

export function FileContent({path,text,diff=false}:{path:string;text:string;diff?:boolean}) {
  const extension = path.replace(/:\d+(?::\d+)?$/, "").split(".").at(-1)?.toLowerCase() ?? "";
  const language = diff ? "diff" : extension;
  const lines = useHighlightedCode(text, language);
  return <CodeBlock size="sm" data-language={language}>
    <HorizontalScrollFade><CodeBlockContent>{lines.map((line,index)=><CodeBlockLine key={index}>{line}</CodeBlockLine>)}</CodeBlockContent></HorizontalScrollFade>
  </CodeBlock>;
}
