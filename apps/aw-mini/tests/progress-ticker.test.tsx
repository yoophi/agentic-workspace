// @vitest-environment happy-dom
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { ChatEvent } from "@yoophi/workbench-agent-client";
import { ProgressTicker } from "@/features/chat/progress-ticker";

afterEach(() => { cleanup(); vi.useRealTimers(); });

it("joins streamed Markdown as plain text and exits upward once after the last chunk", () => {
  vi.useFakeTimers();
  const events: ChatEvent[] = [{sequence: 1, event: {type: "thought", text: "**파일"}}];
  const view = render(<ProgressTicker events={events}/>);
  act(() => vi.advanceTimersByTime(3000));
  events.push({sequence: 2, event: {type: "thought", text: " 확인**\n\n[문서](https://example.org) 읽는 중"}});
  view.rerender(<ProgressTicker events={[...events]}/>);
  expect(view.container.textContent).toBe("파일 확인 문서 읽는 중");
  expect(view.container.querySelector("strong, a")).toBeNull();
  act(() => vi.advanceTimersByTime(3600));
  expect(view.container.querySelector('[data-leaving="true"]')).toBeTruthy();
  act(() => vi.advanceTimersByTime(400));
  events.push({sequence: 3, event: {type:"usage", used:20,size:100}});
  view.rerender(<ProgressTicker events={[...events]}/>);
  expect(view.container.textContent).toBe("");
});

it("clears a previous turn's ticker immediately on a new prompt", () => {
  const events: ChatEvent[] = [{sequence: 1, event: {type:"thought",text:"이전 작업"}}];
  const view = render(<ProgressTicker events={events}/>);
  view.rerender(<ProgressTicker events={[...events,{sequence:2,event:{type:"userMessage",text:"다음 작업"}}]}/>);
  expect(view.container.textContent).toBe("");
});
