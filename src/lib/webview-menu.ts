/**
 * The webview's own context menu (Reload, Open Link in New Window…) has no place in an app. It stays
 * for text fields and selected text, which need Copy and Paste, and in development for the inspector.
 */
export function hideWebviewMenu(): void {
  if (import.meta.env.DEV) return;
  window.addEventListener("contextmenu", (event) => {
    const inField = event.target instanceof Element && event.target.closest("input, textarea") !== null;
    const textSelected = window.getSelection()?.isCollapsed === false;
    if (!inField && !textSelected) event.preventDefault();
  });
}
