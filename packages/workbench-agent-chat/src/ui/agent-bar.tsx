import { useId, useRef, type ReactNode } from "react";
import { agentState } from "../state.js";
import type { Agent } from "../use-agent.js";
import { Icon } from "./icon.js";

type Limit = Agent["limits"][number];

/** The plan window to summarize an agent by: the weekly one when the provider reports it. */
const mainWindow = (limit?: Limit) => limit?.windows?.find(item => item.label === "weekly") ?? limit?.windows?.[0];

function usageText(limit?: Limit) {
  return (limit?.windows ?? []).filter(item => item.usedPercent != null).map(item => {
    const used = Math.round(item.usedPercent!);
    const reset = item.resetsAt ? `, ${new Date(item.resetsAt).toLocaleString("ko-KR", { month: "numeric", day: "numeric", hour: "numeric", minute: "2-digit" })} 초기화` : "";
    return `${item.label}: ${used}% 사용, ${100 - used}% 남음${reset}`;
  });
}

function PlanUsage({ limit, ring }: { limit?: Limit; ring?: boolean }) {
  const main = mainWindow(limit);
  if (main?.usedPercent == null) return null;
  const used = Math.round(main.usedPercent);
  const label = `${main.label} 사용량 ${used}%, ${100 - used}% 남음`;
  const title = usageText(limit).join("\n");
  if (!ring) return <span className="agent-bar-usage" title={title} aria-label={label}>{main.label} {used}%</span>;
  return <span className="agent-bar-usage" title={title}>
    <svg width="18" height="18" viewBox="0 0 20 20" role="img" aria-label={label}>
      <circle cx="10" cy="10" r="7" fill="none" stroke="var(--border)" strokeWidth="3" />
      {used > 0 && <circle cx="10" cy="10" r="7" fill="none" stroke="var(--primary)" strokeWidth="3" pathLength="100" strokeDasharray={`${used} 100`} transform="rotate(-90 10 10)" />}
    </svg>{used}%
  </span>;
}

/** Status bar item: the agent connection state and the model picker. */
export function AgentBar({ agent, ring, menuEnd }: {
  agent: Agent;
  /** Draws plan usage as a ring instead of naming its window. */
  ring?: boolean;
  /** The app's own items at the end of the menu; `close` shuts it. */
  menuEnd?: (close: () => void) => ReactNode;
}) {
  // A page may show more than one bar.
  const id = useId();
  const menu = useRef<HTMLDivElement>(null);
  const tone = agent.connection === "disconnected" || !agent.agent && !agent.loading ? "off" : agent.session?.status === "busy" ? "busy" : "on";
  const model = agent.agent?.models?.find(item => item.id === agent.model)?.label;
  const limit = agent.limits.find(item => item.agentId === agent.agent?.id);
  const account = limit?.account;
  const identity = [account?.email, account?.plan, account?.organization].filter(Boolean).join(" · ");
  const percent = agent.usage?.size ? Math.round(100 * agent.usage.used / agent.usage.size) : null;
  return (
    <div className="agent-bar" role="group" aria-label="에이전트">
      <button type="button" className="agent-bar-model" popoverTarget={id} disabled={!agent.agent} aria-label="모델 선택">
        <span className="agent-dot" data-tone={tone} aria-hidden="true" />
        <span className="agent-bar-name">{model ?? agent.agent?.label ?? "에이전트"}</span>
        <Icon name="up" size={14} />
      </button>
      <span className="agent-bar-state" role="status" title={agent.error || undefined}>{agent.error ? "오류" : agentState(agent)}</span>
      {agent.usage && percent !== null && <span className="agent-bar-context" title={`이 대화의 컨텍스트 사용량 ${percent}%`}>ctx {percent}%</span>}
      <PlanUsage ring={ring} limit={limit} />
      {identity && <span className="agent-bar-account" role="img" aria-label={`계정 ${identity}`} title={identity}>{(account?.email ?? identity)[0].toUpperCase()}</span>}
      <div id={id} ref={menu} popover="auto" className="agent-menu"
        onToggle={event => { if (event.newState === "open") void agent.refreshLimits(); }}>
        {identity && <p className="agent-menu-account">{identity}</p>}
        {agent.agents.map(item => (
          <div role="group" key={item.id} aria-label={item.label}>
            <h3>{item.label}<PlanUsage ring={ring} limit={agent.limits.find(found => found.agentId === item.id)} /></h3>
            {usageText(agent.limits.find(found => found.agentId === item.id)).map(line => <p key={line} className="agent-menu-usage">{line}</p>)}
            {[{ id: "", label: "기본 모델" }, ...(item.models ?? [])].map(option => {
              const checked = agent.agent?.id === item.id && agent.model === option.id;
              return (
                <button type="button" role="menuitemradio" aria-checked={checked} key={option.id}
                  onClick={() => { agent.select({ agent: item.id, model: option.id }); menu.current?.hidePopover(); }}>
                  <span>{option.label}</span>{checked && <Icon name="check" size={15} />}
                </button>
              );
            })}
          </div>
        ))}
        {menuEnd?.(() => menu.current?.hidePopover())}
      </div>
    </div>
  );
}
