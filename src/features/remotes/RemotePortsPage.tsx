import { Copy, Network, Search } from "lucide-react";
import { memo, useCallback, useMemo, useState } from "react";
import { Link } from "react-router";
import { EmptyState, Mono, PageHeader } from "@/components/shared";
import { SearchField } from "@/components/shared/search-field";
import { Button } from "@/components/ui/button";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { formatEndpoint } from "@/features/ports/port-model";
import { NextFreePort } from "@/features/ports/next-free-port";
import { RemoteShareDialog } from "@/features/tunnels/remote-share-dialog";
import { PortShares } from "@/features/tunnels/port-shares";
import { usePortShares } from "@/features/tunnels/use-tunnels";
import { copyToClipboard, runAction } from "@/lib/actions";
import { formatListCount } from "@/lib/format";
import { suggestRemoteFreePort } from "@/lib/tauri";
import type { Remote, RemoteAddress, RemotePort } from "@/types";
import { AddressRow } from "./address-row";
import { RefreshButton } from "./refresh-button";
import { matchesRemotePort, remoteName, remoteProjectPath } from "./remote-model";
import { useRemotePage } from "./RemoteLayout";

/** Where a port can be reached, and what can be done with it. */
function PortDetail({
  remote,
  port,
  addresses,
}: {
  remote: Remote;
  port: RemotePort;
  addresses: readonly RemoteAddress[];
}) {
  const suggest = useCallback((preferred: number) => suggestRemoteFreePort(remote.id, preferred), [remote.id]);
  const shared = usePortShares(port.port, remote.id).length > 0;
  const published = addresses.filter(({ localPort }) => localPort === port.port);
  return (
    <div role="region" aria-label={`Port ${port.port} details`} className="space-y-3 px-2 py-3 text-sm">
      <p className="flex flex-wrap gap-x-3 gap-y-0.5">
        <span className="text-muted-foreground">Listening on</span>
        {port.addresses.map((address) => (
          <Mono key={address}>{formatEndpoint(address, port.port)}</Mono>
        ))}
      </p>
      {published.length === 0 && !shared && <p className="text-muted-foreground">Not reachable from here</p>}
      {published.length > 0 && (
        <ul aria-label={`Addresses of :${port.port}`} className="divide-y">
          {published.map((address) => (
            <AddressRow key={address.id} remoteId={remote.id} remoteName={remoteName(remote)} address={address} />
          ))}
        </ul>
      )}
      <PortShares port={port.port} remoteId={remote.id} />
      <NextFreePort port={port.port} suggest={suggest} />
      <div className="flex flex-wrap items-center gap-2">
        <RemoteShareDialog remote={remote} port={port} />
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={() =>
            void runAction("Copy port", () => copyToClipboard(String(port.port)), { success: `Copied ${port.port}` })
          }
        >
          <Copy aria-hidden />
          Copy port
        </Button>
      </div>
    </div>
  );
}

const PortRow = memo(function PortRow({
  remote,
  port,
  addresses: published,
  projectName,
  open,
  onToggle,
}: {
  remote: Remote;
  port: RemotePort;
  addresses: readonly RemoteAddress[];
  projectName: string | undefined;
  open: boolean;
  onToggle: (portId: string) => void;
}) {
  const { id, projectId, owner, addresses } = port;
  const listening = addresses.join(", ");
  const detailId = `remote-port-${id}`;
  return (
    <>
      <TableRow data-state={open ? "selected" : undefined} className="cursor-pointer" onClick={() => onToggle(id)}>
        <TableCell>
          <button
            type="button"
            aria-expanded={open}
            aria-controls={open ? detailId : undefined}
            aria-label={`Port ${port.port}`}
            className="-mx-1 rounded px-1 font-mono font-medium text-link tabular-nums outline-none focus-visible:ring-1 focus-visible:ring-ring/50"
          >
            {port.port}
          </button>
        </TableCell>
        <TableCell className="max-w-0">
          {projectId !== null && projectName !== undefined ? (
            <Link
              to={remoteProjectPath(remote.id, projectId)}
              onClick={(event) => event.stopPropagation()}
              className="block truncate font-medium underline-offset-2 hover:underline focus-visible:underline"
            >
              {projectName}
            </Link>
          ) : (
            <span className="text-muted-foreground/40">—</span>
          )}
        </TableCell>
        <TableCell className="max-w-0">
          {owner === null ? (
            <span className="block truncate text-muted-foreground" title="Owner not visible">
              Owner not visible
            </span>
          ) : (
            <Mono className="block truncate" title={owner}>
              {owner}
            </Mono>
          )}
        </TableCell>
        <TableCell className="max-w-0">
          <Mono className="block truncate text-muted-foreground" title={listening}>
            {listening}
          </Mono>
        </TableCell>
      </TableRow>
      {open && (
        <TableRow id={detailId} className="bg-muted/30 hover:bg-muted/30">
          <TableCell colSpan={4} className="p-0 whitespace-normal">
            <PortDetail remote={remote} port={port} addresses={published} />
          </TableCell>
        </TableRow>
      )}
    </>
  );
});

/** `/remotes/:remoteId/ports`: every port something listens on there. */
export function RemotePortsPage() {
  const {
    remote,
    snapshot: { ports, projects, addresses },
  } = useRemotePage();
  const [search, setSearch] = useState("");
  const [openId, setOpenId] = useState<string | null>(null);
  const toggle = useCallback((portId: string) => setOpenId((open) => (open === portId ? null : portId)), []);
  const name = remoteName(remote);
  const byId = useMemo(() => new Map(projects.map((project) => [project.id, project])), [projects]);
  const projectOf = ({ projectId }: RemotePort) => (projectId === null ? undefined : byId.get(projectId));
  const visible = ports.filter((port) => matchesRemotePort(port, projectOf(port), search));

  return (
    <section className="flex flex-col gap-4">
      <PageHeader
        title="Ports"
        count={`${formatListCount(visible.length, ports.length, "port")} on ${name}`}
        actions={
          <>
            <SearchField label="Search ports" placeholder="Port, project, owner…" value={search} onChange={setSearch} />
            <RefreshButton remoteId={remote.id} />
          </>
        }
      />
      {ports.length === 0 ? (
        <EmptyState
          icon={Network}
          title="No listening ports found"
          description={`LocalDeck saw no port that something listens on at ${name}.`}
        />
      ) : visible.length === 0 ? (
        <EmptyState
          icon={Search}
          title="No ports match"
          description="Nothing listening there matches the search."
          action={
            <Button variant="outline" size="sm" onClick={() => setSearch("")}>
              Show all ports
            </Button>
          }
        />
      ) : (
        <div className="panel px-1.5">
          <Table className="table-fixed">
            <TableHeader>
              <TableRow className="hover:bg-transparent">
                <TableHead className="w-20">Port</TableHead>
                <TableHead>Project</TableHead>
                <TableHead>Owner</TableHead>
                <TableHead>Addresses</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {visible.map((port) => (
                <PortRow
                  key={port.id}
                  remote={remote}
                  port={port}
                  addresses={addresses}
                  projectName={projectOf(port)?.name}
                  open={port.id === openId}
                  onToggle={toggle}
                />
              ))}
            </TableBody>
          </Table>
        </div>
      )}
    </section>
  );
}
