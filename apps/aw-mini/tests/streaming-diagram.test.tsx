// @vitest-environment happy-dom
import {act,cleanup,render} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {MarkdownText} from "@/features/chat/references";
vi.mock("@yoophi/markdown-annotation-react",()=>({MermaidDiagram:({source}:{source:string})=><svg aria-label={source}/>}));
afterEach(()=>{cleanup();vi.useRealTimers()});
it("settles burst updates once and preserves the chart when surrounding text streams",()=>{
  vi.useFakeTimers();
  const markdown=(source:string,tail="")=>["```mermaid",source,"```",tail].join("\n");
  const view=render(<MarkdownText text={markdown("flowchart LR")}/>);
  view.rerender(<MarkdownText text={markdown("flowchart LR; A-->B")}/>);
  expect(view.container.querySelector("svg")).toBeNull();
  act(()=>vi.advanceTimersByTime(250));
  const svg=view.container.querySelector("svg");
  expect(svg?.getAttribute("aria-label")?.trim()).toBe("flowchart LR; A-->B");
  view.rerender(<MarkdownText text={markdown("flowchart LR; A-->B","more text")}/>);
  expect(view.container.querySelector("svg")).toBe(svg);
});
