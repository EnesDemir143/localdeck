import { CircleArrowUp } from "lucide-react";
import { Popover } from "radix-ui";
import { useRef } from "react";
import { cn } from "@/lib/utils";
import { useUpdateStore } from "@/stores/update-store";
import type { UpdateStatus } from "@/types";
import { UpdateDetails } from "./update-details";
import { isOffered, percentDone } from "./update-model";

/** The chip's words, and the one fact beside them. */
function chipText(status: UpdateStatus): { label: string; fact: string | null } {
  switch (status.phase) {
    case "downloading": {
      const percent = percentDone(status);
      return { label: "Downloading…", fact: percent === null ? null : `${percent}%` };
    }
    case "verifying":
      return { label: "Verifying…", fact: null };
    case "ready":
      return { label: "Update ready", fact: status.version };
    case "failed":
      return { label: "Update failed", fact: status.version };
    case "checking":
      return { label: "Checking…", fact: null };
    default:
      return { label: "Update available", fact: status.version };
  }
}

/**
 * A row of the sidebar's places, only there while a newer version is offered or being installed. Its
 * card floats beside the sidebar, so the project list keeps its room in a small window.
 */
export function UpdateChip({ className }: { className?: string }) {
  const status = useUpdateStore((state) => state.status);
  const trigger = useRef<HTMLButtonElement>(null);
  if (!status || !isOffered(status)) return null;
  const { label, fact } = chipText(status);
  return (
    <li>
      <Popover.Root>
        <Popover.Trigger ref={trigger} className={cn(className, "w-full bg-secondary aria-expanded:bg-accent")}>
          <CircleArrowUp aria-hidden className="mx-0.5 size-4 shrink-0 text-link" />
          <span className="truncate">{label}</span>
          {fact && " "}
          {fact && <span className="ml-auto truncate text-xs text-muted-foreground tabular-nums">{fact}</span>}
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            aria-label="Update"
            side="right"
            align="end"
            sideOffset={8}
            collisionPadding={8}
            // The card itself, not its first button: Enter must not start anything by accident.
            onOpenAutoFocus={(event) => {
              event.preventDefault();
              (event.currentTarget as HTMLElement).focus();
            }}
            onCloseAutoFocus={(event) => {
              if (trigger.current) return;
              // Skipped: the chip is gone. Settings, the sidebar's last row, still has this version.
              event.preventDefault();
              [...document.querySelectorAll<HTMLElement>("nav a")].at(-1)?.focus();
            }}
            className="glass-float z-50 max-h-(--radix-popover-content-available-height) w-80 origin-(--radix-popover-content-transform-origin) overflow-y-auto rounded-xl p-3.5 text-sm text-popover-foreground outline-none duration-100 data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95 data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95 motion-reduce:animate-none!"
          >
            <UpdateDetails status={status} />
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
    </li>
  );
}
