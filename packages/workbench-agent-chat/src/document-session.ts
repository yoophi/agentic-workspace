/** Which agent session belongs to which document, so reopening a document continues its conversation. */
export type DocumentSession = { agent: string; session: string };
type Store = Pick<Storage, "getItem" | "setItem">;

const key = (prefix: string) => `${prefix}.agent-sessions`;

function read(prefix: string, store: Store): Record<string, DocumentSession> {
  try {
    const value = JSON.parse(store.getItem(key(prefix)) ?? "{}");
    return value && typeof value === "object" && !Array.isArray(value) ? value : {};
  } catch {
    return {};
  }
}

/** The session last used for the document known by `sessionKey`. */
export function documentSession(prefix: string, sessionKey: string, store: Store = localStorage): DocumentSession | null {
  const found = read(prefix, store)[sessionKey];
  return typeof found?.agent === "string" && typeof found.session === "string" ? found : null;
}

/** Binds the document to a session, replacing an earlier one. */
export function bindDocumentSession(prefix: string, sessionKey: string, session: DocumentSession, store: Store = localStorage) {
  store.setItem(key(prefix), JSON.stringify({ ...read(prefix, store), [sessionKey]: session }));
}
