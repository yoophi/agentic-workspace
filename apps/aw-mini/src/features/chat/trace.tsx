import { createContext, useContext, type ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import {
  Trace,
  TraceLine,
  TraceIcon,
  TraceTitle,
  TraceCollapsible,
  TraceCollapsibleTrigger,
  TraceCollapsibleContent,
} from "@/components/ui/trace";
export const ExpandedActivity = createContext(false);

export function Detail({
  title,
  icon: Icon,
  children,
  element,
}: {
  title: string;
  icon: LucideIcon;
  children: ReactNode;
  element: string;
}) {
  const defaultOpen = useContext(ExpandedActivity);
  return (
    <Trace data-element={element}>
      <TraceCollapsible defaultOpen={defaultOpen}>
        <TraceCollapsibleTrigger>
          <TraceLine>
            <TraceIcon>
              <Icon />
            </TraceIcon>
            <TraceTitle>{title}</TraceTitle>
          </TraceLine>
        </TraceCollapsibleTrigger>
        <TraceCollapsibleContent>{children}</TraceCollapsibleContent>
      </TraceCollapsible>
    </Trace>
  );
}
