import type { TunnelTool, TunnelToolId } from "@/types";
import { CommandLine } from "./command-line";
import { TOOL_NAME } from "./share-options";
import { SignIn } from "./sign-in";

/** Why a tool can't be used right now, or not for everything, and what fixes it. Empty when all is well. */
export function ShareToolNote({
  id,
  toolId,
  tool,
  server,
}: {
  id: string;
  toolId: TunnelToolId;
  tool: TunnelTool | undefined;
  /** The remote the tool is on, where nobody can be signed in from here; `null` for this machine. */
  server: string | null;
}) {
  const state = tool?.state ?? "unknown";
  const name = TOOL_NAME[toolId];
  const canSignIn = server === null && tool !== undefined && tool.signIn !== "notNeeded";
  const problem = tool?.message ?? (state === "missing" ? `${name} isn't installed.` : `${name} isn't ready.`);
  return (
    <div aria-live="polite" className="space-y-0.5 pr-2 pl-7.5 text-xs text-muted-foreground not-empty:py-1.5">
      {state === "unknown" && <p id={id}>Looking for {name}…</p>}
      {state === "ready" && canSignIn && (
        <SignIn id={id} toolId={toolId} tool={tool} reason="Needs your Cloudflare account." />
      )}
      {(state === "missing" || state === "notReady") && (
        <>
          {canSignIn ? <SignIn id={id} toolId={toolId} tool={tool} reason={problem} /> : <p id={id}>{problem}</p>}
          {tool?.fixCommand && tool.signIn !== "waiting" && <CommandLine command={tool.fixCommand} server={server} />}
        </>
      )}
    </div>
  );
}
