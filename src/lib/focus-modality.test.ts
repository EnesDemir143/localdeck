import { afterEach, expect, test } from "bun:test";
import { trackFocusModality } from "@/lib/focus-modality";

const root = document.documentElement;
const press = (key: string, init: KeyboardEventInit = {}) =>
  window.dispatchEvent(new KeyboardEvent("keydown", { key, ...init }));

trackFocusModality();
afterEach(() => {
  delete root.dataset.keyboard;
});

test("focus shows for keyboard navigation until the next click", () => {
  press("Tab");
  expect(root.dataset.keyboard).toBe("");
  window.dispatchEvent(new Event("pointerdown"));
  expect(root.dataset.keyboard).toBeUndefined();
});

test("typing, Escape and shortcuts do not turn focus styles on", () => {
  press("a");
  press("Escape");
  press("ArrowLeft", { metaKey: true });
  expect(root.dataset.keyboard).toBeUndefined();
});
