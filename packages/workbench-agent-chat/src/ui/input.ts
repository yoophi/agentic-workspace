import { useLayoutEffect, type KeyboardEvent, type RefObject } from "react";

/** Grows a text box with its text, up to the CSS max-height: the macOS webview has no `field-sizing: content`. */
export function useAutosize(input: RefObject<HTMLTextAreaElement | null>, text: string) {
  useLayoutEffect(() => {
    const box = input.current;
    if (!box) return;
    box.style.height = "auto";
    box.style.height = `${box.scrollHeight}px`;
  }, [text]);
}

/** An `onKeyDown` handler: Enter sends, Shift+Enter breaks the line. */
export const sendOnEnter = (send: () => void) => (event: KeyboardEvent) => {
  // Enter also confirms a Korean IME composition; that Enter must not send.
  if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return;
  event.preventDefault();
  send();
};
