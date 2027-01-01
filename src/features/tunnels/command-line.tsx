import { CopyButton } from "@/components/shared/copy-button";
import { Mono } from "@/components/shared/mono";

/** A command for the user to run. LocalDeck only shows it. `server`: the remote it is for. */
export function CommandLine({
  command,
  server = null,
  copyLabel = "Copy command",
}: {
  command: string;
  server?: string | null;
  copyLabel?: string;
}) {
  return (
    <div>
      {/* The command that repairs the connection itself is for this machine. */}
      {server !== null && <p>{command.startsWith("ssh ") ? "Run this in a terminal here:" : `Run this on ${server}:`}</p>}
      <p className="flex items-center gap-1">
        <Mono className="min-w-0 wrap-anywhere text-foreground select-text">{command}</Mono>
        <CopyButton value={command} label={copyLabel} />
      </p>
    </div>
  );
}
