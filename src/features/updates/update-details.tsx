import { useRef, useState } from "react";
import { ConfirmDialog } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { runAction } from "@/lib/actions";
import { downloadUpdate, openUpdateRelease, restartToUpdate, skipUpdate } from "@/lib/tauri";
import { useUpdateStore } from "@/stores/update-store";
import type { UpdateStatus } from "@/types";
import { describeUpdate, formatProgress, isUnderWay, percentDone, versionName } from "./update-model";

function Progress({ status }: { status: UpdateStatus }) {
  const percent = status.phase === "downloading" ? percentDone(status) : null;
  const words = status.phase === "downloading" ? formatProgress(status) : "";
  return (
    <div
      role="progressbar"
      aria-label={describeUpdate(status)}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent ?? undefined}
      aria-valuetext={words || undefined}
      className="h-1.5 overflow-hidden rounded-full bg-secondary"
    >
      {percent === null ? (
        <div className="h-full animate-pulse bg-primary/50 motion-reduce:animate-none" />
      ) : (
        <div className="h-full rounded-full bg-primary" style={{ width: `${percent}%` }} />
      )}
    </div>
  );
}

/** The newer version, its notes, how far it is, and what can be done with it. In the sidebar's card and in Settings. */
export function UpdateDetails({ status }: { status: UpdateStatus }) {
  const setStatus = useUpdateStore((state) => state.setStatus);
  const root = useRef<HTMLDivElement>(null);
  const restartButton = useRef<HTMLButtonElement>(null);
  const [busy, setBusy] = useState(false);
  const [confirmRestart, setConfirmRestart] = useState(false);
  const { phase, version } = status;
  const manual = status.install === "manual";
  const underWay = isUnderWay(phase) || phase === "checking";

  /** Failing to start is a toast; what goes wrong later is in the status. */
  const run = async <T,>(label: string, action: () => Promise<T>): Promise<T | undefined> => {
    setBusy(true);
    const result = await runAction(label, action, { success: false });
    setBusy(false);
    return result;
  };

  // The button that was used goes away: the keyboard stays here.
  const keepFocus = () => root.current?.focus();

  const update = (wanted: string) => {
    keepFocus();
    void run("Update LocalDeck", () => downloadUpdate(wanted));
  };
  const skip = async (unwanted: string) => {
    keepFocus();
    const next = await run("Skip this version", () => skipUpdate(unwanted));
    if (next) setStatus(next);
  };
  const askRestart = (open: boolean) => {
    setConfirmRestart(open);
    // The dialog has no trigger of its own to give the focus back to.
    if (!open) requestAnimationFrame(() => restartButton.current?.focus());
  };

  return (
    <div ref={root} tabIndex={-1} className="space-y-2 outline-none">
      <div className="space-y-0.5">
        <p className="font-medium">{versionName(status)}</p>
        <p className="text-xs leading-snug break-words text-muted-foreground tabular-nums">
          <span role={phase === "failed" ? "alert" : "status"}>{describeUpdate(status)}</span>
          {phase === "downloading" && ` ${formatProgress(status)}`}
        </p>
        {manual && (
          <p className="text-xs leading-snug text-muted-foreground">
            LocalDeck can't replace this installation itself. Update it with the package from the release page.
          </p>
        )}
      </div>

      {(phase === "downloading" || phase === "verifying") && <Progress status={status} />}

      {status.notes && (
        <div
          role="region"
          aria-label="Release notes"
          // Long notes scroll, also from the keyboard.
          tabIndex={0}
          className="max-h-36 overflow-y-auto rounded-md text-xs leading-relaxed break-words whitespace-pre-wrap outline-none select-text focus-visible:ring-1 focus-visible:ring-ring/60"
        >
          {status.notes}
        </div>
      )}

      {phase === "ready" && (
        <Button ref={restartButton} size="sm" disabled={busy} onClick={() => askRestart(true)}>
          {busy ? "Restarting…" : "Restart to update"}
        </Button>
      )}
      {!underWay && version !== null && (
        <div className="flex flex-wrap gap-2">
          {manual ? (
            <Button size="sm" disabled={busy} onClick={() => void run("Open release page", openUpdateRelease)}>
              Open release page
            </Button>
          ) : (
            <Button size="sm" disabled={busy} onClick={() => update(version)}>
              {phase === "failed" ? "Try again" : "Update"}
            </Button>
          )}
          {!status.skipped && (
            <Button variant="outline" size="sm" disabled={busy} onClick={() => void skip(version)}>
              Skip this version
            </Button>
          )}
        </div>
      )}

      <ConfirmDialog
        open={confirmRestart}
        onOpenChange={askRestart}
        title="Restart LocalDeck to update?"
        description="Tunnels and SSH connections that LocalDeck opened close, and agents connected through MCP need to reconnect. Your projects keep running."
        confirmLabel="Restart"
        onConfirm={() => void run("Restart to update", restartToUpdate)}
      />
    </div>
  );
}
