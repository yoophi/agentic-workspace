const code = /(```[\s\S]*?(?:```|$)|`[^`\n]*`)/;
const directive = /(?<![\w:])::[a-z][\w-]*\{(\s*[\w-]+=(?:[^}"]|"(?:[^"\\]|\\.)*")*)\}/g;

/**
 * Codex reports its steps inside an answer, as in `::browser-complete{title="Opened the page"}`, often with no
 * space around them. Each becomes a code block marked `directive`, which is shown apart from the answer.
 */
export function separateDirectives(text: string) {
  return text.split(code).map((part, index) => index % 2 ? part : part.replace(directive, (whole, attributes: string) => {
    const value = (name: string) => new RegExp(`(?:^|\\s)${name}="((?:[^"\\\\]|\\\\.)*)"`).exec(attributes)?.[1].replace(/\\(.)/g, "$1");
    const shown = [value("title"), value("body")].filter(Boolean).join("\n") || whole;
    return `\n\n\`\`\`directive\n${shown}\n\`\`\`\n\n`;
  })).join("");
}
