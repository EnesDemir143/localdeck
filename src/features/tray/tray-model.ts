import { buildPortRows, formatEndpoint, matchesPortSearch, portDigits, type PortRow } from "@/features/ports/port-model";
import { isLive, tunnelTitle } from "@/features/tunnels/tunnel-model";
import { compareProjects } from "@/lib/project-list";
import { matchProject } from "@/lib/search";
import type { PortInfo, PortProcess, Project, Tunnel } from "@/types";

const MAX_STARTABLE = 4;

/** `projects`: a tree of projects and their ports. `ports`: every listening port in one list. */
export type TrayView = "projects" | "ports";

export interface RunningProject {
  project: Project;
  /** Its listening ports; while searching, only the matching ones unless the project itself matches. */
  ports: PortRow[];
}

export interface TrayList {
  running: RunningProject[];
  /** Ports without a project, or all of them in the `ports` view. */
  ports: PortRow[];
  tunnels: Tunnel[];
  startable: Project[];
  /** Rows in all sections; the ports inside a project are not counted. */
  count: number;
}

const byName = (a: Project, b: Project) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" });

/** What "Stop All Projects" stops: also what a search hides, but never an ignored project. */
export const runningProjects = (projects: readonly Project[]): Project[] =>
  projects.filter((project) => !project.ignored && project.runtimeStatus !== "stopped").sort(byName);

/** Every word must be part of the name or an address, or the start of a port. */
function matchesTunnel(tunnel: Tunnel, query: string): boolean {
  const ports = [tunnel.localPort, ...tunnel.routes.map((route) => route.localPort)];
  const texts = [tunnelTitle(tunnel), ...tunnel.routes.map((route) => route.url)].map((text) => text.toLowerCase());
  return query
    .toLowerCase()
    .split(/\s+/)
    .every((word) => {
      const digits = portDigits(word);
      if (digits !== null && ports.some((port) => port !== null && String(port).startsWith(digits))) return true;
      return texts.some((text) => text.includes(word));
    });
}

/** Everything the panel lists for `query`. `projects` includes ignored ones, whose ports have an owner too. */
export function buildTrayList(
  { projects, ports, tunnels }: { projects: readonly Project[]; ports: readonly PortInfo[]; tunnels: readonly Tunnel[] },
  view: TrayView,
  query: string,
): TrayList {
  const search = query.trim();
  const rows = buildPortRows(ports, projects);
  const matching = rows.filter((row) => matchesPortSearch(row, search));

  const running =
    view === "ports"
      ? []
      : runningProjects(projects).flatMap((project): RunningProject[] => {
          const itself = matchProject(project, ports, search);
          const own = (itself ? rows : matching).filter((row) => row.project?.id === project.id);
          return itself || own.length > 0 ? [{ project, ports: own }] : [];
        });
  const listedPorts = view === "ports" ? matching : matching.filter((row) => row.project === undefined);
  const listedTunnels = tunnels.filter(
    (tunnel) => (isLive(tunnel) || tunnel.canStart) && matchesTunnel(tunnel, search),
  );
  const startable = projects
    .filter(
      (project) =>
        !project.ignored &&
        project.runtimeStatus === "stopped" &&
        project.primaryCommand !== null &&
        matchProject(project, ports, search),
    )
    .sort(compareProjects)
    .slice(0, MAX_STARTABLE);

  return {
    running,
    ports: listedPorts,
    tunnels: listedTunnels,
    startable,
    count: running.length + listedPorts.length + listedTunnels.length + startable.length,
  };
}

/** The one process that holds the port, or `null` when there are several or none can be seen. */
export const soleOwner = ({ ownerVisible, processes }: PortInfo): PortProcess | null =>
  ownerVisible && processes.length === 1 ? processes[0] : null;

const processName = ({ name, pid }: PortProcess): string => name ?? `pid ${pid}`;

/** The names of the processes that hold a port. */
export const ownerLabel = ({ ownerVisible, processes }: PortInfo): string =>
  ownerVisible && processes.length > 0
    ? [...new Set(processes.map(processName))].join(", ")
    : "Owner not visible";

/** What "Copy address" copies: the URL, or a host and port that can be connected to. */
export function portAddress({ url, addresses, port }: PortInfo): string {
  if (url !== null) return url;
  const specific = addresses.find((address) => address !== "0.0.0.0" && address !== "::");
  return specific === undefined ? `localhost:${port}` : formatEndpoint(specific, port);
}
