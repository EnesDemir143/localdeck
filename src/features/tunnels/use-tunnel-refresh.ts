import { useCallback, useState } from "react";
import { usePolling } from "@/hooks/use-polling";
import { toErrorPayload } from "@/lib/errors";
import { refreshTunnels } from "@/lib/tauri";
import type { ErrorPayload } from "@/types";

const REFRESH_MS = 30_000;

interface RefreshState {
  /** The first look, or one the user asked for. The ones in between stay quiet. */
  refreshing: boolean;
  /** The tools have been looked at since the page opened. */
  looked: boolean;
  /** Why the last look failed. */
  error: ErrorPayload | null;
}

/** Keeps the tunnels up to date, the Cloudflare account's included, while the page is open and visible. */
export function useTunnelRefresh(): RefreshState & { refresh: () => void } {
  const [state, setState] = useState<RefreshState>({ refreshing: true, looked: false, error: null });
  const look = useCallback(
    () =>
      refreshTunnels(true).then(
        () => setState({ refreshing: false, looked: true, error: null }),
        (failure: unknown) => setState({ refreshing: false, looked: true, error: toErrorPayload(failure) }),
      ),
    [],
  );
  const lookNow = usePolling(look, REFRESH_MS);
  const refresh = () => {
    setState((previous) => ({ ...previous, refreshing: true }));
    lookNow();
  };
  return { ...state, refresh };
}
