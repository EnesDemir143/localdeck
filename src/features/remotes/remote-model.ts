import { portDigits } from "@/features/ports/port-model";
import type { Platform, Remote, RemoteAddress, RemotePort, RemoteProject } from "@/types";

export const thisDevice = (platform: Platform): string => (platform === "macos" ? "This Mac" : "This computer");

/** What the user calls it, or else its own host name. */
export const remoteName = ({ alias, name }: Remote): string => alias ?? name;

export type RemotePageRoute = "/services" | "/ports" | "/tunnels" | "/activity" | "/settings";

export const remotePath = (remoteId: number, page: "" | RemotePageRoute = ""): string =>
  `/remotes/${remoteId}${page}`;

export const remoteProjectPath = (remoteId: number, projectId: string): string =>
  `/remotes/${remoteId}/projects/${encodeURIComponent(projectId)}`;

/** The target, where the name alone doesn't tell two remotes apart. */
export const ambiguousTarget = (remote: Remote, remotes: readonly Remote[]): string | null =>
  remotes.some((other) => other.id !== remote.id && remoteName(other) === remoteName(remote)) ? remote.target : null;

/** Every word of `query` must be part of a text, or the beginning of a port. */
function matches(query: string, texts: readonly (string | null)[], ports: readonly number[]): boolean {
  const entries = texts.flatMap((text) => (text === null ? [] : [text.toLowerCase()]));
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((token) => token !== "" && token !== "~")
    .every((token) => {
      const digits = portDigits(token);
      if (digits !== null && ports.some((port) => String(port).startsWith(digits))) return true;
      // `~/web` is part of `/home/ada/web`.
      const needle = token.startsWith("~/") ? token.slice(1) : token;
      return entries.some((entry) => entry.includes(needle));
    });
}

export const matchesRemoteProject = ({ name, rootPath, ports }: RemoteProject, query: string): boolean =>
  matches(query, [name, rootPath], ports);

export const matchesRemotePort = (
  { port, owner, addresses }: RemotePort,
  project: RemoteProject | undefined,
  query: string,
): boolean => matches(query, [owner, project?.name ?? null, ...addresses], [port]);

/** The port a project is known by: the one behind its address, otherwise its first. */
export function mainRemotePort({ url, ports }: RemoteProject, addresses: readonly RemoteAddress[]): number | null {
  const published = url === null ? undefined : addresses.find((address) => address.url === url);
  return published?.localPort ?? ports[0] ?? null;
}

/** Whether something answers behind an address, as far as the server could tell. */
export function describeAddress({ listening, localPort }: RemoteAddress): {
  label: string;
  dot: string;
  className: string;
} {
  if (listening === true) return { label: "Active", dot: "bg-live", className: "text-success" };
  if (listening === false) {
    return {
      label: localPort === null ? "Nothing is listening behind it" : `Nothing is listening on :${localPort}`,
      dot: "bg-partial",
      className: "text-warning",
    };
  }
  return {
    label: "Not known if something is listening",
    dot: "border border-muted-foreground/60",
    className: "text-muted-foreground",
  };
}
