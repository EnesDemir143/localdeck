import { Info } from "lucide-react";
import { CopyButton, Mono } from "@/components/shared";
import type { TunnelOverview, TunnelTool } from "@/types";

function ToolNotice({ name, tool }: { name: string; tool: TunnelTool }) {
  return (
    <li className="flex items-start gap-2 py-2.5 pr-2 pl-3.5">
      <Info aria-hidden className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0 flex-1 space-y-1">
        <p>{tool.message}</p>
        {tool.fixCommand !== null && (
          <p className="flex items-center gap-1">
            <Mono className="min-w-0 wrap-anywhere select-text">{tool.fixCommand}</Mono>
            <CopyButton value={tool.fixCommand} label={`Copy command for ${name}`} />
          </p>
        )}
      </div>
    </li>
  );
}

/** What keeps a tool from being used, and what to do about it. Nothing while all is well or not known yet. */
export function ToolNotices({ overview }: { overview: TunnelOverview }) {
  const notices = [
    { name: "Cloudflare", tool: overview.cloudflared },
    { name: "Tailscale", tool: overview.tailscale },
  ].filter(({ tool }) => tool.state !== "unknown" && tool.message !== null);
  if (notices.length === 0) return null;
  return (
    <ul aria-label="Tunnel tools" className="panel">
      {notices.map(({ name, tool }) => (
        <ToolNotice key={name} name={name} tool={tool} />
      ))}
    </ul>
  );
}
