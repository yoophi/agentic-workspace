import { expect, test } from "vitest";
import { readMessage, withMentions } from "./message.js";

const intro = '[fluffy-mind] 창 "main"의 문서입니다.\n\n';

test("an attachment goes on the first line and reads back", () => {
  const mention = { kind: "node", id: "n-7", title: 'A "quoted"\ntitle' };
  const sent = withMentions("설명해주세요", [{ id: mention.id, title: mention.title }]);
  expect(sent).toBe('@node#n-7 "A \\"quoted\\"\\ntitle"\n\n설명해주세요');
  expect(readMessage(sent)).toEqual({ text: "설명해주세요", mentions: [mention] });
  expect(readMessage(intro + sent, intro)).toEqual({ text: "설명해주세요", mentions: [mention] });
  expect(readMessage(intro + sent, /^\[fluffy-mind\][^\n]*\n\n/)).toEqual({ text: "설명해주세요", mentions: [mention] });
});

test("several attachments take one line each and keep their kind", () => {
  const mentions = [{ kind: "node", id: "T-1", title: "설계" }, { kind: "note", id: "T-2", title: "구현" }];
  const sent = withMentions("순서를 바꿔 주세요", mentions);
  expect(sent).toBe('@node#T-1 "설계"\n@note#T-2 "구현"\n\n순서를 바꿔 주세요');
  expect(readMessage(sent)).toEqual({ text: "순서를 바꿔 주세요", mentions });
});

test("a message without an attachment is left as typed", () => {
  expect(withMentions("hi", [])).toBe("hi");
  expect(readMessage(intro + "hi", intro)).toEqual({ text: "hi", mentions: [] });
  expect(readMessage("@node#x not a title\n\nhi")).toEqual({ text: "@node#x not a title\n\nhi", mentions: [] });
  expect(readMessage('@node#x "title"\nhi')).toEqual({ text: '@node#x "title"\nhi', mentions: [] });
});
