import { CopyButton } from "@/components/shared/copy-button";
import { Mono } from "@/components/shared/mono";
import type { TunnelTool } from "@/types";

/** Why a tool can't be used right now, and the command that fixes it. Empty when it is ready. */
export function ShareToolNote({ id, name, tool }: { id: string; name: string; tool: TunnelTool | undefined }) {
  const state = tool?.state ?? "unknown";
  return (
    <div aria-live="polite" className="px-2 text-xs text-muted-foreground not-empty:py-1.5">
      {state === "unknown" && <p id={id}>Looking for {name}…</p>}
      {(state === "missing" || state === "notReady") && (
        <>
          <p id={id}>{tool?.message ?? (state === "missing" ? `${name} isn't installed.` : `${name} isn't ready.`)}</p>
          {tool?.fixCommand && (
            <p className="mt-0.5 flex items-center gap-1">
              <Mono className="min-w-0 break-all text-foreground select-text">{tool.fixCommand}</Mono>
              <CopyButton value={tool.fixCommand} label="Copy command" />
            </p>
          )}
        </>
      )}
    </div>
  );
}
