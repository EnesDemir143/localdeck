import { Info } from "lucide-react";
import type { TunnelOverview, TunnelTool, TunnelToolId } from "@/types";
import { CommandLine } from "./command-line";
import { ACCOUNT_NAME } from "./share-options";
import { SignIn } from "./sign-in";

const TOOLS: readonly TunnelToolId[] = ["cloudflared", "tailscale"];

function ToolNotice({ toolId, tool }: { toolId: TunnelToolId; tool: TunnelTool }) {
  const account = ACCOUNT_NAME[toolId];
  return (
    <li className="flex items-start gap-2 py-2.5 pr-2 pl-3.5">
      <Info aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <div aria-live="polite" className="min-w-0 flex-1 space-y-1">
        {tool.signIn === "notNeeded" ? (
          <p>{tool.message}</p>
        ) : (
          <SignIn
            toolId={toolId}
            tool={tool}
            reason={tool.message ?? `An address on your own domain needs your ${account} account.`}
          />
        )}
        {tool.fixCommand !== null && tool.signIn !== "waiting" && (
          <CommandLine command={tool.fixCommand} copyLabel={`Copy command for ${account}`} />
        )}
      </div>
    </li>
  );
}

/** What keeps a tool from being used, and what to do about it. Nothing while all is well or not known yet. */
export function ToolNotices({ overview }: { overview: TunnelOverview }) {
  const notices = TOOLS.filter((toolId) => {
    const { state, message, signIn } = overview[toolId];
    return state !== "unknown" && (message !== null || signIn !== "notNeeded");
  });
  if (notices.length === 0) return null;
  return (
    <ul aria-label="Tunnel tools" className="panel">
      {notices.map((toolId) => (
        <ToolNotice key={toolId} toolId={toolId} tool={overview[toolId]} />
      ))}
    </ul>
  );
}
