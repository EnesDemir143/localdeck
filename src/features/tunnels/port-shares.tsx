import { CircleStop, Settings2 } from "lucide-react";
import { useMemo } from "react";
import { CopyButton } from "@/components/shared/copy-button";
import { Button } from "@/components/ui/button";
import { runAction } from "@/lib/actions";
import { openTunnelSetup, openTunnelUrl, stopTunnel } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { selectTunnels, useRuntimeStore } from "@/stores/runtime-store";
import type { Tunnel } from "@/types";
import { PROVIDER_LABEL, REACH, sharesOfPort, STATUS, stripScheme, type PortShare } from "./tunnel-model";

/** The tailnet has to allow it before it can connect. */
const waitsForSetup = ({ needsSetup, status }: Tunnel): boolean => needsSetup && status === "connecting";

function ShareStatus({ share: { tunnel, route, routeIndex } }: { share: PortShare }) {
  if (waitsForSetup(tunnel)) return <>Your tailnet has to allow {PROVIDER_LABEL[tunnel.provider]} first.</>;
  const address = route && stripScheme(route.url);
  if (tunnel.status !== "active" || !route) {
    return (
      <>
        {STATUS[tunnel.status].label}
        {address && <span className="ml-2 break-all">{address}</span>}
      </>
    );
  }
  return (
    <>
      <span className="sr-only">{STATUS.active.label}: </span>
      <button
        type="button"
        title={`Open ${route.url}`}
        className="block max-w-full truncate rounded-sm text-link underline-offset-2 outline-none hover:underline focus-visible:ring-1 focus-visible:ring-ring/50"
        onClick={() =>
          void runAction("Open address", () => openTunnelUrl(tunnel.id, routeIndex), { success: `Opened ${route.url}` })
        }
      >
        {address}
      </button>
    </>
  );
}

function ShareRow({ share, port }: { share: PortShare; port: number }) {
  const { tunnel, route } = share;
  const reach = REACH[tunnel.reach];
  const provider = PROVIDER_LABEL[tunnel.provider];
  return (
    <li className="flex min-h-8 flex-wrap items-center gap-x-3 gap-y-1">
      <span aria-hidden className={cn("size-2 shrink-0 rounded-full", STATUS[tunnel.status].dot)} />
      <span aria-live="polite" className="min-w-0 flex-1 basis-40 text-muted-foreground">
        <ShareStatus share={share} />
      </span>
      <span
        title={tunnel.managed ? provider : `${provider}, started outside LocalDeck`}
        className={cn("shrink-0 text-xs", reach.className)}
      >
        {reach.label}
      </span>
      {tunnel.managed && (
        <span className="flex shrink-0 items-center gap-1">
          {waitsForSetup(tunnel) && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() =>
                void runAction("Open Tailscale settings", () => openTunnelSetup(tunnel.id), {
                  success: "Opened Tailscale settings",
                })
              }
            >
              <Settings2 aria-hidden />
              Open Tailscale settings
            </Button>
          )}
          {route && tunnel.status === "active" && <CopyButton value={route.url} label={`Copy ${route.url}`} />}
          {tunnel.canStop && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              aria-label={`Stop sharing ${route ? route.url : `:${port}`}`}
              disabled={tunnel.status === "stopping"}
              // The row itself shows the progress.
              onClick={() => void runAction("Stop sharing", () => stopTunnel(tunnel.id), { success: false })}
            >
              <CircleStop aria-hidden />
              Stop
            </Button>
          )}
        </span>
      )}
    </li>
  );
}

/** Where a port can be reached from other devices. Nothing while it isn't shared. */
export function PortShares({ port, className }: { port: number; className?: string }) {
  const tunnels = useRuntimeStore(selectTunnels);
  const shares = useMemo(() => sharesOfPort(tunnels, port), [tunnels, port]);
  if (shares.length === 0) return null;
  return (
    <ul aria-label={`Shares of :${port}`} className={className}>
      {shares.map((share) => (
        <ShareRow key={`${share.tunnel.id}:${share.routeIndex}`} share={share} port={port} />
      ))}
    </ul>
  );
}
