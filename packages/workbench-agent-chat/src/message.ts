/** Something the user attached to a message, such as a selected node. `kind` defaults to `node`. */
export type Mention = { id: string; title: string; kind?: string };

const line = /^@(\w+)#(\S+) (".*")\n/;

/** The text sent to the agent: each attachment on its own line (`@node#<id> "<title>"`), then what the user typed. */
export const withMentions = (text: string, mentions: readonly Mention[]) =>
  mentions.length ? `${mentions.map(item => `@${item.kind ?? "node"}#${item.id} ${JSON.stringify(item.title)}`).join("\n")}\n\n${text}` : text;

/**
 * A sent message split back into what the user typed and what was attached.
 * `intro` matches the note a session's first message began with; a pattern covers notes that differ between app runs.
 */
export function readMessage(sent: string, intro: string | RegExp = ""): { text: string; mentions: Mention[] } {
  const typed = typeof intro !== "string" ? sent.replace(intro, "") : intro && sent.startsWith(intro) ? sent.slice(intro.length) : sent;
  const mentions: Mention[] = [];
  let rest = typed;
  try {
    for (let found = line.exec(rest); found; found = line.exec(rest)) {
      mentions.push({ kind: found[1], id: found[2], title: JSON.parse(found[3]) });
      rest = rest.slice(found[0].length);
    }
  } catch {
    return { text: typed, mentions: [] };
  }
  // The attachment lines end with a blank line; without it this was typed, not attached.
  return mentions.length && rest.startsWith("\n") ? { text: rest.slice(1), mentions } : { text: typed, mentions: [] };
}
