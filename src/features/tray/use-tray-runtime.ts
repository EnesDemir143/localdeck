import { useEffect } from "react";
import { toErrorPayload } from "@/lib/errors";
import { getSnapshot, listenRuntimeUpdates, refreshTunnels } from "@/lib/tauri";
import { useRuntimeStore } from "@/stores/runtime-store";

const fail = (error: unknown) => useRuntimeStore.getState().setError(toErrorPayload(error));

async function load(): Promise<void> {
  const { setSnapshot, setReady } = useRuntimeStore.getState();
  try {
    setSnapshot(await getSnapshot());
    setReady();
  } catch (error) {
    fail(error);
  }
}

/** Looks at the tunnel tools again, then loads what is known. Rejects when the tools couldn't be asked. */
export async function refreshRuntime(): Promise<void> {
  try {
    await refreshTunnels(false);
  } finally {
    await load();
  }
}

/**
 * Feeds the runtime store of the tray panel. The first snapshot loads while the panel is still
 * hidden, so it opens with content; live updates are followed only while it is on screen.
 * `onHide` runs whenever the panel leaves the screen.
 */
export function useTrayRuntime(onHide: () => void): void {
  useEffect(() => {
    let subscription: Promise<() => void> | null = null;
    const follow = () => {
      subscription = listenRuntimeUpdates(useRuntimeStore.getState().setSnapshot);
      subscription.catch(fail);
      // Not worth a message: the last known tunnels stay listed, and news arrives as an update.
      refreshTunnels(false).catch(() => undefined);
    };
    const unfollow = () => {
      subscription?.then(
        (unlisten) => unlisten(),
        () => undefined,
      );
      subscription = null;
    };

    const onVisibilityChange = () => {
      if (document.visibilityState === "hidden") {
        unfollow();
        onHide();
      } else if (subscription === null) {
        follow();
        void load();
      }
    };

    void load();
    if (document.visibilityState === "visible") follow();
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      document.removeEventListener("visibilitychange", onVisibilityChange);
      unfollow();
    };
  }, [onHide]);
}
