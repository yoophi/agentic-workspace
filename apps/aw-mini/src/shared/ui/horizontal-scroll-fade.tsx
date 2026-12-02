import { useLayoutEffect, useRef, type ReactElement } from "react";

/** The single child owns native scrolling. The two veils stay at its viewport edges. */
export function HorizontalScrollFade({ children }: { children: ReactElement }) {
  const wrapper = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const frame = wrapper.current;
    const viewport = frame?.firstElementChild;
    if (!frame || !(viewport instanceof HTMLElement)) return;

    function measure() {
      if (!frame || !(viewport instanceof HTMLElement)) return;
      const overflow = viewport.scrollWidth - viewport.clientWidth;
      const left = getComputedStyle(viewport).direction === "rtl"
        ? overflow + viewport.scrollLeft
        : viewport.scrollLeft;
      frame.toggleAttribute("data-fade-left", overflow > 1 && left > 1);
      frame.toggleAttribute("data-fade-right", overflow > 1 && overflow - left > 1);
    }

    const resize = new ResizeObserver(measure);
    resize.observe(viewport);
    if (viewport.firstElementChild) resize.observe(viewport.firstElementChild);
    const content = new MutationObserver(measure);
    content.observe(viewport, { childList: true, characterData: true, subtree: true });
    viewport.addEventListener("scroll", measure, { passive: true });
    measure();
    return () => {
      resize.disconnect();
      content.disconnect();
      viewport.removeEventListener("scroll", measure);
    };
  }, []);
  return <div className="horizontal-scroll-fade" ref={wrapper}>{children}</div>;
}
