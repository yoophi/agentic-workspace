import { assert, test } from "vitest";
import { separateDirectives } from "./directives.js";

const block = (text: string) => `\n\n\`\`\`directive\n${text}\n\`\`\`\n\n`;

test("a directive is taken out of the sentence it is stuck to", () => {
  assert.strictEqual(separateDirectives('확인합니다.::browser-complete{title="Checked {all} \\"viewers\\""}::browser-complete{title="Two"}끝'),
    `확인합니다.${block('Checked {all} "viewers"')}${block("Two")}끝`);
});

test("one without a title is shown whole, and a comment keeps its body", () => {
  assert.strictEqual(separateDirectives('::git-stage{cwd="/a"}'), block('::git-stage{cwd="/a"}'));
  assert.strictEqual(separateDirectives('::code-comment{title="Bug" body="Why" start=3}'), block("Bug\nWhy"));
});

test("code and other text with colons stay as they are", () => {
  for (const text of ['`::a{title="x"}`', '```\n::a{title="x"}\n```', "std::vector{size=1}", "::before { color: red }", '::a{title="unfin']) {
    assert.strictEqual(separateDirectives(text), text);
  }
});
