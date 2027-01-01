import { formatBytes } from "@/lib/format";
import type { UpdatePhase, UpdateStatus } from "@/types";

/** The user accepted the update, and it is on its way or waits for the restart. */
export const isUnderWay = (phase: UpdatePhase): boolean =>
  phase === "downloading" || phase === "verifying" || phase === "ready";

/** There is a newer version to talk about, skipped or not. */
export const hasUpdate = (status: UpdateStatus): boolean =>
  isUnderWay(status.phase) || (status.version !== null && status.phase !== "upToDate");

/** Worth a place in the sidebar. A skipped version is left to the settings, unless it is being installed. */
export const isOffered = (status: UpdateStatus): boolean =>
  hasUpdate(status) && (!status.skipped || isUnderWay(status.phase));

export const versionName = ({ version }: UpdateStatus): string => (version ? `LocalDeck ${version}` : "The new version");

/** `12 of 30 MB`, `900 KB of 30 MB`, or `12 MB` without a total. Empty until something arrived. */
export function formatProgress({ downloadedBytes, totalBytes }: UpdateStatus): string {
  const done = formatBytes(downloadedBytes);
  if (!totalBytes) return downloadedBytes > 0 ? done : "";
  const total = formatBytes(totalBytes);
  const [amount, unit] = done.split(" ");
  return `${unit === total.split(" ")[1] ? amount : done} of ${total}`;
}

/** 0–100, or `null` while the total isn't known. */
export const percentDone = ({ downloadedBytes, totalBytes }: UpdateStatus): number | null =>
  totalBytes ? Math.min(100, Math.floor((downloadedBytes / totalBytes) * 100)) : null;

/** Where the newer version stands. Progress figures are not in it, so it can be read out on every change. */
export function describeUpdate(status: UpdateStatus): string {
  switch (status.phase) {
    case "downloading":
      return "Downloading…";
    case "verifying":
      return "Verifying…";
    case "ready":
      return "Ready. It is installed when LocalDeck restarts.";
    case "checking":
      return "Checking…";
    case "failed":
      return status.error ?? "The update failed.";
    default:
      return status.skipped ? "You skipped this version." : `Available. You have ${status.currentVersion}.`;
  }
}

/** What the last check said, for when there is no newer version to describe. */
export function describeCheck(status: UpdateStatus | null): string {
  switch (status?.phase) {
    case "checking":
      return "Checking for updates…";
    case "upToDate":
      return "LocalDeck is up to date.";
    case "failed":
      return ["Couldn't check for updates.", status.error].filter(Boolean).join(" ");
    default:
      return "";
  }
}
