import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

/** What the arrow keys move between; a row's quick actions are reached with Tab. */
export const ITEM = "[data-tray-item]:not(:disabled)";

export function TraySection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="pb-1.5">
      <h2 className="px-2 pt-1.5 pb-1 text-xs font-medium text-muted-foreground">{title}</h2>
      <ul>{children}</ul>
    </section>
  );
}

export function QuickAction({ label, icon: Icon, onClick }: { label: string; icon: LucideIcon; onClick: () => void }) {
  return (
    <Button type="button" variant="ghost" size="icon-xs" aria-label={label} title={label} onClick={onClick}>
      <Icon />
    </Button>
  );
}

/**
 * One line of a list. The whole row is a button that opens its page in the main window. At the right
 * end stands the open question, or what is being done, or else `note`, which makes room for
 * `actions` under the pointer or the keyboard.
 */
export function TrayRow({
  lead,
  children,
  title,
  detail,
  note,
  actions,
  actionsVisible = false,
  busy,
  question,
  onOpen,
  className,
}: {
  lead?: ReactNode;
  children: ReactNode;
  title: string;
  /** A second line. */
  detail?: ReactNode;
  note?: ReactNode;
  actions?: ReactNode;
  /** Shows the actions at all times, for a row that is there to be acted on. */
  actionsVisible?: boolean;
  busy?: string;
  question?: ReactNode;
  onOpen: () => void;
  className?: string;
}) {
  return (
    <div
      className={cn(
        "group/row relative flex min-h-8 items-center gap-2 rounded-lg px-2 hover:bg-accent has-focus-visible:bg-accent",
        className,
      )}
    >
      {lead}
      <div className="min-w-0 flex-1">
        <button
          type="button"
          data-tray-item
          title={title}
          className="block w-full truncate text-left font-medium outline-none after:absolute after:inset-0"
          onClick={onOpen}
        >
          {children}
        </button>
        {detail}
      </div>
      {question ||
        (busy !== undefined ? (
          <span role="status" className="shrink-0 text-xs text-muted-foreground">
            {busy}
          </span>
        ) : (
          <>
            {note && (
              <div
                className={cn(
                  "flex max-w-28 min-w-0 shrink-0",
                  actions && "group-hover/row:hidden group-has-focus-visible/row:hidden",
                )}
              >
                {note}
              </div>
            )}
            {actions && (
              <div
                className={cn(
                  "relative z-10 -mr-1 flex shrink-0",
                  actionsVisible
                    ? "text-muted-foreground group-hover/row:text-foreground"
                    : // Collapsed rather than hidden, so Tab still reaches the buttons.
                      "-ml-2 w-0 overflow-hidden group-hover/row:ml-0 group-hover/row:w-auto group-has-focus-visible/row:ml-0 group-has-focus-visible/row:w-auto group-has-focus-visible/row:overflow-visible",
                )}
              >
                {actions}
              </div>
            )}
          </>
        ))}
    </div>
  );
}
