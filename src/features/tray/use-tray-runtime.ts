import { useEffect } from "react";
import { toErrorPayload } from "@/lib/errors";
import { getSnapshot, listenRuntimeUpdates } from "@/lib/tauri";
import { useRuntimeStore } from "@/stores/runtime-store";

/**
 * Feeds the runtime store of the tray panel. The first snapshot loads while the panel is still
 * hidden, so it opens with content; live updates are followed only while it is on screen.
 * `onHide` runs whenever the panel leaves the screen.
 */
export function useTrayRuntime(onHide: () => void): void {
  useEffect(() => {
    const { setSnapshot, setReady, setError } = useRuntimeStore.getState();
    const fail = (error: unknown) => setError(toErrorPayload(error));
    const load = async () => {
      try {
        setSnapshot(await getSnapshot());
        setReady();
      } catch (error) {
        fail(error);
      }
    };

    let subscription: Promise<() => void> | null = null;
    const follow = () => {
      subscription = listenRuntimeUpdates(setSnapshot);
      subscription.catch(fail);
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
