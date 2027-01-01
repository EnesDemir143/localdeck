import { Waypoints } from "lucide-react";
import { EmptyState, PageHeader } from "@/components/shared";
import { AddressRow } from "./address-row";
import { RefreshButton } from "./refresh-button";
import { useRemotePage } from "./RemoteLayout";

/** `/remotes/:remoteId/tunnels`: every address the server publishes, those that lead nowhere included. */
export function RemoteTunnelsPage() {
  const {
    remote,
    snapshot: { addresses, projects },
  } = useRemotePage();
  const count = addresses.length === 1 ? "1 address" : `${addresses.length} addresses`;
  return (
    <section className="flex flex-col gap-4">
      <PageHeader
        title="Tunnels"
        count={`${count} on ${remote.name}`}
        actions={<RefreshButton remoteId={remote.id} />}
      />
      {addresses.length === 0 ? (
        <EmptyState
          icon={Waypoints}
          title="No published addresses found"
          description={`Addresses that ${remote.name} publishes with Tailscale Serve or Funnel are listed here.`}
        />
      ) : (
        <ul aria-label="Tunnels" className="panel">
          {addresses.map((address) => (
            <AddressRow
              key={address.id}
              remoteId={remote.id}
              address={address}
              projectName={projects.find(({ id }) => id === address.projectId)?.name}
            />
          ))}
        </ul>
      )}
    </section>
  );
}
