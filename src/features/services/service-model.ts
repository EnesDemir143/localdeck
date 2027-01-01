import type {
  Availability,
  ContainerEngine,
  ContainerInfo,
  ContainerState,
  ControlAction,
  Controls,
  ControlTarget,
  HostCapabilities,
  ServiceUnit,
  UnitState,
} from "@/types";

/** What a row says while an action goes on. */
export const UNDER_WAY: Record<ControlAction, string> = {
  start: "Starting…",
  stop: "Stopping…",
  restart: "Restarting…",
  forceStop: "Force stopping…",
};

export const VERB: Record<ControlAction, string> = {
  start: "Start",
  stop: "Stop",
  restart: "Restart",
  forceStop: "Force stop",
};

/** Why nothing else can be asked for until then. */
export const WAITS = "Another action is still under way";

/** What to ask before `forceStop`. `where` is the machine, in words. */
export const forceStopConfirmation = (name: string, where: string) => ({
  title: `Force stop ${name} on ${where}?`,
  description:
    "This ends it at once. It gets no chance to clean up, so unsaved work or in-flight writes can be lost. Use Stop first.",
  confirmLabel: "Force stop",
});

export type ServiceGroup = "attention" | "running" | "stopped";

export const GROUPS: ReadonlyArray<{ group: ServiceGroup; title: string }> = [
  { group: "attention", title: "Needs attention" },
  { group: "running", title: "Running" },
  { group: "stopped", title: "Stopped" },
];

/** One row: a systemd unit or a container. */
export type ServiceEntry = (
  | { kind: "unit"; source: ServiceUnit }
  | { kind: "container"; source: ContainerInfo }
) & {
  /** Left out where the page is about the project already. */
  project?: { name: string; to: string };
};

interface Look {
  group: ServiceGroup;
  dot: string;
  text: string;
}

const HOLLOW = "border border-muted-foreground/60";

const UNIT: Record<UnitState, Look> = {
  running: { group: "running", dot: "bg-live", text: "text-muted-foreground" },
  changing: { group: "running", dot: "bg-partial animate-pulse", text: "text-muted-foreground" },
  stopped: { group: "stopped", dot: HOLLOW, text: "text-muted-foreground" },
  failed: { group: "attention", dot: "bg-destructive", text: "text-destructive" },
};

const CONTAINER: Record<ContainerState, Look> = {
  running: { group: "running", dot: "bg-live", text: "text-muted-foreground" },
  unhealthy: { group: "attention", dot: "bg-partial", text: "text-warning" },
  finished: { group: "stopped", dot: HOLLOW, text: "text-muted-foreground" },
  failed: { group: "attention", dot: "bg-destructive", text: "text-destructive" },
  idle: { group: "stopped", dot: HOLLOW, text: "text-muted-foreground" },
};

const ENGINE: Record<ContainerEngine, string> = { docker: "Docker", podman: "Podman" };

/** What a row shows, whichever of the two it is about. */
export interface Service extends Look {
  target: ControlTarget;
  name: string;
  /** In the words of systemd or the container engine. */
  status: string;
  facts: string[];
  /** It runs, so it is stopped rather than started. */
  live: boolean;
  ports: readonly number[];
  cpuPercent: number | null;
  memoryBytes: number | null;
  controls: Controls;
}

export function describeService(entry: ServiceEntry): Service {
  const { id, name, status, cpuPercent, memoryBytes, controls } = entry.source;
  const common = { target: { kind: entry.kind, id }, name, status, cpuPercent, memoryBytes, controls };
  if (entry.kind === "unit") {
    const { state, scope, description, managed } = entry.source;
    const facts = [
      scope === "user" ? "User service" : "System service",
      managed ? "Started by LocalDeck" : null,
      description === "" || description === name ? null : description,
    ];
    return {
      ...common,
      ...UNIT[state],
      facts: facts.filter((fact) => fact !== null),
      live: state === "running" || state === "changing",
      ports: [],
    };
  }
  const { state, engine, image, ports } = entry.source;
  return {
    ...common,
    ...CONTAINER[state],
    facts: [`${ENGINE[engine]} container`, image],
    live: state === "running" || state === "unhealthy",
    ports,
  };
}

/** Every word must be part of the name, the facts or the project, or the beginning of a port. */
export function matchesService(entry: ServiceEntry, query: string): boolean {
  const { name, status, facts, ports } = describeService(entry);
  const text = [name, status, ...facts, entry.project?.name ?? ""].join("\n").toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word !== "")
    .every((word) => text.includes(word) || ports.some((port) => `:${port}`.startsWith(word.replace(/^:?/, ":"))));
}

/* ── What can't be done, and why ───────────────────────────────────────── */

const CAPABILITY: ReadonlyArray<{ of: keyof HostCapabilities; title: string }> = [
  { of: "userUnits", title: "User services" },
  { of: "systemUnits", title: "System services" },
  { of: "journal", title: "Logs of services" },
  { of: "docker", title: "Docker" },
  { of: "podman", title: "Podman" },
  { of: "startCommands", title: "Starting projects" },
];

export interface Limit {
  title: string | null;
  reason: string;
  fixCommand: string | null;
}

export const limitsOf = (capabilities: HostCapabilities): Limit[] =>
  CAPABILITY.flatMap(({ of, title }) => {
    const { available, reason, fixCommand } = capabilities[of];
    return available ? [] : [{ title, reason: reason ?? "It can't be used there.", fixCommand }];
  });

/** What the user could run to get more out of these controls, each command once. */
export function fixesOf(controls: readonly Controls[]): Limit[] {
  const fixes = new Map<string, Limit>();
  const add = ({ available, reason, fixCommand }: Availability) => {
    if (available || fixCommand === null || fixes.has(fixCommand)) return;
    fixes.set(fixCommand, { title: null, reason: reason ?? "Some actions aren't available.", fixCommand });
  };
  for (const { start, stop, restart, forceStop, logs } of controls) [start, stop, restart, forceStop, logs].forEach(add);
  return [...fixes.values()];
}
