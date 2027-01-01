import { useState } from "react";
import type { TrayView } from "./tray-model";

const STORAGE_KEY = "localdeck.tray-view";

/** Storage can be missing or refuse access; then the choice lasts as long as the page. */
function storedView(): TrayView {
  try {
    return localStorage.getItem(STORAGE_KEY) === "ports" ? "ports" : "projects";
  } catch {
    return "projects";
  }
}

/** The chosen view, remembered across launches, and a function that switches to the other one. */
export function useTrayView(): [view: TrayView, toggle: () => void] {
  const [view, setView] = useState(storedView);
  const toggle = () => {
    const next = view === "projects" ? "ports" : "projects";
    setView(next);
    try {
      localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // See above.
    }
  };
  return [view, toggle];
}
