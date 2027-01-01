import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { shortcutLabel } from "@/lib/platform";

export interface TrayCommand {
  label: string;
  icon: LucideIcon;
  /** The key that runs it together with ⌘, in lower case. */
  shortcut?: string;
  run: () => void;
  /** Set while it can't run. */
  disabledReason?: string;
  /** Takes the place of the command while it waits for an answer. */
  question?: ReactNode;
}

/** The commands at the bottom, as menu items with their shortcuts. `useTrayKeys` handles the keys. */
export function FooterMenu({ groups }: { groups: readonly (readonly TrayCommand[])[] }) {
  return (
    <footer>
      {groups.map((commands, index) => (
        <ul key={index} className="border-t p-1.5">
          {commands.map(({ label, icon: Icon, shortcut, run, disabledReason, question }) => (
            <li key={shortcut ?? label}>
              {question || (
                <button
                  type="button"
                  data-tray-item
                  disabled={disabledReason !== undefined}
                  title={disabledReason}
                  aria-keyshortcuts={shortcut && `Meta+${shortcut.toUpperCase()}`}
                  className="flex h-7 w-full items-center gap-2 rounded-lg px-2 text-left outline-none hover:bg-accent focus-visible:bg-accent disabled:opacity-50 disabled:hover:bg-transparent"
                  onClick={run}
                >
                  <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                  <span className="flex-1 truncate">{label}</span>
                  {shortcut && (
                    <kbd aria-hidden className="font-sans text-xs text-muted-foreground">
                      {shortcutLabel("macos", shortcut.toUpperCase())}
                    </kbd>
                  )}
                </button>
              )}
            </li>
          ))}
        </ul>
      ))}
    </footer>
  );
}
