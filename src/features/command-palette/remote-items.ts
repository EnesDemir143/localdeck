import {
  Boxes,
  ExternalLink,
  Folder,
  History,
  Network,
  Plus,
  Server,
  Settings,
  SlidersHorizontal,
  Waypoints,
} from "lucide-react";
import { openAddress } from "@/features/remotes/address-row";
import { ambiguousTarget, remoteName, remotePath, remoteProjectPath } from "@/features/remotes/remote-model";
import { getRemoteProjectActions, selectProjectPending } from "@/features/remotes/remote-project-actions";
import { REACH, stripScheme } from "@/features/tunnels/tunnel-model";
import { formatPortList } from "@/lib/format";
import type { ProjectActionId } from "@/lib/project-actions";
import type { RemoteState } from "@/stores/remote-store";
import type { Remote, RemoteProject, RemoteSnapshot, Tunnel } from "@/types";
import type { PaletteItem } from "./palette-items";
import { tunnelItems } from "./tunnel-items";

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
      name: remoteName(remote),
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

/** In the palette's words. The rest is on the project's page. */
const PROJECT_ACTIONS: Partial<Record<ProjectActionId, (name: string) => string>> = {
  "open-url": (name) => `Open ${name}`,
  start: (name) => `Start ${name}`,
  restart: (name) => `Restart ${name}`,
  stop: (name) => `Stop ${name}`,
};

/** What can be done on a remote: its pages, its projects and their actions, and what leads to it. */
export function remoteItems(
  remote: Remote,
  snapshot: RemoteSnapshot | null,
  tunnels: readonly Tunnel[],
  pending: RemoteState["pending"],
  navigate: (to: string) => void,
): PaletteItem[] {
  const remoteId = remote.id;
  const pages = [
    { to: remotePath(remoteId, "/services"), label: "Go to Services", icon: Boxes },
    { to: remotePath(remoteId, "/ports"), label: "Go to Ports", icon: Network },
    { to: remotePath(remoteId, "/tunnels"), label: "Go to Tunnels", icon: Waypoints },
    { to: remotePath(remoteId, "/activity"), label: "Open Activity", icon: History },
    { to: remotePath(remoteId, "/settings"), label: "Go to Remote settings", icon: SlidersHorizontal },
    { to: "/settings", label: "Go to Settings", icon: Settings },
  ];
  const projects = snapshot?.projects ?? [];
  const where = `on ${remoteName(remote)}`;
  const searchText = ({ rootPath, ports }: RemoteProject) =>
    [rootPath, ...ports.map((port) => `:${port}`)].join(" ").toLowerCase();

  const projectActions = (project: RemoteProject): PaletteItem[] =>
    snapshot === null
      ? []
      : getRemoteProjectActions(
          remote,
          project,
          snapshot,
          selectProjectPending(remoteId, project.id)({ pending }) !== undefined,
        ).flatMap(({ id, label, profileId, disabled, icon, run }): PaletteItem[] => {
          const text = profileId === undefined ? PROJECT_ACTIONS[id]?.(project.name) : label;
          if (text === undefined || disabled) return [];
          return [
            {
              id: `remote-action:${project.id}:${id}`,
              group: "actions",
              label: text,
              // A profile's name says nothing of its project.
              meta: profileId === undefined ? where : `${project.name} ${where}`,
              icon,
              extra: searchText(project),
              run,
            },
          ];
        });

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
      (project): PaletteItem => ({
        id: `remote-project:${project.id}`,
        group: "projects",
        label: project.name,
        meta: project.ports.length > 0 ? formatPortList(project.ports, 2) : undefined,
        icon: Folder,
        extra: searchText(project),
        run: () => navigate(remoteProjectPath(remoteId, project.id)),
      }),
    ),
    ...projects.flatMap(projectActions),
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
    ...tunnelItems(tunnels.filter((tunnel) => tunnel.remoteId === remoteId), [remote]),
  ];
}
