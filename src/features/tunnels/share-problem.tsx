import { useCallback, useEffect, useRef, useState } from "react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { describeError, toErrorPayload } from "@/lib/errors";
import type { ErrorPayload } from "@/types";
import { CommandLine } from "./command-line";

/** Why sharing didn't work, and the command that lets the next try succeed, where one is known. */
export function ShareProblem({ error, server = null }: { error: ErrorPayload; server?: string | null }) {
  const { title, message } = describeError(error);
  const box = useRef<HTMLDivElement>(null);
  // In a small window it would appear below what can be seen.
  useEffect(() => {
    // Not as the return value: newer engines answer with a promise, which React would take for a cleanup.
    box.current?.scrollIntoView({ block: "nearest" });
  }, [error]);
  const command = error.context?.fixCommand;
  return (
    <Alert ref={box} variant="destructive">
      {/* The general title is about looking at the server. */}
      <AlertTitle>{error.code === "REMOTE_UNAVAILABLE" ? "Couldn't share this port" : title}</AlertTitle>
      <AlertDescription>{message}</AlertDescription>
      {command && (
        <div className="mt-1 text-xs text-muted-foreground">
          <CommandLine command={command} server={server} />
        </div>
      )}
    </Alert>
  );
}

/**
 * Runs one attempt at a time and keeps why the last one failed. `signal` is the dialog's: when it
 * aborts, or `stopWaiting` is called, the task is told waiting stopped and may still finish.
 */
export function useAttempt(onBusyChange: (busy: boolean) => void, signal: AbortSignal) {
  const [error, setError] = useState<ErrorPayload | null>(null);
  const current = useRef<AbortController | null>(null);
  const busyChange = useRef(onBusyChange);
  busyChange.current = onBusyChange;

  const stopWaiting = useCallback(() => {
    const controller = current.current;
    if (controller === null) return;
    current.current = null;
    controller.abort();
    busyChange.current(false);
  }, []);

  useEffect(() => {
    const stop = () => {
      const controller = current.current;
      current.current = null;
      controller?.abort();
    };
    if (signal.aborted) stop();
    else signal.addEventListener("abort", stop, { once: true });
    return () => {
      signal.removeEventListener("abort", stop);
      stop();
    };
  }, [signal]);

  const attempt = useCallback(async (task: (signal: AbortSignal) => Promise<void>): Promise<void> => {
    if (current.current !== null) return;
    const controller = new AbortController();
    current.current = controller;
    busyChange.current(true);
    setError(null);
    try {
      await task(controller.signal);
    } catch (failure) {
      if (!controller.signal.aborted) setError(toErrorPayload(failure));
    } finally {
      if (current.current === controller) {
        current.current = null;
        busyChange.current(false);
      }
    }
  }, []);

  return { error, attempt, stopWaiting, clearError: () => setError(null) };
}
