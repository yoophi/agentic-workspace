// @vitest-environment jsdom
// The shared package has no DOM test dependencies, so its components are tested here, in a workspace app that has them.
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"

import { agentState, useGeneration, type Agent, type Mention } from "@yoophi/workbench-agent-chat"
import { AgentBar, AgentChat, AgentThread, useMentions } from "@yoophi/workbench-agent-chat/ui"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let root: Root | undefined
function render(node: ReactNode) {
  root ??= createRoot(document.body.appendChild(document.createElement("div")))
  act(() => root!.render(node))
}
afterEach(() => {
  act(() => root?.unmount())
  root = undefined
  document.body.replaceChildren()
})

const find = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector)
const button = (name: string) => [...document.querySelectorAll("button")].find(item => (item.getAttribute("aria-label") ?? item.textContent) === name)
const click = (name: string) => act(async () => button(name)!.click())
const box = () => find<HTMLTextAreaElement>("textarea")!
const type = (text: string) => act(async () => {
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!.call(box(), text)
  box().dispatchEvent(new Event("input", { bubbles: true }))
})
const press = (init: KeyboardEventInit) => act(async () => { box().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true, ...init })) })

const event = (sequence: number, value: object) => ({ sequence, event: value })

function fakeAgent(over: object = {}) {
  const claude = { id: "claude-code", label: "Claude", models: [{ id: "opus", label: "Opus" }] }
  return {
    agents: [claude], agent: claude, model: "", limits: [], queue: [], asking: [], loading: false, error: "",
    connection: "connected", mcpUnavailable: false, resumeFailure: "", usage: undefined,
    session: {
      id: "run", agentId: "claude-code", status: "busy", permissions: [],
      events: [
        event(1, { type: "userMessage", text: '[app] note\n\n@node#a "Root"\n\nhello' }),
        event(2, { type: "tool", toolCallId: "t", status: "completed", title: "Read", output: "file", locations: [] }),
        event(3, { type: "agentMessage", text: "answer" }),
      ],
    },
    submit: vi.fn(async () => true), stop: vi.fn(), select: vi.fn(), respondPermission: vi.fn(), refreshLimits: vi.fn(async () => {}),
    ...over,
  } as unknown as Agent & { submit: ReturnType<typeof vi.fn>; stop: ReturnType<typeof vi.fn> }
}

const answer = (text: string) => <article>{text}</article>

it("shows the conversation without the intro, with attachments and optional tool calls", async () => {
  const agent = fakeAgent()
  render(<AgentThread agent={agent} answer={answer} intro={/^\[app\][^\n]*\n\n/} />)
  expect(find(".agent-message-user")!.textContent).toBe("Roothello")
  expect(find("article")!.textContent).toBe("answer")
  expect(find(".agent-tools")).toBeNull()
  render(<AgentThread agent={agent} answer={answer} showTools />)
  expect(find(".agent-tools")!.textContent).toContain("Read")
  await click("중단")
  expect(agent.stop).toHaveBeenCalled()
})

it("answers a permission request", async () => {
  const agent = fakeAgent({ asking: [{ id: "p", title: "Run ls", options: [{ optionId: "yes", name: "허용", kind: "allow_once" }] }] })
  render(<AgentThread agent={agent} answer={answer} />)
  await click("허용")
  expect(agent.respondPermission).toHaveBeenCalledWith("p", "yes")
  expect(button("중단")).toBeUndefined()
})

const selected: Mention[] = [{ id: "a", title: "Root" }, { id: "b", title: "Leaf" }]
function Chat({ agent, restore }: { agent: Agent; restore: () => void }) {
  const { mentions, detach } = useMentions(selected)
  return <AgentChat agent={agent} answer={answer} mentions={mentions} detach={detach} takeMentions={() => restore} placeholder="물어보세요" />
}

it("sends on Enter but not while an IME composes, and leaves out a removed attachment", async () => {
  const agent = fakeAgent()
  render(<Chat agent={agent} restore={() => {}} />)
  await click("Leaf 첨부 빼기")
  await type(" 안녕 ")
  await press({ isComposing: true })
  await press({ shiftKey: true })
  expect(agent.submit).not.toHaveBeenCalled()
  await press({})
  expect(agent.submit).toHaveBeenCalledWith("안녕", [selected[0]])
  expect(box().value).toBe("")
})

it("puts the draft and the attachments back when sending fails", async () => {
  const restore = vi.fn()
  render(<Chat agent={fakeAgent({ submit: vi.fn(async () => false) })} restore={restore} />)
  await type("다시")
  await press({})
  expect(box().value).toBe("다시")
  expect(restore).toHaveBeenCalled()
})

it("names the state and offers every model", () => {
  const agent = fakeAgent()
  render(<AgentBar agent={agent} menuEnd={() => <button type="button">설정</button>} />)
  expect(find("[role=status]")!.textContent).toBe("응답 중")
  expect(button("Opus")).toBeTruthy()
  expect(button("설정")).toBeTruthy()
  expect(agentState({ ...agent, connection: "reconnecting" })).toBe("서버 재연결 중")
})

it("starts the agent over only when the document changes", () => {
  const seen: number[] = []
  function Probe({ id }: { id: string | null }) { seen.push(useGeneration(id)); return null }
  for (const id of [null, "a", "a", "b"]) render(<Probe id={id} />)
  expect([...new Set(seen)]).toEqual([0, 1, 2])
  expect(seen[seen.length - 1]).toBe(2)
})
