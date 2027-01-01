import { CircleStop, ExternalLink, QrCode } from "lucide-react";
import { memo, useId, useState } from "react";
import { Link } from "react-router";
import { ConfirmDialog, CopyButton } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { REACH, stripScheme } from "@/features/tunnels/tunnel-model";
import { runAction } from "@/lib/actions";
import { formatPort } from "@/lib/format";
import { openRemoteAddress, stopRemoteTunnel } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { useRemoteStore } from "@/stores/remote-store";
import type { RemoteAddress } from "@/types";
import { AddressQr } from "./address-qr";
import { describeAddress, remoteProjectPath } from "./remote-model";

/** Reports its outcome itself and never rejects. */
export async function openAddress(remoteId: number, { id, url }: RemoteAddress): Promise<void> {
  await runAction("Open address", () => openRemoteAddress(remoteId, id), { success: `Opened ${url}` });
}

/** Takes back an address that LocalDeck published. It and its server are named in the question: others may use it. */
function StopAddress({
  remoteId,
  remoteName,
  address: { id, url, localPort },
}: {
  remoteId: number;
  remoteName: string;
  address: RemoteAddress;
}) {
  const [asking, setAsking] = useState(false);
  const [stopping, setStopping] = useState(false);
  const name = stripScheme(url);
  const stop = async () => {
    setStopping(true);
    await runAction(`Stop ${name}`, () => stopRemoteTunnel(remoteId, id), { success: `${name} is no longer published` });
    await useRemoteStore.getState().reread(remoteId);
    setStopping(false);
  };
  return (
    <>
      <Button
        type="button"
        variant="outline"
        size="sm"
        aria-label={stopping ? `Stopping ${url}` : `Stop ${url}`}
        disabled={stopping}
        onClick={() => setAsking(true)}
      >
        <CircleStop aria-hidden />
        {stopping ? "Stopping…" : "Stop"}
      </Button>
      <ConfirmDialog
        open={asking}
        onOpenChange={setAsking}
        title={`Stop ${name} on ${remoteName}?`}
        description={`The address stops working for everyone who uses it.${
          localPort === null ? "" : ` What listens on ${formatPort(localPort)} keeps running.`
        }`}
        confirmLabel="Stop"
        onConfirm={stop}
      />
    </>
  );
}

/** One published address: who can open it, and whether something is behind it. */
export const AddressRow = memo(function AddressRow({
  remoteId,
  remoteName,
  address,
  projectName,
  showPort = true,
}: {
  remoteId: number;
  /** The server it is on, named in the question before stopping it. */
  remoteName: string;
  address: RemoteAddress;
  /** Not where it stands under its port already. */
  showPort?: boolean;
  /** Left out where the page is about the project already. */
  projectName?: string;
}) {
  const { url, localPort, projectId, service } = address;
  const status = describeAddress(address);
  const reach = REACH[address.reach];
  const openable = address.listening !== false;
  const [showQr, setShowQr] = useState(false);
  const qrId = useId();
  const open = () => void openAddress(remoteId, address);
  return (
    <li aria-label={stripScheme(url)} className="flex flex-wrap items-center gap-x-3 gap-y-1 py-2 pr-2 pl-3.5">
      <div className="min-w-0 flex-1 basis-64 space-y-0.5">
        <div className="flex min-w-0 items-center gap-2">
          <span aria-hidden className={cn("size-2 shrink-0 rounded-full", status.dot)} />
          {openable ? (
            <button
              type="button"
              title={`Open ${url}`}
              className="min-w-0 truncate rounded-sm text-link underline-offset-2 outline-none hover:underline focus-visible:ring-1 focus-visible:ring-ring/50"
              onClick={open}
            >
              {stripScheme(url)}
            </button>
          ) : (
            <span className="min-w-0 truncate" title={url}>
              {stripScheme(url)}
            </span>
          )}
          <CopyButton value={url} label={`Copy ${url}`} />
          <span className={cn("shrink-0 text-xs", reach.className)}>{reach.label}</span>
        </div>
        <p className="flex flex-wrap items-center gap-x-3 pl-4 text-xs text-muted-foreground">
          <span aria-live="polite" className={status.className}>
            {status.label}
          </span>
          {projectName !== undefined && projectId !== null && (
            <Link
              to={remoteProjectPath(remoteId, projectId)}
              className="min-w-0 truncate text-foreground underline-offset-2 hover:underline focus-visible:underline"
            >
              {projectName}
            </Link>
          )}
          {/* The status names a dead port already. */}
          {((openable && showPort) || localPort === null) && (
            <span className="min-w-0 truncate tabular-nums">
              {localPort === null ? stripScheme(service) : formatPort(localPort)}
            </span>
          )}
          {!address.managed && <span>Set up outside LocalDeck</span>}
        </p>
      </div>
      <div className="ml-auto flex shrink-0 items-center gap-1">
        {openable && (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            aria-label={`QR code for ${stripScheme(url)}`}
            aria-expanded={showQr}
            aria-controls={showQr ? qrId : undefined}
            onClick={() => setShowQr((shown) => !shown)}
          >
            <QrCode aria-hidden />
            QR code
          </Button>
        )}
        {openable && (
          <Button type="button" variant="outline" size="sm" aria-label={`Open ${url}`} onClick={open}>
            <ExternalLink aria-hidden />
            Open
          </Button>
        )}
        {address.managed && <StopAddress remoteId={remoteId} remoteName={remoteName} address={address} />}
      </div>
      {openable && showQr && (
        <div id={qrId} className="basis-full pl-4">
          <AddressQr remoteId={remoteId} addressId={address.id} url={url} />
        </div>
      )}
    </li>
  );
});
