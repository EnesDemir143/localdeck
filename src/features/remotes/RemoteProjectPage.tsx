import { ExternalLink, SearchX } from "lucide-react";
import type { ReactNode } from "react";
import { useParams } from "react-router";
import { CopyButton, EmptyState, Mono, SectionHeader, StatusBadge } from "@/components/shared";
import { ActionButton } from "@/components/shared/action-button";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { formatBytes, formatPort, formatPortList, shortenHome } from "@/lib/format";
import { cn } from "@/lib/utils";
import type { ContainerState, Remote, RemoteAddress, RemoteContainer, RemoteProcess, RemoteProject } from "@/types";
import { AddressRow, openAddress } from "./address-row";
import { RefreshButton } from "./refresh-button";
import { RemoteIcon } from "./remote-icon";
import { useRemotePage } from "./RemoteLayout";

function Header({
  remote,
  project,
  address,
}: {
  remote: Remote;
  project: RemoteProject;
  /** The address to open. */
  address: RemoteAddress | undefined;
}) {
  const { name, status, rootPath } = project;
  return (
    <header className="flex flex-wrap items-center justify-between gap-x-4 gap-y-3">
      <div className="flex min-w-0 flex-1 basis-80 items-center gap-3.5">
        <RemoteIcon project={project} className="size-14" />
        <div className="min-w-0 space-y-0.5">
          <h1 className="truncate text-xl font-bold tracking-tight" title={name}>
            {name}
          </h1>
          <div className="flex flex-wrap items-center gap-x-2.5 text-xs text-muted-foreground">
            <StatusBadge status={status} />
            <span title={remote.target}>on {remote.name}</span>
          </div>
          {rootPath !== null && (
            <div className="flex min-w-0 items-center text-xs text-muted-foreground">
              <span className="mr-1 min-w-0 truncate" title={rootPath}>
                {shortenHome(rootPath)}
              </span>
              <CopyButton value={rootPath} label="Copy path" />
            </div>
          )}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Project actions">
        {address && (
          <ActionButton
            label="Open"
            icon={ExternalLink}
            variant="default"
            onClick={() => void openAddress(remote.id, address)}
          />
        )}
        <RefreshButton remoteId={remote.id} />
      </div>
    </header>
  );
}

function Figure({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col-reverse">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="text-xl font-semibold tabular-nums">{children}</dd>
    </div>
  );
}

function Addresses({
  remoteId,
  addresses,
  unpublished,
}: {
  remoteId: number;
  addresses: readonly RemoteAddress[];
  unpublished: readonly number[];
}) {
  return (
    <section aria-label="Address" className="space-y-2">
      <SectionHeader title="Address" />
      {addresses.length + unpublished.length === 0 ? (
        <p className="text-muted-foreground">No listening ports</p>
      ) : (
        <ul className="panel">
          {addresses.map((address) => (
            <AddressRow key={address.id} remoteId={remoteId} address={address} />
          ))}
          {unpublished.map((port) => (
            <li key={port} className="flex min-h-10.5 items-center gap-3 py-1.5 pr-3.5 pl-3.5">
              <span className="tabular-nums">{formatPort(port)}</span>{" "}
              <span className="text-muted-foreground">Not reachable from here</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

const CONTAINER: Record<ContainerState, { dot: string; text: string }> = {
  running: { dot: "bg-live", text: "text-muted-foreground" },
  unhealthy: { dot: "bg-partial", text: "text-warning" },
  finished: { dot: "border border-muted-foreground/60", text: "text-muted-foreground" },
  failed: { dot: "bg-destructive", text: "text-destructive" },
  idle: { dot: "border border-muted-foreground/60", text: "text-muted-foreground" },
};

function Containers({ containers }: { containers: readonly RemoteContainer[] }) {
  if (containers.length === 0) return null;
  return (
    <section aria-label="Containers" className="space-y-2">
      <SectionHeader title="Containers" count={containers.length} />
      <ul className="panel">
        {containers.map(({ id, name, image, state, status, ports }) => (
          <li key={id} className="flex min-h-10.5 flex-wrap items-center gap-x-3 gap-y-0.5 px-3.5 py-1.5">
            <span aria-hidden className={cn("size-2 shrink-0 rounded-full", CONTAINER[state].dot)} />
            <span className="min-w-0 truncate font-medium">{name}</span>{" "}
            <Mono className="min-w-0 flex-1 basis-32 truncate text-muted-foreground" title={image}>
              {image}
            </Mono>{" "}
            {ports.length > 0 && (
              <span className="shrink-0 text-xs text-muted-foreground tabular-nums">{formatPortList(ports)}</span>
            )}{" "}
            <span className={cn("shrink-0 text-xs", CONTAINER[state].text)}>{status}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Processes({ processes }: { processes: readonly RemoteProcess[] }) {
  if (processes.length === 0) return null;
  return (
    <section aria-label="Processes" className="space-y-2">
      <SectionHeader title="Processes" count={processes.length} />
      <div className="panel px-1.5">
        <Table>
          <TableHeader>
            <TableRow className="hover:bg-transparent">
              <TableHead>Name</TableHead>
              <TableHead>Service</TableHead>
              <TableHead>Memory</TableHead>
              <TableHead>PID</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {processes.map(({ pid, name, service, memoryBytes }) => (
              <TableRow key={pid}>
                <TableCell>{name}</TableCell>
                <TableCell className="text-muted-foreground">{service ?? "—"}</TableCell>
                <TableCell className="tabular-nums">{formatBytes(memoryBytes)}</TableCell>
                <TableCell>
                  <Mono className="tabular-nums">{pid}</Mono>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
    </section>
  );
}

/** `/remotes/:remoteId/projects/:projectId`: what runs there and where to open it. Nothing here changes the server. */
export function RemoteProjectPage() {
  const { remote, snapshot } = useRemotePage();
  const { projectId } = useParams<{ projectId: string }>();
  const project = snapshot.projects.find(({ id }) => id === projectId);
  if (!project) {
    return (
      <EmptyState
        icon={SearchX}
        title="Project not found"
        description={`It doesn't run on ${remote.name} any more, or the link is out of date. Pick another one in the sidebar.`}
        action={<RefreshButton remoteId={remote.id} />}
      />
    );
  }

  const { processes, containers, memoryBytes, url, ports } = project;
  const addresses = snapshot.addresses.filter((address) => address.projectId === project.id);
  const unpublished = ports.filter((port) => !addresses.some(({ localPort }) => localPort === port));
  return (
    <div className="flex flex-col gap-6">
      <Header remote={remote} project={project} address={addresses.find((address) => address.url === url)} />
      {/* What containers use is not known: without a process there is nothing to sum up. */}
      {processes.length > 0 && (
        <dl aria-label="Overview" className="flex flex-wrap gap-x-10 gap-y-3">
          <Figure label={containers.length > 0 ? "Memory, without containers" : "Memory"}>
            {formatBytes(memoryBytes)}
          </Figure>
          <Figure label="Processes">{processes.length}</Figure>
        </dl>
      )}
      <Addresses remoteId={remote.id} addresses={addresses} unpublished={unpublished} />
      <Containers containers={containers} />
      <Processes processes={processes} />
    </div>
  );
}
