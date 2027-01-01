import { ExternalLink, Folder, Network, Plus, Server, Settings, Waypoints } from "lucide-react";
import { openAddress } from "@/features/remotes/address-row";
import { ambiguousTarget, remotePath, remoteProjectPath } from "@/features/remotes/remote-model";
import { REACH, stripScheme } from "@/features/tunnels/tunnel-model";
import { formatPortList } from "@/lib/format";
import type { Remote, RemoteSnapshot } from "@/types";
import type { PaletteItem } from "./palette-items";

/** The other devices, and the way to one more. */
export function deviceItems(
  deviceId: number | null,
  remotes: readonly Remote[],
  here: string,
  navigate: (to: string) => void,
  addRemote: () => void,
): PaletteItem[] {
  const devices = [
    { id: null, name: here, target: null, to: "/" },
    ...remotes.map((remote) => ({
      id: remote.id,
      name: remote.name,
      target: ambiguousTarget(remote, remotes),
      to: remotePath(remote.id),
    })),
  ];
  return [
    ...devices
      .filter(({ id }) => id !== deviceId)
      .map(
        ({ id, name, target, to }): PaletteItem => ({
          id: `device:${id ?? "this"}`,
          group: "navigate",
          label: `Switch to ${name}`,
          meta: target ?? undefined,
          icon: Server,
          run: () => navigate(to),
        }),
      ),
    { id: "add-remote", group: "navigate", label: "Add remote…", icon: Plus, run: addRemote },
  ];
}

/** What can be done on a remote: open its pages and the addresses that may answer. */
export function remoteItems(
  remoteId: number,
  snapshot: RemoteSnapshot | null,
  navigate: (to: string) => void,
): PaletteItem[] {
  const pages = [
    { to: remotePath(remoteId, "/ports"), label: "Go to Ports", icon: Network },
    { to: remotePath(remoteId, "/tunnels"), label: "Go to Tunnels", icon: Waypoints },
    { to: "/settings", label: "Go to Settings", icon: Settings },
  ];
  const projects = snapshot?.projects ?? [];
  return [
    ...pages.map(
      ({ to, label, icon }): PaletteItem => ({
        id: `nav:${to}`,
        group: "navigate",
        label,
        icon,
        run: () => navigate(to),
      }),
    ),
    ...projects.map(
      ({ id, name, ports, rootPath }): PaletteItem => ({
        id: `remote-project:${id}`,
        group: "projects",
        label: name,
        meta: ports.length > 0 ? formatPortList(ports, 2) : undefined,
        icon: Folder,
        extra: [rootPath, ...ports.map((port) => `:${port}`)].join(" ").toLowerCase(),
        run: () => navigate(remoteProjectPath(remoteId, id)),
      }),
    ),
    ...(snapshot?.addresses ?? [])
      .filter(({ listening }) => listening !== false)
      .map(
        (address): PaletteItem => ({
          id: `remote-open:${address.id}`,
          group: "tunnels",
          label: `Open ${stripScheme(address.url)}`,
          meta: projects.find(({ id }) => id === address.projectId)?.name,
          icon: ExternalLink,
          portNumber: address.localPort ?? undefined,
          extra: REACH[address.reach].label.toLowerCase(),
          run: () => openAddress(remoteId, address),
        }),
      ),
  ];
}
