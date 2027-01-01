import { useEffect, useState } from "react";
import { CopyButton, Mono } from "@/components/shared";
import { describeError } from "@/lib/errors";

type FreePortState =
  | { status: "loading" }
  | { status: "ready"; port: number }
  | { status: "error"; message: string };

/** The next free port after `port`, asked for once when it is shown. `suggest` must be stable. */
export function NextFreePort({ port, suggest }: { port: number; suggest: (preferred: number) => Promise<number> }) {
  const [state, setState] = useState<FreePortState>({ status: "loading" });
  useEffect(() => {
    let cancelled = false;
    setState({ status: "loading" });
    suggest(port + 1).then(
      (free) => {
        if (!cancelled) setState({ status: "ready", port: free });
      },
      (error: unknown) => {
        if (!cancelled) setState({ status: "error", message: describeError(error).message });
      },
    );
    return () => {
      cancelled = true;
    };
  }, [port, suggest]);

  return (
    <p className="flex items-center gap-1 text-muted-foreground" aria-live="polite">
      {state.status === "loading" && "Looking for a free port…"}
      {state.status === "error" && `Couldn't find a free port: ${state.message}`}
      {state.status === "ready" && (
        <>
          <span>
            Next free port: <Mono className="text-foreground">{state.port}</Mono>
          </span>
          <CopyButton value={String(state.port)} label="Copy free port" />
        </>
      )}
    </p>
  );
}
