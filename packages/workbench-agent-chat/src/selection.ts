/** The agent and model the user picked. Shared by every window of the app through localStorage. */
export type Selection = { agent: string; model: string };
type Store = Pick<Storage, "getItem" | "setItem">;

const key = (prefix: string) => `${prefix}.agent-selection`;

export function loadSelection(prefix: string, store: Store = localStorage): Selection {
  try {
    const { agent, model } = JSON.parse(store.getItem(key(prefix)) ?? "{}");
    return { agent: typeof agent === "string" ? agent : "", model: typeof model === "string" ? model : "" };
  } catch {
    return { agent: "", model: "" };
  }
}

export function saveSelection(prefix: string, selection: Selection, store: Store = localStorage) {
  store.setItem(key(prefix), JSON.stringify(selection));
}
