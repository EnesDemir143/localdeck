import { useEffect, useRef, useState } from "react";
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

/** Runs one attempt at a time and keeps why the last one failed. */
export function useAttempt(onBusyChange: (busy: boolean) => void) {
  const [error, setError] = useState<ErrorPayload | null>(null);
  const attempt = async (task: () => Promise<void>): Promise<void> => {
    onBusyChange(true);
    setError(null);
    try {
      await task();
    } catch (failure) {
      setError(toErrorPayload(failure));
    } finally {
      onBusyChange(false);
    }
  };
  return { error, attempt, clearError: () => setError(null) };
}
