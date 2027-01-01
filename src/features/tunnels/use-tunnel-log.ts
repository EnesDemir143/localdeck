import { useCallback, useState } from "react";
import { usePolling } from "@/hooks/use-polling";
import { describeError } from "@/lib/errors";
import { getTunnelLog } from "@/lib/tauri";
import type { TunnelLogLine } from "@/types";

const POLL_MS = 1000;

export interface TunnelLogState {
  /** Oldest first; `null` until the first answer. Kept when a later request fails. */
  lines: readonly TunnelLogLine[] | null;
  error: string | null;
}

/** Numbers start again when a tunnel is run again, so the time counts too. */
function isSameLog(a: readonly TunnelLogLine[] | null, b: readonly TunnelLogLine[]): boolean {
  const last = a?.at(-1);
  return (
    a !== null &&
    a.length === b.length &&
    a[0]?.number === b[0]?.number &&
    last?.number === b.at(-1)?.number &&
    last?.at === b.at(-1)?.at
  );
}

/** What the tunnel has logged, followed while it is `live`. Its last lines are read once it has ended. */
export function useTunnelLog(tunnelId: string, live: boolean): TunnelLogState {
  const [state, setState] = useState<TunnelLogState>({ lines: null, error: null });
  const read = useCallback(
    () =>
      getTunnelLog(tunnelId).then(
        (lines) =>
          setState((previous) =>
            previous.error === null && isSameLog(previous.lines, lines) ? previous : { lines, error: null },
          ),
        (failure: unknown) =>
          setState((previous) => ({ lines: previous.lines, error: describeError(failure).message })),
      ),
    [tunnelId],
  );
  usePolling(read, live ? POLL_MS : null);
  return state;
}
