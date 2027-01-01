import { Info } from "lucide-react";
import type { TunnelOverview, TunnelTool, TunnelToolId } from "@/types";
import { CommandLine } from "./command-line";
import { ACCOUNT_NAME, TOOL_NAME } from "./share-options";
import { SignIn } from "./sign-in";

const TOOLS: readonly TunnelToolId[] = ["cloudflared", "tailscale"];

function ToolNotice({
  toolId,
  tool,
  server,
}: {
  toolId: TunnelToolId;
  tool: TunnelTool;
  /** The remote the tool is on, where nobody can be signed in from here; `null` for this machine. */
  server: string | null;
}) {
  const account = ACCOUNT_NAME[toolId];
  const problem =
    tool.message ??
    (tool.state === "missing" ? `${TOOL_NAME[toolId]} isn't installed.` : `${TOOL_NAME[toolId]} isn't ready.`);
  return (
    <li className="flex items-start gap-2 py-2.5 pr-2 pl-3.5">
      <Info aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <div aria-live="polite" className="min-w-0 flex-1 space-y-1">
        {server !== null ? (
          <p>{problem}</p>
        ) : tool.signIn === "notNeeded" ? (
          <p>{tool.message}</p>
        ) : (
          <SignIn
            toolId={toolId}
            tool={tool}
            reason={tool.message ?? `An address on your own domain needs your ${account} account.`}
          />
        )}
        {tool.fixCommand !== null && tool.signIn !== "waiting" && (
          <CommandLine command={tool.fixCommand} server={server} copyLabel={`Copy command for ${account}`} />
        )}
      </div>
    </li>
  );
}

/** What keeps a tool from being used, and what to do about it. `server` is the remote it is on, where nobody can sign in from here. Nothing while all is well or not known yet. */
export function ToolNotices({
  overview,
  server = null,
}: {
  overview: TunnelOverview;
  server?: string | null;
}) {
  const notices = TOOLS.filter((toolId) => {
    const { state, message, signIn } = overview[toolId];
    return state !== "unknown" && (message !== null || signIn !== "notNeeded");
  });
  if (notices.length === 0) return null;
  return (
    <ul aria-label="Tunnel tools" className="panel">
      {notices.map((toolId) => (
        <ToolNotice key={toolId} toolId={toolId} tool={overview[toolId]} server={server} />
      ))}
    </ul>
  );
}
