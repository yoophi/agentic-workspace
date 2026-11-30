import { Button, buttonVariants } from "@/components/ui/button"
import { cn } from "@/lib/utils"
import { type VariantProps } from "class-variance-authority"
import { ChevronDown } from "lucide-react"
import { useStickToBottomContext } from "use-stick-to-bottom"

export type ScrollButtonProps = {
  className?: string
  variant?: VariantProps<typeof buttonVariants>["variant"]
  size?: VariantProps<typeof buttonVariants>["size"]
} & React.ButtonHTMLAttributes<HTMLButtonElement>

function ScrollButton(props: ScrollButtonProps & { follow?: { isAtBottom: boolean; scrollToBottom: () => void } }) {
  const { follow, ...button } = props
  return follow ? <ScrollButtonView {...button} {...follow} /> : <ContextScrollButton {...button} />
}

function ContextScrollButton(props: ScrollButtonProps) {
  const { isAtBottom, scrollToBottom } = useStickToBottomContext()
  return <ScrollButtonView {...props} isAtBottom={isAtBottom} scrollToBottom={() => scrollToBottom()} />
}

function ScrollButtonView({
  isAtBottom,
  scrollToBottom,
  className,
  variant = "outline",
  size = "sm",
  ...props
}: ScrollButtonProps & { isAtBottom: boolean; scrollToBottom: () => void }) {

  return (
    <Button
      variant={variant}
      size={size}
      className={cn(
        "h-10 w-10 rounded-full transition-all duration-150 ease-out",
        !isAtBottom
          ? "translate-y-0 scale-100 opacity-100"
          : "pointer-events-none translate-y-4 scale-95 opacity-0",
        className
      )}
      onClick={() => scrollToBottom()}
      {...props}
    >
      <ChevronDown className="h-5 w-5" />
    </Button>
  )
}

export { ScrollButton }
