import { RefreshCw, TriangleAlert, Waypoints } from "lucide-react";
import { useId } from "react";
import { Link } from "react-router";
import { EmptyState, PageHeader, SectionHeader } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { formatListCount } from "@/lib/format";
import { selectRemote, useRemoteStore } from "@/stores/remote-store";
import { selectTunnelOverview, selectTunnels, useRuntimeStore } from "@/stores/runtime-store";
import type { Tunnel } from "@/types";
import { ToolNotices } from "./tool-notices";
import { isListedHere } from "./tunnel-model";
import { TunnelRow } from "./tunnel-row";
import { useTunnelRefresh } from "./use-tunnel-refresh";
import { useLocalPorts, useRemotePorts } from "./use-tunnels";

/** A port of a remote that is open on this machine. */
function ForwardRow({ tunnel, remoteId }: { tunnel: Tunnel; remoteId: number }) {
  const remote = useRemoteStore(selectRemote(remoteId));
  return (
    <TunnelRow
      tunnel={tunnel}
      local={useRemotePorts(remoteId)}
      remoteName={remote ? (remote.alias ?? remote.name) : "a remote"}
    />
  );
}

/** Every address through which this machine's ports can be reached from elsewhere, and the tunnels that could be run. */
export function TunnelsPage() {
  const overview = useRuntimeStore(selectTunnelOverview);
  const listed = useRuntimeStore(selectTunnels).filter(isListedHere);
  const tunnels = listed.filter(({ remoteId }) => remoteId === null);
  const forwards = listed.filter(({ remoteId }) => remoteId !== null);
  const count = listed.length;
  const local = useLocalPorts();
  const forwardsId = useId();
  const { refreshing, looked, error, refresh } = useTunnelRefresh();

  return (
    <section className="flex flex-col gap-4">
      <PageHeader
        title="Tunnels"
        count={count > 0 ? formatListCount(count, count, "tunnel") : undefined}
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
      {forwards.length > 0 && (
        <section aria-labelledby={forwardsId} className="space-y-2">
          <SectionHeader id={forwardsId} title="From your remotes" />
          <ul aria-labelledby={forwardsId} className="panel">
            {forwards.map(
              (tunnel) =>
                tunnel.remoteId !== null && (
                  <ForwardRow key={tunnel.id} tunnel={tunnel} remoteId={tunnel.remoteId} />
                ),
            )}
          </ul>
        </section>
      )}
      {count === 0 && !looked && (
        <p role="status" className="py-10 text-center text-muted-foreground">
          Looking for tunnels…
        </p>
      )}
      {count === 0 && looked && (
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
