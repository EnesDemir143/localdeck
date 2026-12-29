/**
 * Global-shortcut helpers. The backend stores a Tauri accelerator string such as
 * `CommandOrControl+Shift+K`; these functions turn a `keydown` into one and render one
 * for people (`⌘⇧K` on macOS, `Ctrl+Shift+K` elsewhere). Pure, no DOM access.
 */
import type { Platform } from "@/types";

export type ShortcutEvent = Pick<
  KeyboardEvent,
  "key" | "code" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey"
>;

/** Modifier tokens in canonical (output) order. */
const MODIFIER_ORDER = ["CommandOrControl", "Control", "Alt", "Shift", "Super"] as const;
type Modifier = (typeof MODIFIER_ORDER)[number];

const MODIFIER_KEYS: readonly string[] = ["Control", "Shift", "Alt", "Meta", "AltGraph", "OS", "Super", "Hyper", "Fn"];

/** True for keys that are only modifiers (pressing them alone never completes a shortcut). */
export function isModifierKey(key: string): boolean {
  return MODIFIER_KEYS.includes(key);
}

/** `KeyboardEvent.code` → accelerator key for the non-alphanumeric keys Tauri understands. */
const NAMED_CODES: Readonly<Record<string, string>> = {
  Space: "Space",
  Tab: "Tab",
  Enter: "Enter",
  NumpadEnter: "Enter",
  Backspace: "Backspace",
  Delete: "Delete",
  Insert: "Insert",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
};

/** Same, from `KeyboardEvent.key` when `code` is missing (synthetic events, odd layouts). */
const NAMED_KEYS: Readonly<Record<string, string>> = {
  " ": "Space",
  Tab: "Tab",
  Enter: "Enter",
  Backspace: "Backspace",
  Delete: "Delete",
  Insert: "Insert",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
};

/**
 * The accelerator key for an event, or `null` when it can't be used. Shortcuts are registered by
 * the key's place, so punctuation is left out: under the US `,` other layouts have an `ö` or a `;`.
 */
function acceleratorKey(event: ShortcutEvent): string | null {
  const { code, key } = event;
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter) return letter[1];
  const digit = /^Digit([0-9])$/.exec(code);
  if (digit) return digit[1];
  if (/^F([1-9]|1\d|2[0-4])$/.test(code)) return code;
  const named = NAMED_CODES[code];
  if (named) return named;

  // The character only counts when the place is unknown: the Turkish `i` is not where `KeyI` is.
  if (code !== "" && code !== "Unidentified") return null;
  if (/^[a-zA-Z]$/.test(key)) return key.toUpperCase();
  if (/^[0-9]$/.test(key)) return key;
  if (/^F([1-9]|1\d|2[0-4])$/.test(key)) return key;
  return NAMED_KEYS[key] ?? null;
}

/**
 * Shift alone is only enough for a function key: with a letter, the shortcut would take the capital
 * away from every app.
 */
function hasEnoughModifiers(event: ShortcutEvent, key: string): boolean {
  return event.metaKey || event.ctrlKey || event.altKey || (event.shiftKey && /^F\d+$/.test(key));
}

/**
 * Accelerator for a `keydown`, or `null` while the combination isn't registrable:
 * only modifiers so far, too few of them, Escape (reserved for cancelling), or a key
 * that can't be used. `⌘`/`Ctrl` map to `CommandOrControl` (macOS ⌘ = Meta, elsewhere
 * Ctrl); the other of the two stays distinct (`Control` on macOS, `Super` elsewhere).
 */
export function eventToAccelerator(event: ShortcutEvent, platform: Platform): string | null {
  if (isModifierKey(event.key) || event.key === "Escape") return null;
  const key = acceleratorKey(event);
  if (key === null || !hasEnoughModifiers(event, key)) return null;

  const mac = platform === "macos";
  const modifiers = new Set<Modifier>();
  if (mac ? event.metaKey : event.ctrlKey) modifiers.add("CommandOrControl");
  if (mac && event.ctrlKey) modifiers.add("Control");
  if (event.altKey) modifiers.add("Alt");
  if (event.shiftKey) modifiers.add("Shift");
  if (!mac && event.metaKey) modifiers.add("Super");

  return [...MODIFIER_ORDER.filter((modifier) => modifiers.has(modifier)), key].join("+");
}

/** What is wrong with a combination that has no accelerator; `null` while only modifiers are held. */
export function shortcutProblem(event: ShortcutEvent, platform: Platform): string | null {
  if (isModifierKey(event.key)) return null;
  if (acceleratorKey(event) === null) {
    return "That key can't be used. Try another letter, a digit, an arrow or a function key.";
  }
  return platform === "macos" ? "Hold ⌘, ⌃ or ⌥ as well." : "Hold Ctrl, Alt or Super as well.";
}

const MAC_SYMBOLS: Readonly<Record<string, string>> = {
  CommandOrControl: "⌘",
  CmdOrCtrl: "⌘",
  Command: "⌘",
  Cmd: "⌘",
  Super: "⌘",
  Meta: "⌘",
  Control: "⌃",
  Ctrl: "⌃",
  Alt: "⌥",
  Option: "⌥",
  Shift: "⇧",
};

const OTHER_NAMES: Readonly<Record<string, string>> = {
  CommandOrControl: "Ctrl",
  CmdOrCtrl: "Ctrl",
  Control: "Ctrl",
  Ctrl: "Ctrl",
  Command: "Super",
  Cmd: "Super",
  Meta: "Super",
  Super: "Super",
  Option: "Alt",
};

const ARROWS: Readonly<Record<string, string>> = { Up: "↑", Down: "↓", Left: "←", Right: "→" };

/** `⌘⇧K` on macOS, `Ctrl+Shift+K` elsewhere. Unknown tokens pass through unchanged. */
export function formatAccelerator(accelerator: string, platform: Platform): string {
  const tokens = accelerator.split("+").filter((token) => token.length > 0);
  if (platform === "macos") {
    return tokens.map((token) => MAC_SYMBOLS[token] ?? ARROWS[token] ?? token).join("");
  }
  return tokens.map((token) => OTHER_NAMES[token] ?? ARROWS[token] ?? token).join("+");
}
