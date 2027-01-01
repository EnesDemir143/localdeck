import { useMemo } from "react";
import { containerEntry, ServicesView, unitEntry } from "@/features/services/services-view";
import { RefreshButton } from "./refresh-button";
import { remoteProjectPath } from "./remote-model";
import { useRemotePage } from "./RemoteLayout";
import { useRemoteServices } from "./use-remote-services";

/** `/remotes/:remoteId/services`: systemd services and containers, with the project each belongs to. */
export function RemoteServicesPage() {
  const { remote, snapshot } = useRemotePage();
  const { projects, units, capabilities } = snapshot;
  const { pendingOf, actions } = useRemoteServices(remote);
  const entries = useMemo(() => {
    const links = new Map(
      projects.map(({ id, name }) => [id, { name, to: remoteProjectPath(remote.id, id) }] as const),
    );
    return [
      ...units.map((unit) => unitEntry(unit, unit.projectId === null ? undefined : links.get(unit.projectId))),
      ...projects.flatMap(({ id, containers }) => containers.map((container) => containerEntry(container, links.get(id)))),
    ];
  }, [projects, units, remote.id]);
  return (
    <ServicesView
      entries={entries}
      capabilities={capabilities}
      pendingOf={pendingOf}
      actions={actions}
      refresh={<RefreshButton remoteId={remote.id} />}
    />
  );
}
