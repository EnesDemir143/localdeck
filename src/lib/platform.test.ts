import { describe, expect, test } from "bun:test";
import { detectPlatform, isCommandKeyHeld, shortcutLabel } from "./platform";

const held = (keys: Partial<Parameters<typeof isCommandKeyHeld>[0]>) => ({
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...keys,
});

describe("platform helpers", () => {
  test("detectPlatform recognises macOS and Linux webviews", () => {
    expect(detectPlatform("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15")).toBe("macos");
    expect(detectPlatform("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15")).toBe("linux");
    expect(detectPlatform("Mozilla/5.0 (Windows NT 10.0)")).toBe("other");
  });

  test("shortcuts use ⌘ on macOS and Ctrl elsewhere, without other modifiers", () => {
    expect(isCommandKeyHeld(held({ metaKey: true }), "macos")).toBe(true);
    expect(isCommandKeyHeld(held({ ctrlKey: true }), "macos")).toBe(false);
    expect(isCommandKeyHeld(held({ ctrlKey: true }), "linux")).toBe(true);
    expect(isCommandKeyHeld(held({ metaKey: true }), "linux")).toBe(false);
    expect(isCommandKeyHeld(held({ metaKey: true, shiftKey: true }), "macos")).toBe(false);
    expect(isCommandKeyHeld(held({}), "linux")).toBe(false);
  });

  test("a shortcut's label matches the platform", () => {
    expect(shortcutLabel("macos", "K")).toBe("⌘K");
    expect(shortcutLabel("linux", ",")).toBe("Ctrl+,");
  });
});
