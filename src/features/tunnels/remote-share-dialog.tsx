import { useNavigate } from "react-router";
import { DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { remotePath, thisDevice } from "@/features/remotes/remote-model";
import { usePlatform } from "@/hooks/use-platform";
import { shareRemotePort } from "@/lib/tauri";
import { selectRemoteSnapshot, useRemoteStore } from "@/stores/remote-store";
import { selectPorts, useRuntimeStore } from "@/stores/runtime-store";
import type { Remote, RemotePort, TunnelProvider } from "@/types";
import { ShareDialogFrame, type ShareDialogControls } from "./share-dialog-frame";
import { reportShareFailure, reportStoppedFailure } from "./share-failure";
import { ShareForm, type ShareChoice } from "./share-form";
import { FUNNEL, QUICK_TUNNEL, SERVE, type ShareGroup } from "./share-options";

/** Kept by Tailscale on the server, unlike on this machine. */
const STAYS_ON = "Stays on after LocalDeck quits, until you stop it.";

/** `device`: `this Mac`. `taken`: something uses the same port number here. */
function groupsFor({ port, addresses, onLoopback }: RemotePort, server: string, device: string, taken: boolean): ShareGroup[] {
  const ssh: ShareGroup = {
    tool: null,
    ways: [
      {
        provider: "sshForward",
        name: `Open on ${device}`,
        description: `At localhost:${port}${taken ? " or the next free port" : ""}, through SSH. Nothing is published.`,
      },
    ],
  };
  const quick = { ...QUICK_TUNNEL, note: `Runs on ${server} until you stop it or quit LocalDeck.` };
  const serve = { ...SERVE, note: STAYS_ON };
  const funnel = { ...FUNNEL, note: STAYS_ON };
  if (!onLoopback) {
    const where = addresses.length > 0 ? ` It listens on ${addresses.join(", ")} only.` : "";
    const blocked = `Tunnels need the port on ${server}'s own localhost.${where}`;
    return [ssh, { tool: null, blocked, ways: [quick, serve, funnel] }];
  }
  return [ssh, { tool: "cloudflared", ways: [quick] }, { tool: "tailscale", ways: [serve, funnel] }];
}

function RemotePortShare({
  remote,
  port,
  busy,
  onBusyChange,
  close,
  cancel,
  signal,
}: { remote: Remote; port: RemotePort } & ShareDialogControls) {
  const navigate = useNavigate();
  const server = remote.alias ?? remote.name;
  const snapshot = useRemoteStore(selectRemoteSnapshot(remote.id));
  const askRefresh = useRemoteStore((state) => state.askRefresh);
  const taken = useRuntimeStore((state) => selectPorts(state).some((local) => local.port === port.port));
  const device = thisDevice(usePlatform()).replace("This", "this");

  const titleOf = (provider: TunnelProvider) =>
    provider === "sshForward"
      ? `Couldn't open :${port.port} of ${server} on ${device}`
      : `Couldn't share :${port.port} on ${server}`;
  const pageOf = (provider: TunnelProvider) => (provider === "sshForward" ? "/tunnels" : remotePath(remote.id, "/tunnels"));
  const watch = (provider: TunnelProvider, id: string) => {
    if (provider === "tailscaleServe" || provider === "tailscaleFunnel") {
      // It is up already, and only the server knows its address.
      askRefresh(remote.id);
    } else {
      reportShareFailure(id, titleOf(provider), () => void navigate(pageOf(provider)));
    }
  };

  const share = async ({ provider, allowedEmails, localHostHeader }: ShareChoice, waitSignal: AbortSignal) => {
    try {
      const id = await shareRemotePort(remote.id, {
        portId: port.id,
        provider,
        allowedEmails,
        localHostHeader,
        localPort: null,
      });
      if (waitSignal.aborted) {
        askRefresh(remote.id);
        if (provider !== "tailscaleServe" && provider !== "tailscaleFunnel") {
          reportShareFailure(id, titleOf(provider), () => void navigate(pageOf(provider)));
        }
        return;
      }
      watch(provider, id);
      close();
    } catch (failure) {
      if (!waitSignal.aborted) throw failure;
      askRefresh(remote.id);
      reportStoppedFailure(failure, `Share :${port.port} on ${server}`);
    }
  };

  return (
    <>
      <DialogHeader>
        <DialogTitle className="pr-8 leading-snug wrap-anywhere">
          Share :{port.port} on {server}
        </DialogTitle>
        <DialogDescription>
          Opens this port on {device}, or gives it an address that works on other devices.
        </DialogDescription>
      </DialogHeader>
      <ShareForm
        groups={groupsFor(port, server, device, taken)}
        tools={snapshot}
        suggested="sshForward"
        server={server}
        busy={busy}
        onBusyChange={onBusyChange}
        onCancel={cancel}
        signal={signal}
        onShare={share}
      />
    </>
  );
}

/** Share a port of a remote. What publishes nothing comes first. */
export function RemoteShareDialog({ remote, port }: { remote: Remote; port: RemotePort }) {
  return (
    <ShareDialogFrame port={port.port}>
      {(controls) => <RemotePortShare remote={remote} port={port} {...controls} />}
    </ShareDialogFrame>
  );
}
