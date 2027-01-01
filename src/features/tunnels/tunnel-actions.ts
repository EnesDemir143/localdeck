import { remoteName } from "@/features/remotes/remote-model";
import { copyToClipboard, runAction } from "@/lib/actions";
import type { ProjectActionConfirmation } from "@/lib/project-actions";
import {
  openTunnelSetup,
  openTunnelUrl,
  runNamedTunnel,
  runRemoteTunnel,
  stopRemoteTunnel,
  stopTunnel,
} from "@/lib/tauri";
import { selectRemote, useRemoteStore } from "@/stores/remote-store";
import type { Tunnel } from "@/types";
import { tunnelTitle } from "./tunnel-model";

/** Stops a tunnel where it runs; a failed one is taken off the list. */
async function end({ id, remoteId }: Tunnel): Promise<void> {
  if (remoteId === null) return stopTunnel(id);
  await stopRemoteTunnel(remoteId, id);
  useRemoteStore.getState().askRefresh(remoteId);
}

async function start({ id, remoteId, runsElsewhere }: Tunnel): Promise<void> {
  if (remoteId === null) return runNamedTunnel(id, runsElsewhere);
  await runRemoteTunnel(remoteId, id);
  useRemoteStore.getState().askRefresh(remoteId);
}

/* Every action reports its outcome itself and never rejects. */

export async function openAddress(tunnel: Tunnel, routeIndex: number): Promise<void> {
  const { url } = tunnel.routes[routeIndex];
  await runAction("Open address", () => openTunnelUrl(tunnel.id, routeIndex), { success: `Opened ${url}` });
}

export async function copyAddress(url: string): Promise<void> {
  await runAction("Copy address", () => copyToClipboard(url), { success: "Address copied" });
}

/** Ask with `stopConfirmation` first. */
export async function stop(tunnel: Tunnel): Promise<void> {
  const title = tunnelTitle(tunnel);
  await runAction(`Stop ${title}`, () => end(tunnel), { success: `Stopping ${title}` });
}

/** For a row that shows the progress itself. */
export async function stopSharing(tunnel: Tunnel): Promise<void> {
  await runAction("Stop sharing", () => end(tunnel), { success: false });
}

/** Takes a failed tunnel off the list. */
export async function dismiss(tunnel: Tunnel): Promise<void> {
  await runAction(`Dismiss ${tunnelTitle(tunnel)}`, () => end(tunnel), { success: false });
}

/** Ask with `runConfirmation` first: this runs it even if another machine does too. */
export async function run(tunnel: Tunnel): Promise<void> {
  const title = tunnelTitle(tunnel);
  await runAction(`Run ${title}`, () => start(tunnel), { success: `Starting ${title}` });
}

export async function openSetup(tunnel: Tunnel): Promise<void> {
  await runAction("Open Tailscale settings", () => openTunnelSetup(tunnel.id), { success: false });
}

/** What to ask before stopping a tunnel; nothing for LocalDeck's own. */
export function stopConfirmation(tunnel: Tunnel): ProjectActionConfirmation | undefined {
  if (tunnel.managed) return undefined;
  const cloudflare = tunnel.provider === "cloudflareQuick" || tunnel.provider === "cloudflareNamed";
  return {
    title: `Stop ${tunnelTitle(tunnel)}?`,
    description: `LocalDeck didn't start this tunnel. Its address stops working for everyone who uses it.${
      cloudflare ? " If a service started it, that service may start it again." : ""
    }`,
    confirmLabel: "Stop",
  };
}

/** What to ask before running a tunnel; nothing unless another machine runs it. */
export function runConfirmation(tunnel: Tunnel): ProjectActionConfirmation | undefined {
  if (!tunnel.runsElsewhere) return undefined;
  const remote = selectRemote(tunnel.remoteId)(useRemoteStore.getState());
  const where = tunnel.remoteId === null ? "here" : remote ? `on ${remoteName(remote)}` : "there";
  return {
    title: `Run ${tunnelTitle(tunnel)} ${where} too?`,
    description: "Another machine already runs this tunnel. Its visitors would be split between both machines.",
    confirmLabel: `Run ${where} too`,
  };
}
