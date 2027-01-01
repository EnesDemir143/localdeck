import { Network, Search, X } from "lucide-react";
import { memo, useMemo, useState } from "react";
import { Link } from "react-router";
import { EmptyState, Mono, PageHeader } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { formatListCount } from "@/lib/format";
import type { RemotePort } from "@/types";
import { RefreshButton } from "./refresh-button";
import { matchesRemotePort, remoteProjectPath } from "./remote-model";
import { useRemotePage } from "./RemoteLayout";

const PortRow = memo(function PortRow({
  remoteId,
  port: { port, projectId, owner, addresses },
  projectName,
}: {
  remoteId: number;
  port: RemotePort;
  projectName: string | undefined;
}) {
  const listening = addresses.join(", ");
  return (
    <TableRow>
      <TableCell>
        <Mono className="font-medium tabular-nums">{port}</Mono>
      </TableCell>
      <TableCell className="max-w-0">
        {projectId !== null && projectName !== undefined ? (
          <Link
            to={remoteProjectPath(remoteId, projectId)}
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
  );
});

/** `/remotes/:remoteId/ports`: every port something listens on there. */
export function RemotePortsPage() {
  const {
    remote,
    snapshot: { ports, projects },
  } = useRemotePage();
  const [search, setSearch] = useState("");
  const byId = useMemo(() => new Map(projects.map((project) => [project.id, project])), [projects]);
  const projectOf = ({ projectId }: RemotePort) => (projectId === null ? undefined : byId.get(projectId));
  const visible = ports.filter((port) => matchesRemotePort(port, projectOf(port), search));

  return (
    <section className="flex flex-col gap-4">
      <PageHeader
        title="Ports"
        count={`${formatListCount(visible.length, ports.length, "port")} on ${remote.name}`}
        actions={
          <>
            <InputGroup className="h-7 max-w-72">
              <InputGroupAddon>
                <Search aria-hidden className="size-3.5" />
              </InputGroupAddon>
              <InputGroupInput
                type="search"
                className="[&::-webkit-search-cancel-button]:hidden"
                aria-label="Search ports"
                placeholder="Port, project, owner…"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
              />
              {search !== "" && (
                <InputGroupAddon align="inline-end">
                  <button
                    type="button"
                    aria-label="Clear search"
                    className="rounded p-0.5 text-muted-foreground hover:text-foreground"
                    onClick={() => setSearch("")}
                  >
                    <X className="size-3.5" />
                  </button>
                </InputGroupAddon>
              )}
            </InputGroup>
            <RefreshButton remoteId={remote.id} />
          </>
        }
      />
      {ports.length === 0 ? (
        <EmptyState
          icon={Network}
          title="No listening ports found"
          description={`LocalDeck saw no port that something listens on at ${remote.name}.`}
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
                <PortRow key={port.id} remoteId={remote.id} port={port} projectName={projectOf(port)?.name} />
              ))}
            </TableBody>
          </Table>
        </div>
      )}
    </section>
  );
}
