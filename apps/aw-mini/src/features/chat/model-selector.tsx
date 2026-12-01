import { ChevronDown } from "lucide-react";
import { InputGroupButton } from "@/components/ui/input-group";
import {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
} from "@/components/ui/dropdown-menu";
type Option = { id: string; label: string };
export function ModelSelector({
  label,
  options,
  value,
  onChange,
  disabled,
}: {
  label: string;
  options: Option[];
  value: string;
  onChange: (v: string) => void;
  disabled: boolean;
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        disabled={disabled}
        className={
          label === "모델" ? "mini-picker mini-model" : "mini-picker mini-agent"
        }
        aria-label={label}
        render={<InputGroupButton size="sm" />}
      >
        <span className="truncate">
          {options.find((o) => o.id === value)?.label ?? label}
        </span>
        <ChevronDown />
      </DropdownMenuTrigger>
      <DropdownMenuContent
        className="mini-picker-menu"
        align="start"
        side="top"
      >
        <DropdownMenuRadioGroup value={value} onValueChange={onChange}>
          <DropdownMenuGroup>
            <DropdownMenuLabel>{label}</DropdownMenuLabel>
            {options.map((o) => (
              <DropdownMenuRadioItem key={o.id} value={o.id} closeOnClick>
                {o.label}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuGroup>
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
