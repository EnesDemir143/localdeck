import type { Tunnel, TunnelProvider, TunnelReach, TunnelRoute, TunnelStatus } from "@/types";

export const PROVIDER_LABEL: Record<TunnelProvider, string> = {
  cloudflareQuick: "Cloudflare Quick Tunnel",
  cloudflareNamed: "Cloudflare Named Tunnel",
  tailscaleServe: "Tailscale Serve",
  tailscaleFunnel: "Tailscale Funnel",
  sshForward: "SSH port forwarding",
};

/** Who can open the address. Always shown as words, never by colour alone. */
export const REACH: Record<TunnelReach, { label: string; className: string }> = {
  public: { label: "Public", className: "text-warning" },
  invited: { label: "Invited emails only", className: "text-muted-foreground" },
  tailnet: { label: "Tailnet only", className: "text-muted-foreground" },
  access: { label: "Allowed people only", className: "text-muted-foreground" },
  thisDevice: { label: "This device only", className: "text-muted-foreground" },
};

export const STATUS: Record<TunnelStatus, { label: string; dot: string; className: string }> = {
  connecting: { label: "Connecting…", dot: "bg-partial animate-pulse", className: "text-muted-foreground" },
  active: { label: "Active", dot: "bg-live", className: "text-success" },
  stopping: { label: "Stopping…", dot: "bg-live animate-pulse", className: "text-muted-foreground" },
  stopped: {
    label: "Not running",
    dot: "border border-muted-foreground/60",
    className: "text-muted-foreground",
  },
  failed: { label: "Failed", dot: "bg-destructive", className: "text-destructive" },
};

/** Something of it is running, or about to. */
export const isLive = (tunnel: Tunnel): boolean => tunnel.status !== "stopped" && tunnel.status !== "failed";

/** What lists call a tunnel: its own name, or else the port it shares. */
export function tunnelTitle(tunnel: Tunnel): string {
  if (tunnel.name !== null) return tunnel.name;
  return tunnel.localPort === null ? PROVIDER_LABEL[tunnel.provider] : `:${tunnel.localPort}`;
}

export const stripScheme = (url: string): string => url.replace(/^https?:\/\//, "").replace(/\/$/, "");

/** A live tunnel's address for a local port, and where it is in `tunnel.routes`. */
export interface PortShare {
  tunnel: Tunnel;
  /** `null` while the address isn't known yet. */
  route: TunnelRoute | null;
  routeIndex: number;
}

/** Every address under which `port` can be reached, or soon will be. */
export function sharesOfPort(tunnels: readonly Tunnel[], port: number): PortShare[] {
  return tunnels.filter(isLive).flatMap((tunnel): PortShare[] => {
    const shares = tunnel.routes.flatMap((route, routeIndex) =>
      route.localPort === port ? [{ tunnel, route, routeIndex }] : [],
    );
    if (shares.length > 0 || tunnel.routes.length > 0 || tunnel.localPort !== port) return shares;
    return [{ tunnel, route: null, routeIndex: 0 }];
  });
}

/** The ports on this machine that a tunnel leads to. */
function localPorts(tunnel: Tunnel): number[] {
  const ports = tunnel.routes.length > 0 ? tunnel.routes.map((route) => route.localPort) : [tunnel.localPort];
  return [...new Set(ports.filter((port) => port !== null))];
}

/**
 * The status as a row shows it: a connected tunnel is only half working while nothing listens behind it.
 * `listening` is `null` when the ports can't be read.
 */
export function describeStatus(
  tunnel: Tunnel,
  listening: ReadonlySet<number> | null,
): { label: string; dot: string; className: string } {
  const status = STATUS[tunnel.status];
  if (listening === null || (tunnel.status !== "active" && tunnel.status !== "connecting")) return status;
  const closed = localPorts(tunnel).filter((port) => !listening.has(port));
  if (closed.length === 0) return status;
  const problem = `Nothing is listening on ${closed.map((port) => `:${port}`).join(", ")}`;
  return tunnel.status === "connecting"
    ? { ...status, label: `${status.label} ${problem}` }
    : { label: problem, dot: "bg-partial", className: "text-warning" };
}
