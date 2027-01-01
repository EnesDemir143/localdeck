import { ExternalLink } from "lucide-react";
import { memo, useMemo } from "react";
import { CopyButton } from "@/components/shared/copy-button";
import { SectionHeader } from "@/components/shared/section-header";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { PortShares } from "@/features/tunnels/port-shares";
import { ShareDialog } from "@/features/tunnels/share-dialog";
import { runAction } from "@/lib/actions";
import { openPortUrl } from "@/lib/tauri";
import type { Component as ProjectComponent, PortInfo } from "@/types";

const SHARED_HINT = "Shared by several components of this project";
const HIDDEN_OWNER = "Hidden by OS permissions";

/** `node · Frontend`: who listens, and which component that belongs to. */
function owner(port: PortInfo, componentName: string | null): string {
  const visible = port.ownerVisible && port.processes.length > 0;
  const processes = visible
    ? [...new Set(port.processes.map((process) => process.name ?? "unknown"))].join(", ")
    : HIDDEN_OWNER;
  const component = componentName ?? (port.ownership === "shared" ? "Several components" : null);
  return component ? `${processes} · ${component}` : processes;
}

/** For the rare case the row isn't enough: listening addresses and pids. */
function details(port: PortInfo): string {
  const pids = port.processes.map((process) => `${process.name ?? "unknown"} (pid ${process.pid})`);
  return [port.addresses.join(", "), ...pids].join("\n");
}

const PortRow = memo(function PortRow({ port, componentName }: { port: PortInfo; componentName: string | null }) {
  const { id, url } = port;
  const open = () => void runAction("Open URL", () => openPortUrl(id), { success: `Opened ${url}` });
  return (
    <li data-port={port.port}>
      <div className="flex min-h-10.5 items-center gap-3 py-1.5 pr-2 pl-3.5">
        {url ? (
          <button
            type="button"
            title={`Open ${url}`}
            className="shrink-0 rounded-sm text-link tabular-nums underline-offset-2 outline-none hover:underline focus-visible:ring-1 focus-visible:ring-ring/50"
            onClick={open}
          >
            {url.replace(/^https?:\/\//, "")}
          </button>
        ) : (
          <span className="shrink-0 tabular-nums">:{port.port}</span>
        )}
        <span className="min-w-0 flex-1 truncate text-muted-foreground" title={details(port)}>
          {owner(port, componentName)}
        </span>
        {port.ownership === "shared" && (
          <Badge variant="outline" title={SHARED_HINT}>
            Shared
          </Badge>
        )}
        {!url && (
          <span className="shrink-0 text-xs text-muted-foreground">{port.http === "probing" ? "Checking…" : "TCP"}</span>
        )}
        {url && (
          <span className="flex shrink-0 items-center gap-1">
            <CopyButton value={url} label={`Copy ${url}`} />
            <Button type="button" variant="outline" size="sm" aria-label={`Open ${url}`} onClick={open}>
              <ExternalLink aria-hidden />
              Open
            </Button>
            <ShareDialog port={port} />
          </span>
        )}
      </div>
      <PortShares port={port.port} className="pr-2 pb-1.5 pl-3.5" />
    </li>
  );
});

/** Listening endpoints owned by this project (assigned or shared). */
export const PortsSection = memo(function PortsSection({
  ports,
  components,
}: {
  ports: readonly PortInfo[];
  components: readonly ProjectComponent[];
}) {
  const sorted = useMemo(() => [...ports].sort((a, b) => a.port - b.port || a.id.localeCompare(b.id)), [ports]);
  const names = useMemo(() => new Map(components.map((component) => [component.id, component.name])), [components]);

  return (
    <section aria-label="Ports" className="space-y-2">
      <SectionHeader title="Ports" count={sorted.length} />
      {sorted.length === 0 ? (
        <p className="text-muted-foreground">No listening ports</p>
      ) : (
        <ul className="panel">
          {sorted.map((port) => (
            <PortRow
              key={port.id}
              port={port}
              componentName={port.componentId === null ? null : (names.get(port.componentId) ?? null)}
            />
          ))}
        </ul>
      )}
    </section>
  );
});
