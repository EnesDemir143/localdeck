import { Fragment } from "react";
import { SectionHeader } from "@/components/shared";
import { PortShares } from "@/features/tunnels/port-shares";
import { RemoteShareDialog } from "@/features/tunnels/remote-share-dialog";
import { usePortShares } from "@/features/tunnels/use-tunnels";
import { formatPort } from "@/lib/format";
import type { Remote, RemotePort, RemoteProject, RemoteSnapshot } from "@/types";
import { AddressRow } from "./address-row";
import { remoteName } from "./remote-model";

function PortRow({
  remote,
  number,
  port,
  published,
}: {
  remote: Remote;
  number: number;
  /** `undefined` when the last look didn't list it. */
  port: RemotePort | undefined;
  published: boolean;
}) {
  const reachable = usePortShares(number, remote.id).length > 0 || published;
  return (
    <li>
      <div className="flex min-h-10.5 items-center gap-3 py-1.5 pr-2 pl-3.5">
        <span className="shrink-0 tabular-nums">{formatPort(number)}</span>{" "}
        <span className="min-w-0 flex-1 truncate text-muted-foreground">
          {reachable ? (port?.owner ?? "Owner not visible") : "Not reachable from here"}
        </span>
        {port && <RemoteShareDialog remote={remote} port={port} />}
      </div>
      <PortShares port={number} remoteId={remote.id} className="pr-2 pb-1.5 pl-3.5" />
    </li>
  );
}

/** The ports of a project, each followed by the addresses that lead to it. */
export function ProjectAddresses({
  remote,
  project,
  snapshot,
}: {
  remote: Remote;
  project: RemoteProject;
  snapshot: RemoteSnapshot;
}) {
  const addresses = snapshot.addresses.filter(({ projectId }) => projectId === project.id);
  // Such as one whose port is closed.
  const others = addresses.filter(({ localPort }) => localPort === null || !project.ports.includes(localPort));
  if (project.status === "stopped" && addresses.length + project.ports.length === 0) return null;
  return (
    <section aria-label="Addresses" className="space-y-2">
      <SectionHeader title="Addresses" />
      {addresses.length + project.ports.length === 0 ? (
        <p className="text-muted-foreground">No listening ports</p>
      ) : (
        <ul className="panel">
          {project.ports.map((number) => {
            const published = addresses.filter(({ localPort }) => localPort === number);
            return (
              <Fragment key={number}>
                <PortRow
                  remote={remote}
                  number={number}
                  port={snapshot.ports.find((candidate) => candidate.port === number)}
                  published={published.length > 0}
                />
                {published.map((address) => (
                  <AddressRow
                    key={address.id}
                    remoteId={remote.id}
                    remoteName={remoteName(remote)}
                    address={address}
                    showPort={false}
                  />
                ))}
              </Fragment>
            );
          })}
          {others.map((address) => (
            <AddressRow key={address.id} remoteId={remote.id} remoteName={remoteName(remote)} address={address} />
          ))}
        </ul>
      )}
    </section>
  );
}
