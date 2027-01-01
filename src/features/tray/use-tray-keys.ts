import { useEffect, useEffectEvent, type RefObject } from "react";
import { isCommandKeyHeld } from "@/lib/platform";
import type { TrayCommand } from "./footer-menu";
import { ITEM } from "./tray-row";

/**
 * Menu-like keys, wherever the focus is: ↑/↓ walk from the search field through the rows and around,
 * ⌘ and a letter run a footer command, Esc is up to the caller. Only macOS has the panel.
 */
export function useTrayKeys(
  content: RefObject<HTMLElement | null>,
  commands: readonly TrayCommand[],
  onEscape: () => void,
): void {
  const walk = (step: 1 | -1) => {
    const items = [...(content.current?.querySelectorAll<HTMLElement>(ITEM) ?? [])];
    const focused = document.activeElement;
    // A row's quick actions count as the row.
    const at = items.findIndex((item) => item === focused || item === focused?.closest("li")?.querySelector(ITEM));
    const next = step === 1 ? at + 1 : at <= 0 ? items.length - 1 : at - 1;
    items[next % items.length]?.focus();
  };

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.isComposing) return;
    if (isCommandKeyHeld(event, "macos")) {
      const command = commands.find(({ shortcut }) => shortcut === event.key.toLowerCase());
      if (command === undefined) return;
      event.preventDefault();
      // A key held down counts once.
      if (!event.repeat && command.disabledReason === undefined) command.run();
      return;
    }
    if (event.key === "Escape") {
      if (!event.repeat) onEscape();
    } else if (event.key === "ArrowDown") walk(1);
    else if (event.key === "ArrowUp") walk(-1);
    else return;
    event.preventDefault();
  });

  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKeyDown(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);
}
