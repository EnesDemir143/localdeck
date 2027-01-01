import type { LucideIcon } from "lucide-react";
import { useId } from "react";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

/**
 * Button that explains itself when unavailable: a disabled button swallows pointer events,
 * so the tooltip hangs off a focusable wrapper and the reason is also exposed via
 * `aria-describedby`.
 */
export function ActionButton({
  label,
  name,
  icon: Icon,
  variant = "outline",
  disabled = false,
  disabledReason,
  onClick,
}: {
  label: string;
  /** Accessible name, where several buttons have the same label: "Stop web". */
  name?: string;
  icon: LucideIcon;
  variant?: "default" | "outline" | "destructive";
  disabled?: boolean;
  disabledReason?: string;
  onClick: () => void;
}) {
  const reasonId = useId();
  const explained = disabled && disabledReason !== undefined;
  const button = (
    <Button
      type="button"
      variant={variant}
      size="sm"
      disabled={disabled}
      aria-label={name}
      aria-describedby={explained ? reasonId : undefined}
      onClick={onClick}
    >
      <Icon aria-hidden />
      {label}
    </Button>
  );
  if (!explained) return button;
  return (
    <>
      <Tooltip>
        <TooltipTrigger asChild>
          <span tabIndex={0} className="inline-flex rounded-md outline-none focus-visible:ring-1 focus-visible:ring-ring/50">
            {button}
          </span>
        </TooltipTrigger>
        <TooltipContent>{disabledReason}</TooltipContent>
      </Tooltip>
      <span id={reasonId} className="sr-only">
        {disabledReason}
      </span>
    </>
  );
}
