import { expect, test } from "bun:test";
import { parseEmails, supportsInvites } from "./share-options";

test("versions are compared as numbers, not as text", () => {
  expect(supportsInvites("2026.9.1")).toBe(false);
  expect(supportsInvites("2025.12.9")).toBe(false);
  expect(supportsInvites("2026.9.2")).toBe(true);
  expect(supportsInvites("2026.12.2")).toBe(true);
});

test("email addresses may be separated by commas, lines or both, and count once", () => {
  expect(parseEmails(" a@x.com,b@x.com\n\nc@x.com, a@x.com ,")).toEqual(["a@x.com", "b@x.com", "c@x.com"]);
});
