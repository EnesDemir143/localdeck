import { CopyButton, Mono } from "@/components/shared";
import type { ErrorPayload } from "@/types";

/** The command that lets the next try succeed, where the backend knows one. */
export function FixCommand({ error }: { error: ErrorPayload }) {
  const command = error.context?.fixCommand;
  if (!command) return null;
  return (
    <div className="text-xs text-muted-foreground">
      <p>Run this once in a terminal, then try again:</p>
      <p className="mt-0.5 inline-flex max-w-full items-center gap-1">
        <Mono className="min-w-0 break-all text-foreground select-text">{command}</Mono>
        <CopyButton value={command} label="Copy command" />
      </p>
    </div>
  );
}
