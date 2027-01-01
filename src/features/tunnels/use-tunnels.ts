import { useMemo } from "react";
import { buildPortRows } from "@/features/ports/port-model";
import { remoteProjectPath } from "@/features/remotes/remote-model";
import { selectRemoteSnapshot, useRemoteStore } from "@/stores/remote-store";
import { selectPorts, selectProjects, selectScanner, selectTunnels, useRuntimeStore } from "@/stores/runtime-store";
import type { Tunnel } from "@/types";
import { sharesOfPort, type PortShare } from "./tunnel-model";
import type { LocalPorts } from "./tunnel-row";

/**
 * The tunnels of one machine; `null` is this one. Of a remote these are the ones LocalDeck runs, SSH
 * forwards included, and those the server itself told about.
 */
export function useTunnelsOf(remoteId: number | null): readonly Tunnel[] {
  const running = useRuntimeStore(selectTunnels);
  const found = useRemoteStore(selectRemoteSnapshot(remoteId))?.tunnels;
  return useMemo(() => {
    const own = running.filter((tunnel) => tunnel.remoteId === remoteId);
    // What LocalDeck runs is newer than the last look at the server.
    const others = found?.filter(({ id }) => !own.some((tunnel) => tunnel.id === id)) ?? [];
    return [...own, ...others];
  }, [running, found, remoteId]);
}

/** The live tunnels that lead to a port of a remote, or of this machine. */
export function usePortShares(port: number, remoteId: number | null = null): PortShare[] {
  const tunnels = useTunnelsOf(remoteId);
  return useMemo(() => sharesOfPort(tunnels, port, remoteId), [tunnels, port, remoteId]);
}

/** Whether LocalDeck can open it and make its QR code. Those a server only told about have a copy button. */
export const useIsOpenable = ({ id, remoteId }: Tunnel): boolean =>
  useRuntimeStore(
    (state) =>
      remoteId === null || selectTunnels(state).some((tunnel) => tunnel.id === id && tunnel.remoteId === remoteId),
  );

/** Who listens on this machine, for `TunnelRow`. */
export function useLocalPorts(): LocalPorts {
  const ports = useRuntimeStore(selectPorts);
  const projects = useRuntimeStore(selectProjects);
  const readable = useRuntimeStore((state) => {
    const scanner = selectScanner(state);
    return scanner !== null && scanner.socketsAvailable && !scanner.socketError;
  });
  return useMemo(() => {
    const byPort = new Map<number, { id: number; name: string }[]>();
    for (const { port, project } of buildPortRows(ports, projects)) {
      const owners = byPort.get(port.port) ?? [];
      if (project && !owners.includes(project)) owners.push(project);
      byPort.set(port.port, owners);
    }
    return { listening: readable ? new Set(byPort.keys()) : null, projects: byPort };
  }, [ports, projects, readable]);
}

/** Who listens on a remote, as of the last look at it, for `TunnelRow`. */
export function useRemotePorts(remoteId: number): LocalPorts {
  const snapshot = useRemoteStore(selectRemoteSnapshot(remoteId));
  return useMemo(() => {
    const projects = new Map(
      snapshot?.ports.map(({ port }) => [
        port,
        snapshot.projects
          .filter((project) => project.ports.includes(port))
          .map(({ id, name }) => ({ id, name, path: remoteProjectPath(remoteId, id) })),
      ]),
    );
    // Without any port the server most likely didn't say.
    return { listening: projects.size > 0 ? new Set(projects.keys()) : null, projects };
  }, [snapshot, remoteId]);
}
