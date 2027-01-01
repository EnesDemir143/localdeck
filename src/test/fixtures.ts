/**
 * Typed factories for tests only. Every factory returns a complete, valid object;
 * pass `overrides` to change what the test cares about. Defaults are fixed (no random
 * data), but ids repeat: pass distinct `id`/`pid`/`key` when a test needs several.
 */
import type {
  ActivityEvent,
  AppSnapshot,
  AttentionItem,
  Availability,
  Component,
  ContainerInfo,
  Controls,
  HostCapabilities,
  LocalServices,
  Metrics,
  PortInfo,
  PrimaryCommand,
  ProcessInfo,
  Project,
  Remote,
  RemoteActivityEvent,
  RemoteAddress,
  RemoteAgentAccess,
  RemoteCandidate,
  RemotePort,
  RemoteProject,
  RemoteSnapshot,
  ScannerStatus,
  ServiceUnit,
  Settings,
  Tunnel,
  TunnelOverview,
  TunnelTool,
  UpdateStatus,
} from "@/types";

/** A fixed "now" (epoch ms) used by every default timestamp. */
export const FIXTURE_NOW = 1_700_000_000_000;

export function makeMetrics(overrides: Partial<Metrics> = {}): Metrics {
  return { cpuPercent: 0, memoryBytes: 0, processCount: 0, ...overrides };
}

export function makeCommand(overrides: Partial<PrimaryCommand> = {}): PrimaryCommand {
  return {
    program: "bun",
    args: ["run", "dev"],
    cwd: "/home/dev/projects/localdeck",
    label: "bun run dev",
    script: "dev",
    ...overrides,
  };
}

export function makeProcess(overrides: Partial<ProcessInfo> = {}): ProcessInfo {
  return {
    pid: 4242,
    parentPid: null,
    name: "node",
    executable: "/usr/local/bin/node",
    args: ["node", "vite"],
    cwd: "/home/dev/projects/localdeck",
    cpuUsage: 1.5,
    memoryBytes: 120 * 1024 * 1024,
    startedAt: FIXTURE_NOW - 60_000,
    accessLevel: "full",
    origin: "external",
    componentId: null,
    depth: 0,
    ...overrides,
  };
}

export function makeComponent(overrides: Partial<Component> = {}): Component {
  return {
    id: "web",
    key: "web",
    name: "Web",
    kind: "web",
    detectedKind: "web",
    kindOverridden: false,
    technology: "Vite",
    rootPid: 4242,
    processIds: [4242],
    ports: [],
    status: "running",
    origin: "external",
    command: "vite --port 5173",
    metrics: makeMetrics({ cpuPercent: 1.5, memoryBytes: 120 * 1024 * 1024, processCount: 1 }),
    ...overrides,
  };
}

export function makePort(overrides: Partial<PortInfo> = {}): PortInfo {
  const port = overrides.port ?? 3000;
  return {
    id: `tcp:${port}`,
    port,
    addresses: ["127.0.0.1"],
    transport: "tcp",
    processes: [{ pid: 4242, name: "node", startedAt: FIXTURE_NOW - 60_000 }],
    ownerVisible: true,
    ownership: "unassigned",
    projectId: null,
    componentId: null,
    http: "none",
    isHttp: false,
    url: null,
    ...overrides,
  };
}

export function makeAttention(overrides: Partial<AttentionItem> = {}): AttentionItem {
  return {
    id: "port-conflict:3000",
    kind: "portConflict",
    message: "Port 3000 is also used by another project",
    dismissible: false,
    ...overrides,
  };
}

export function makeActivity(overrides: Partial<ActivityEvent> = {}): ActivityEvent {
  return {
    id: 1,
    projectId: 1,
    kind: "projectStarted",
    metadata: { detected: false },
    message: "localdeck started",
    createdAt: FIXTURE_NOW,
    ...overrides,
  };
}

/** A stopped project with no components, processes or ports. */
export function makeProject(overrides: Partial<Project> = {}): Project {
  return {
    id: 1,
    name: "localdeck",
    detectedName: "localdeck",
    rootPath: "/home/dev/projects/localdeck",
    rootKind: "git",
    runtimeStatus: "stopped",
    stopPending: false,
    attention: [],
    stack: [],
    packageManager: null,
    components: [],
    processes: [],
    ports: [],
    primaryUrl: null,
    primaryCommand: null,
    launchProfiles: [],
    overrides: {
      displayName: null,
      primaryUrl: null,
      preferredEditor: null,
      preferredTerminal: null,
      autoRestart: false,
    },
    metrics: makeMetrics(),
    firstSeenAt: FIXTURE_NOW - 86_400_000,
    lastSeenAt: FIXTURE_NOW,
    favorite: false,
    ignored: false,
    recentActivity: [],
    ...overrides,
  };
}

/** A running project: one Vite web component on :3000 with a URL and a start command. */
export function makeRunningProject(overrides: Partial<Project> = {}): Project {
  const rootPath = overrides.rootPath ?? "/home/dev/projects/localdeck";
  return makeProject({
    runtimeStatus: "running",
    stack: [{ id: "vite", label: "Vite" }],
    packageManager: "bun",
    components: [makeComponent({ ports: [3000] })],
    processes: [makeProcess({ componentId: "web" })],
    ports: [3000],
    primaryUrl: { url: "http://localhost:3000", source: "webComponent" },
    primaryCommand: makeCommand({ cwd: rootPath }),
    metrics: makeMetrics({ cpuPercent: 4.2, memoryBytes: 286 * 1024 * 1024, processCount: 1 }),
    ...overrides,
  });
}

export function makeScanner(overrides: Partial<ScannerStatus> = {}): ScannerStatus {
  return {
    intervalMs: 2000,
    scanCount: 1,
    lastScanMs: 12,
    processAccess: { total: 100, full: 100, partial: 0, unavailable: 0 },
    socketsAvailable: true,
    socketError: null,
    socketsSkipped: 0,
    persistenceError: null,
    platform: "macos",
    ...overrides,
  };
}

/** An active public Quick Tunnel to :3000 that LocalDeck started. */
export function makeTunnel(overrides: Partial<Tunnel> = {}): Tunnel {
  return {
    id: "share:1",
    remoteId: null,
    provider: "cloudflareQuick",
    name: null,
    status: "active",
    reach: "public",
    routes: [{ url: "https://quick-fox.trycloudflare.com", service: "http://localhost:3000", localPort: 3000 }],
    localPort: 3000,
    managed: true,
    canStart: false,
    canStop: true,
    runsElsewhere: false,
    allowedEmails: [],
    error: null,
    needsSetup: false,
    startedAt: FIXTURE_NOW - 60_000,
    hasLog: true,
    ...overrides,
  };
}

export function makeTool(overrides: Partial<TunnelTool> = {}): TunnelTool {
  return {
    state: "ready",
    version: null,
    message: null,
    fixCommand: null,
    signIn: "notNeeded",
    signInError: null,
    ...overrides,
  };
}

/** No tunnels, both tools ready. */
export function makeTunnels(overrides: Partial<TunnelOverview> = {}): TunnelOverview {
  return {
    tunnels: [],
    cloudflared: makeTool({ version: "2026.12.2" }),
    tailscale: makeTool({ version: "1.106.7" }),
    accountChecked: true,
    ...overrides,
  };
}

export function makeSnapshot(overrides: Partial<AppSnapshot> = {}): AppSnapshot {
  return {
    projects: [],
    ports: [],
    tunnels: makeTunnels(),
    scanner: makeScanner(),
    updatedAt: FIXTURE_NOW,
    ...overrides,
  };
}

export function makeRemote(overrides: Partial<Remote> = {}): Remote {
  return { id: 1, target: "box-agent", name: "box", alias: null, agentAccess: makeRemoteAgentAccess(), ...overrides };
}

/** Everything off, as for a remote that was just added. */
export function makeRemoteAgentAccess(overrides: Partial<RemoteAgentAccess> = {}): RemoteAgentAccess {
  return {
    readLogs: false,
    control: false,
    forwardPorts: false,
    privateTunnels: false,
    publicTunnels: false,
    ...overrides,
  };
}

export function makeAvailability(overrides: Partial<Availability> = {}): Availability {
  return { available: true, reason: null, fixCommand: null, ...overrides };
}

/** Of something that runs. */
export function makeControls(overrides: Partial<Controls> = {}): Controls {
  return {
    start: makeAvailability({ available: false, reason: "It is running already." }),
    stop: makeAvailability(),
    restart: makeAvailability(),
    forceStop: makeAvailability(),
    logs: makeAvailability(),
    ...overrides,
  };
}

/** A server with user services and Podman, but without Docker. */
export function makeCapabilities(overrides: Partial<HostCapabilities> = {}): HostCapabilities {
  return {
    userUnits: makeAvailability(),
    systemUnits: makeAvailability({ available: false, reason: "Only an administrator may change system services." }),
    journal: makeAvailability(),
    docker: makeAvailability({ available: false, reason: "Docker isn't installed." }),
    podman: makeAvailability(),
    startCommands: makeAvailability(),
    ...overrides,
  };
}

export function makeServiceUnit(overrides: Partial<ServiceUnit> = {}): ServiceUnit {
  return {
    id: "user:web.service",
    scope: "user",
    name: "web.service",
    description: "Web",
    state: "running",
    status: "active (running)",
    managed: false,
    projectId: "/srv/web",
    cpuPercent: 1.5,
    memoryBytes: 120 * 1024 * 1024,
    controls: makeControls(),
    ...overrides,
  };
}

export function makeRemoteActivity(overrides: Partial<RemoteActivityEvent> = {}): RemoteActivityEvent {
  return {
    id: 1,
    kind: "restarted",
    target: "web",
    projectId: "/srv/web",
    result: "done",
    detail: null,
    byAgent: false,
    createdAt: FIXTURE_NOW,
    ...overrides,
  };
}

export function makeLocalServices(overrides: Partial<LocalServices> = {}): LocalServices {
  return {
    capabilities: makeCapabilities(),
    units: [makeServiceUnit({ projectId: null })],
    containers: [makeContainer()],
    notes: [],
    checkedAt: FIXTURE_NOW,
    ...overrides,
  };
}

export function makeRemoteCandidate(overrides: Partial<RemoteCandidate> = {}): RemoteCandidate {
  return { target: "box-agent", hostName: "100.64.0.7", user: "agent", online: true, added: false, ...overrides };
}

export function makeContainer(overrides: Partial<ContainerInfo> = {}): ContainerInfo {
  return {
    id: "podman:3f2a",
    engine: "podman",
    name: "db",
    image: "postgres:18",
    state: "running",
    status: "Up 9 days (healthy)",
    ports: [],
    cpuPercent: 0.5,
    memoryBytes: 64 * 1024 * 1024,
    controls: makeControls(),
    ...overrides,
  };
}

/** One Node service on :3000, published at `makeRemoteAddress()`. */
export function makeRemoteProject(overrides: Partial<RemoteProject> = {}): RemoteProject {
  return {
    id: "/srv/web",
    name: "web",
    detectedName: "web",
    favorite: false,
    rootPath: "/srv/web",
    status: "running",
    ports: [3000],
    url: "https://box.tail1234.ts.net",
    processes: [{ pid: 812, name: "node", service: "web.service", memoryBytes: 120 * 1024 * 1024, cpuPercent: 1.5 }],
    containers: [],
    units: [makeServiceUnit()],
    memoryBytes: 120 * 1024 * 1024,
    cpuPercent: 1.5,
    controls: makeControls(),
    primaryCommand: null,
    launchProfiles: [],
    ...overrides,
  };
}

export function makeRemotePort(overrides: Partial<RemotePort> = {}): RemotePort {
  const port = overrides.port ?? 3000;
  return { id: `tcp:${port}`, port, addresses: ["127.0.0.1"], owner: "node", projectId: "/srv/web", onLoopback: true, ...overrides };
}

/** A tailnet address that leads to :3000. */
export function makeRemoteAddress(overrides: Partial<RemoteAddress> = {}): RemoteAddress {
  return {
    id: "serve:443:/",
    url: "https://box.tail1234.ts.net",
    reach: "tailnet",
    service: "http://127.0.0.1:3000",
    localPort: 3000,
    listening: true,
    projectId: "/srv/web",
    managed: false,
    ...overrides,
  };
}

/** A server with the one project, its port and its address. */
export function makeRemoteSnapshot(overrides: Partial<RemoteSnapshot> = {}): RemoteSnapshot {
  return {
    remoteId: 1,
    hostName: "box",
    capabilities: makeCapabilities(),
    projects: [makeRemoteProject()],
    units: [makeServiceUnit()],
    ports: [makeRemotePort()],
    addresses: [makeRemoteAddress()],
    tunnels: [],
    cloudflared: makeTool({ version: "2026.12.2" }),
    tailscale: makeTool({ version: "1.106.7" }),
    notes: [],
    checkedAt: FIXTURE_NOW,
    ...overrides,
  };
}

export function makeSettings(overrides: Partial<Settings> = {}): Settings {
  return {
    theme: "system",
    launchAtLogin: false,
    preferredEditor: null,
    forgetAfterDays: null,
    preferredTerminal: null,
    notificationsEnabled: true,
    globalShortcut: null,
    agentAccess: "off",
    checkForUpdates: true,
    ...overrides,
  };
}

/** 0.5.0 is out, and this copy of 0.4.0 can install it itself. */
export function makeUpdateStatus(overrides: Partial<UpdateStatus> = {}): UpdateStatus {
  return {
    phase: "available",
    install: "selfInstall",
    currentVersion: "0.4.0",
    version: "0.5.0",
    notes: "Start and stop projects on your servers.",
    skipped: false,
    downloadedBytes: 0,
    totalBytes: null,
    lastCheckedAt: FIXTURE_NOW,
    error: null,
    ...overrides,
  };
}
