import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { describeError, toErrorPayload } from "@/lib/errors";
import {
  getSettings,
  getSnapshot,
  listenActionFailed,
  listenOpenPage,
  listenOpenPalette,
  listenOpenProject,
  listenRuntimeUpdates,
  listenUpdateStatus,
} from "@/lib/tauri";
import { useRemoteStore } from "@/stores/remote-store";
import { useRuntimeStore } from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";
import { useUpdateStore } from "@/stores/update-store";

/**
 * Startup sequence: subscribe to `runtime://updated`, `ui://open-project` and `ui://open-page` (tray →
 * `onOpenRoute`), `ui://open-palette` (global shortcut → open the palette) and `ui://action-failed`
 * (failed tray quick action → error toast), then load the snapshot and settings. Any failure puts the runtime store into `status: "error"`
 * with the `ErrorPayload`; `retry()` runs the whole sequence again. Listeners are removed
 * on unmount and before every retry.
 */
export function useRuntimeBootstrap(onOpenRoute: (route: string) => void): {
  retry: () => void;
} {
  const [attempt, setAttempt] = useState(0);
  const openRoute = useRef(onOpenRoute);
  useEffect(() => {
    openRoute.current = onOpenRoute;
  }, [onOpenRoute]);

  useEffect(() => {
    let disposed = false;
    const cleanups: Array<() => void> = [];
    const track = (unlisten: () => void) => {
      if (disposed) unlisten();
      else cleanups.push(unlisten);
    };

    const store = useRuntimeStore.getState();
    store.setLoading();
    // Nothing waits for it: without the remotes, this machine still works.
    void useRemoteStore.getState().load();
    // Nor for updates. Listening comes first, so that nothing is missed in between.
    const updates = useUpdateStore.getState();
    void listenUpdateStatus(updates.setStatus)
      .then(track, () => undefined)
      .then(updates.load);

    void (async () => {
      try {
        track(await listenRuntimeUpdates((snapshot) => store.setSnapshot(snapshot)));
        track(await listenOpenProject((projectId) => openRoute.current(`/projects/${projectId}`)));
        track(await listenOpenPage((route) => openRoute.current(route)));
        track(await listenOpenPalette(() => useUiStore.getState().setPaletteOpen(true)));
        track(
          await listenActionFailed((error) => {
            const { title, message } = describeError(error);
            toast.error(title, { description: message });
          }),
        );
        const [snapshot, settings] = await Promise.all([getSnapshot(), getSettings()]);
        if (disposed) return;
        store.setSnapshot(snapshot);
        store.setSettings(settings);
        store.setReady();
      } catch (error) {
        if (!disposed) store.setError(toErrorPayload(error));
      }
    })();

    return () => {
      disposed = true;
      for (const unlisten of cleanups) unlisten();
    };
  }, [attempt]);

  return { retry: () => setAttempt((value) => value + 1) };
}
