const NAVIGATION_KEYS = new Set(["Tab", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"]);

/**
 * Marks the document while the keyboard moves the focus; `focus-visible:` styles apply only then.
 * The browser's own `:focus-visible` also matches when a menu or dialog opened with the mouse closes
 * and hands the focus back to its button.
 */
export function trackFocusModality(): void {
  const root = document.documentElement;
  window.addEventListener(
    "keydown",
    (event) => {
      if (NAVIGATION_KEYS.has(event.key) && !event.metaKey && !event.ctrlKey && !event.altKey) {
        root.dataset.keyboard = "";
      }
    },
    true,
  );
  window.addEventListener("pointerdown", () => delete root.dataset.keyboard, true);
}
