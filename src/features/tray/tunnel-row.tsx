import { CircleStop, ExternalLink, Play } from "lucide-react";
// Not from the index: it would bring the main window's dialogs and menus into this small page.
import { CopyButton } from "@/components/shared/copy-button";
import { PROVIDER_LABEL, REACH, STATUS, isLive, stripScheme, tunnelTitle } from "@/features/tunnels/tunnel-model";
import { openTunnelUrl, runNamedTunnel, showMainPage, stopTunnel } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import type { Tunnel } from "@/types";
import { ConfirmButtons, type InlineConfirm } from "./inline-confirm";
import { QuickAction, TrayRow } from "./tray-row";
import type { TrayActions } from "./use-tray-actions";

const FOREIGN = "Started outside LocalDeck";

/** What comes before the address: who can open it, or why nobody can right now. */
function condition(tunnel: Tunnel): { label: string; className: string } {
  if (tunnel.status === "failed") return { ...STATUS.failed, label: tunnel.error ?? STATUS.failed.label };
  if (tunnel.needsSetup) return { label: "Needs setup", className: "text-warning" };
  if (tunnel.status === "active") return REACH[tunnel.reach];
  if (tunnel.status === "stopped" && tunnel.runsElsewhere) {
    return { ...STATUS.stopped, label: "Running on another machine" };
  }
  return STATUS[tunnel.status];
}

/** One tunnel; the row opens the Tunnels page, where the rest of its addresses, log and QR code are. */
export function TunnelRow({
  tunnel,
  actions,
  confirm,
}: {
  tunnel: Tunnel;
  actions: TrayActions;
  confirm: InlineConfirm;
}) {
  const name = tunnelTitle(tunnel);
  const key = `tunnel:${tunnel.id}`;
  const live = isLive(tunnel);
  const foreign = live && !tunnel.managed;
  const asking = foreign && confirm.asking === key;
  const url = tunnel.routes[0]?.url;
  const { label, className } = asking ? { label: FOREIGN, className: "text-foreground" } : condition(tunnel);

  const more = tunnel.routes.length > 1 ? ` +${tunnel.routes.length - 1}` : "";
  const address = url !== undefined && !asking && tunnel.status !== "failed" && ` · ${stripScheme(url)}${more}`;

  const stop = () =>
    void actions.start({ key, name, label: STATUS.stopping.label, run: () => stopTunnel(tunnel.id) });

  const quickActions = live ? (
    <>
      {url !== undefined && (
        <CopyButton value={url} label={`Copy address of ${name}`} className="text-foreground" />
      )}
      {url !== undefined && tunnel.status === "active" && (
        <QuickAction
          label={`Open ${name}`}
          icon={ExternalLink}
          onClick={() => void actions.open({ key, name, label: "Opening…", run: () => openTunnelUrl(tunnel.id) })}
        />
      )}
      {tunnel.canStop && (
        <QuickAction
          label={`Stop ${name}`}
          icon={CircleStop}
          onClick={() => (foreign ? confirm.ask(key) : stop())}
        />
      )}
    </>
  ) : (
    !tunnel.runsElsewhere && (
      <QuickAction
        label={`Run ${name}`}
        icon={Play}
        onClick={() =>
          void actions.start({ key, name, label: "Starting…", run: () => runNamedTunnel(tunnel.id) })
        }
      />
    )
  );

  return (
    <TrayRow
      className="min-h-11"
      lead={<span aria-hidden className={cn("mx-1.5 size-2 shrink-0 rounded-full", STATUS[tunnel.status].dot)} />}
      title={[STATUS[tunnel.status].label, PROVIDER_LABEL[tunnel.provider], ...(foreign ? [FOREIGN] : [])].join(" · ")}
      detail={
        <p className="truncate text-xs text-muted-foreground">
          <span className={className}>{label}</span>
          {address}
        </p>
      }
      busy={actions.busy.get(key)}
      question={
        asking && (
          <ConfirmButtons
            question={`Stop ${name}? It was started outside LocalDeck.`}
            action="Stop"
            onClose={confirm.close}
            onConfirm={stop}
          />
        )
      }
      actions={quickActions}
      actionsVisible={!live}
      onOpen={() => void showMainPage("tunnels")}
    >
      {name}
    </TrayRow>
  );
}
