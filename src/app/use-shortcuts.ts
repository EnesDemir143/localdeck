import { useEffect } from "react";
import { useNavigate } from "react-router";
import { usePlatform } from "@/hooks/use-platform";
import { isCommandKeyHeld } from "@/lib/platform";
import { useUiStore } from "@/stores/ui-store";

/** The page's own search field where it has one, otherwise the sidebar's. */
function focusSearch(): void {
  const field =
    document.querySelector<HTMLInputElement>("main input[type=search]") ??
    document.querySelector<HTMLInputElement>("nav input");
  field?.focus();
  field?.select();
}

/** Counted the way the user sees them: sorted, and filtered by the search field. */
function openProject(index: number): void {
  document.querySelectorAll<HTMLAnchorElement>("nav a[data-project]")[index]?.click();
}

/**
 * The window's shortcuts, with ⌘ on macOS and Ctrl elsewhere: K toggles the command palette, the
 * comma opens the settings, F goes to the search field and 1–9 open the projects in the sidebar.
 */
export function useShortcuts(): void {
  const platform = usePlatform();
  const navigate = useNavigate();
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!isCommandKeyHeld(event, platform)) return;
      const key = event.key.toLowerCase();
      // By its place on the keyboard: some layouts want Shift for the digit itself.
      const digit = /^Digit([1-9])$/.exec(event.code)?.[1];
      if (key === "k") useUiStore.getState().togglePalette();
      // An open dialog comes first.
      else if (document.querySelector("[role=dialog], [role=alertdialog]")) return;
      else if (key === ",") void navigate("/settings");
      else if (key === "f") focusSearch();
      else if (digit) openProject(Number(digit) - 1);
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [platform, navigate]);
}
