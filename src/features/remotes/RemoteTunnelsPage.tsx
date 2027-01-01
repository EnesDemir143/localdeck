import { Waypoints } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import { EmptyState, PageHeader, SectionHeader } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { ToolNotices } from "@/features/tunnels/tool-notices";
import { TunnelRow } from "@/features/tunnels/tunnel-row";
import { useRemotePorts, useTunnelsOf } from "@/features/tunnels/use-tunnels";
import { formatListCount } from "@/lib/format";
import { AddressRow } from "./address-row";
import { RefreshButton } from "./refresh-button";
import { remoteName, remotePath } from "./remote-model";
import { useRemotePage } from "./RemoteLayout";

function Group({ title, count, children }: { title: string; count: number; children: ReactNode }) {
  if (count === 0) return null;
  return (
    <section aria-label={title} className="space-y-2">
      <SectionHeader title={title} count={count} />
      <ul aria-label={title} className="panel">
        {children}
      </ul>
    </section>
  );
}

/** `/remotes/:remoteId/tunnels`: every way to the server's ports, those that lead nowhere included. */
export function RemoteTunnelsPage() {
  const { remote, snapshot } = useRemotePage();
  const { addresses, projects, cloudflared, tailscale } = snapshot;
  const tunnels = useTunnelsOf(remote.id);
  const local = useRemotePorts(remote.id);
  const total = addresses.length + tunnels.length;
  const name = remoteName(remote);
  return (
    <section className="flex flex-col gap-5">
      <PageHeader
        title="Tunnels"
        count={`${formatListCount(total, total, "tunnel")} on ${name}`}
        actions={<RefreshButton remoteId={remote.id} />}
      />
      {total === 0 && (
        <EmptyState
          icon={Waypoints}
          title="Nothing is shared"
          description={`What makes a port of ${name} reachable from elsewhere is listed here. To share one, open it on the Ports page and choose Share…`}
          action={
            <Button asChild variant="outline" size="sm">
              <Link to={remotePath(remote.id, "/ports")}>Show ports</Link>
            </Button>
          }
        />
      )}
      <Group title="Cloudflare and SSH" count={tunnels.length}>
        {tunnels.map((tunnel) => (
          <TunnelRow key={tunnel.id} tunnel={tunnel} local={local} />
        ))}
      </Group>
      <Group title="Kept by Tailscale" count={addresses.length}>
        {addresses.map((address) => (
          <AddressRow
            key={address.id}
            remoteId={remote.id}
            remoteName={name}
            address={address}
            projectName={projects.find(({ id }) => id === address.projectId)?.name}
          />
        ))}
      </Group>
      <ToolNotices server={name} overview={{ tunnels: [], accountChecked: true, cloudflared, tailscale }} />
    </section>
  );
}
