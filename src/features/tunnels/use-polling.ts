import { useCallback, useEffect, useRef } from "react";

/**
 * Runs `task` at once and then `intervalMs` after it last ended; with `null` just once. Never twice at
 * the same time, and not while nobody can see the page. `task` must be stable and never reject.
 * Returns a function that runs it now, unless it is running already.
 */
export function usePolling(task: () => Promise<void>, intervalMs: number | null): () => void {
  const running = useRef<Promise<void> | null>(null);
  const runNow = useRef<() => void>(() => undefined);

  useEffect(() => {
    let ended = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    /** `null` while the task runs, or when it isn't to run again. */
    let dueAt: number | null = Date.now();

    const schedule = () => {
      clearTimeout(timer);
      if (ended || dueAt === null || document.visibilityState === "hidden") return;
      timer = setTimeout(() => void run(), Math.max(0, dueAt - Date.now()));
    };
    const run = async () => {
      clearTimeout(timer);
      dueAt = null;
      // One that started before `task` or `intervalMs` changed.
      await running.current;
      if (ended) return;
      running.current = task();
      await running.current;
      running.current = null;
      if (intervalMs !== null) dueAt = Date.now() + intervalMs;
      schedule();
    };

    runNow.current = () => void run();
    schedule();
    document.addEventListener("visibilitychange", schedule);
    return () => {
      ended = true;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", schedule);
    };
  }, [task, intervalMs]);

  return useCallback(() => {
    if (running.current === null) runNow.current();
  }, []);
}
