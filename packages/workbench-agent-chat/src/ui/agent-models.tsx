import type { Agent } from "../use-agent.js";

/** Every model of every agent in the catalog, as one radio group. `name` must differ between instances on a page. */
export function AgentModels({ agent, name }: { agent: Agent; name: string }) {
  if (!agent.agents.length) return <p className="agent-models-empty">{agent.loading ? "에이전트를 불러오는 중…" : agent.error || "사용할 수 있는 에이전트가 없습니다."}</p>;
  return (
    <div className="agent-models" role="radiogroup" aria-label="모델">
      {agent.agents.map(item => (
        <fieldset key={item.id}>
          <legend>{item.label}</legend>
          {[{ id: "", label: "기본 모델" }, ...(item.models ?? [])].map(model => (
            <label key={model.id}>
              <input type="radio" name={name} checked={agent.agent?.id === item.id && agent.model === model.id}
                onChange={() => agent.select({ agent: item.id, model: model.id })} />
              <span>{model.label}</span>
            </label>
          ))}
        </fieldset>
      ))}
    </div>
  );
}
