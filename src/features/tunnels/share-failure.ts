import { toast } from "sonner";
import { copyToClipboard, runAction } from "@/lib/actions";
import { describeError, toErrorPayload } from "@/lib/errors";
import { selectTunnels, useRuntimeStore, type RuntimeState } from "@/stores/runtime-store";

/** Long enough to read what happened after a wait was stopped. */
const STOPPED_MS = 10_000;

/** Waiting stopped; what was already sent may still finish. */
export function reportStoppedWaiting(subject: string): void {
  toast.warning("Stopped waiting", {
    description: `${subject}: what was already sent may still finish.`,
    duration: STOPPED_MS,
  });
}

/** A failure that arrived after the dialog stopped showing it. */
export function reportStoppedFailure(failure: unknown, subject: string): void {
  const error = toErrorPayload(failure);
  const { title, message } = describeError(error);
  const command = error.context?.fixCommand;
  toast.error(title, {
    description: `${subject}: ${message}`,
    duration: STOPPED_MS,
    action: command
      ? {
          label: "Copy command",
          onClick: () => void runAction("Copy command", () => copyToClipboard(command), { success: "Command copied" }),
        }
      : undefined,
  });
}

/**
 * Follows a share that was just started until it is connected or gone, and reports it when it fails.
 * `title` says what didn't work.
 * Works on the store and not in a component, so leaving the page doesn't hide the failure.
 */
export function reportShareFailure(tunnelId: string, title: string, showTunnels: () => void): void {
  let seen = false;
  /** True once there is nothing left to wait for. */
  const settled = (state: RuntimeState): boolean => {
    const tunnel = selectTunnels(state).find(({ id }) => id === tunnelId);
    // The snapshot on its way when the share started doesn't list it yet.
    if (!tunnel) return seen;
    seen = true;
    if (tunnel.status === "failed") {
      toast.error(title, {
        id: tunnelId,
        description: tunnel.error ?? "The tunnel ended unexpectedly.",
        action: { label: "Show tunnels", onClick: showTunnels },
      });
    }
    return tunnel.status === "failed" || tunnel.status === "active";
  };

  if (settled(useRuntimeStore.getState())) return;
  const unsubscribe = useRuntimeStore.subscribe((state) => {
    if (settled(state)) unsubscribe();
  });
}
