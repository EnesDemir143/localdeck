import { describe, expect, test } from "bun:test";
import { makeUpdateStatus } from "@/test/fixtures";
import { describeUpdate, formatProgress, isOffered, percentDone } from "./update-model";

const MB = 1024 * 1024;

test("a skipped version is offered again only while it is being installed", () => {
  const skipped = (phase: Parameters<typeof makeUpdateStatus>[0]) => isOffered(makeUpdateStatus({ skipped: true, ...phase }));
  expect(skipped({ phase: "available" })).toBe(false);
  expect(skipped({ phase: "failed" })).toBe(false);
  expect(skipped({ phase: "checking" })).toBe(false);
  expect(skipped({ phase: "downloading" })).toBe(true);
  expect(skipped({ phase: "ready" })).toBe(true);
});

test("a known version being checked says so", () => {
  const checking = makeUpdateStatus({ phase: "checking" });
  expect(isOffered(checking)).toBe(true);
  expect(describeUpdate(checking)).toBe("Checking…");
});

test("without a newer version there is nothing to offer, whatever the phase", () => {
  for (const phase of ["idle", "checking", "upToDate", "failed"] as const) {
    expect(isOffered(makeUpdateStatus({ phase, version: null }))).toBe(false);
  }
});

describe("progress", () => {
  const at = (downloadedBytes: number, totalBytes: number | null) => makeUpdateStatus({ downloadedBytes, totalBytes });

  test("names the unit once when both share it", () => {
    expect(formatProgress(at(12 * MB, 30 * MB))).toBe("12 of 30 MB");
    expect(formatProgress(at(900 * 1024, 30 * MB))).toBe("900 KB of 30 MB");
  });

  test("claims no total and no share of it while the server hasn't said", () => {
    expect(formatProgress(at(0, null))).toBe("");
    expect(formatProgress(at(12 * MB, null))).toBe("12 MB");
    expect(percentDone(at(12 * MB, null))).toBeNull();
    expect(percentDone(at(12 * MB, 0))).toBeNull();
  });

  test("never goes past the end", () => {
    expect(percentDone(at(31 * MB, 30 * MB))).toBe(100);
  });
});
