import { RefreshCw, TriangleAlert, Waypoints } from "lucide-react";
import { useMemo } from "react";
import { Link } from "react-router";
import { EmptyState, PageHeader } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { buildPortRows } from "@/features/ports/port-model";
import { formatListCount } from "@/lib/format";
import {
  selectPorts,
  selectProjects,
  selectScanner,
  selectTunnelOverview,
  selectTunnels,
  useRuntimeStore,
} from "@/stores/runtime-store";
import type { Project } from "@/types";
import { ToolNotices } from "./tool-notices";
import { TunnelRow, type LocalPorts } from "./tunnel-row";
import { useTunnelRefresh } from "./use-tunnel-refresh";

/** Who listens on this machine, by port number. */
function useLocalPorts(): LocalPorts {
  const ports = useRuntimeStore(selectPorts);
  const projects = useRuntimeStore(selectProjects);
  const readable = useRuntimeStore((state) => {
    const scanner = selectScanner(state);
    return scanner !== null && scanner.socketsAvailable && !scanner.socketError;
  });
  return useMemo(() => {
    const byPort = new Map<number, Project[]>();
    for (const { port, project } of buildPortRows(ports, projects)) {
      const owners = byPort.get(port.port) ?? [];
      if (project && !owners.includes(project)) owners.push(project);
      byPort.set(port.port, owners);
    }
    return { listening: readable ? new Set(byPort.keys()) : null, projects: byPort };
  }, [ports, projects, readable]);
}

/** Every address through which this machine's ports can be reached from elsewhere, and the tunnels that could be run. */
export function TunnelsPage() {
  const overview = useRuntimeStore(selectTunnelOverview);
  const tunnels = useRuntimeStore(selectTunnels);
  const local = useLocalPorts();
  const { refreshing, looked, error, refresh } = useTunnelRefresh();

  return (
    <section className="flex flex-col gap-4">
      <PageHeader
        title="Tunnels"
        count={tunnels.length > 0 ? formatListCount(tunnels.length, tunnels.length, "tunnel") : undefined}
        actions={
          <Button type="button" variant="outline" size="sm" disabled={refreshing} onClick={refresh}>
            <RefreshCw aria-hidden />
            {refreshing ? "Refreshing…" : "Refresh"}
          </Button>
        }
      />

      {error && (
        <p role="alert" className="flex items-start gap-1.5 text-xs text-muted-foreground">
          <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0 text-warning" />
          Couldn't refresh, so this may be out of date: {error.message}
        </p>
      )}

      {tunnels.length > 0 && (
        <ul aria-label="Tunnels" className="panel">
          {tunnels.map((tunnel) => (
            <TunnelRow key={tunnel.id} tunnel={tunnel} local={local} />
          ))}
        </ul>
      )}
      {tunnels.length === 0 && !looked && (
        <p role="status" className="py-10 text-center text-muted-foreground">
          Looking for tunnels…
        </p>
      )}
      {tunnels.length === 0 && looked && (
        <EmptyState
          icon={Waypoints}
          title="Nothing is shared"
          description="A tunnel gives a port on this machine an address that others can open: anyone, or only your tailnet. To share one, open a project and choose Share… next to its port."
          action={
            <Button asChild variant="outline" size="sm">
              <Link to="/ports">Show ports</Link>
            </Button>
          }
        />
      )}

      {overview && <ToolNotices overview={overview} />}
    </section>
  );
}
