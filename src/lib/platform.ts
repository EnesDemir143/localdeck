import type { Platform } from "@/types";

/** Best-effort platform from a user-agent string; the scanner's `platform` replaces it once known. */
export function detectPlatform(userAgent: string): Platform {
  if (/Macintosh|Mac OS X/i.test(userAgent)) return "macos";
  if (/Linux|X11/i.test(userAgent)) return "linux";
  return "other";
}

/** `⌘K` on macOS, `Ctrl+K` elsewhere. */
export function shortcutLabel(platform: Platform, key: string): string {
  return platform === "macos" ? `⌘${key}` : `Ctrl+${key}`;
}

type Modifiers = Pick<KeyboardEvent, "metaKey" | "ctrlKey" | "altKey" | "shiftKey">;

/** True for ⌘ (macOS) / Ctrl (elsewhere) with no other modifiers. */
export function isCommandKeyHeld(event: Modifiers, platform: Platform): boolean {
  if (event.altKey || event.shiftKey) return false;
  return platform === "macos" ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
}
