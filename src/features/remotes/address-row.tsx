import { ExternalLink } from "lucide-react";
import { memo } from "react";
import { Link } from "react-router";
import { CopyButton } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { REACH, stripScheme } from "@/features/tunnels/tunnel-model";
import { runAction } from "@/lib/actions";
import { formatPort } from "@/lib/format";
import { openRemoteAddress } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import type { RemoteAddress } from "@/types";
import { describeAddress, remoteProjectPath } from "./remote-model";

/** Reports its outcome itself and never rejects. */
export async function openAddress(remoteId: number, { id, url }: RemoteAddress): Promise<void> {
  await runAction("Open address", () => openRemoteAddress(remoteId, id), { success: `Opened ${url}` });
}

/** One published address: who can open it, and whether something is behind it. */
export const AddressRow = memo(function AddressRow({
  remoteId,
  address,
  projectName,
}: {
  remoteId: number;
  address: RemoteAddress;
  /** Left out where the page is about the project already. */
  projectName?: string;
}) {
  const { url, localPort, projectId, service } = address;
  const status = describeAddress(address);
  const reach = REACH[address.reach];
  const openable = address.listening !== false;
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
          {(openable || localPort === null) && (
            <span className="min-w-0 truncate tabular-nums">
              {localPort === null ? stripScheme(service) : formatPort(localPort)}
            </span>
          )}
        </p>
      </div>
      {openable && (
        <Button type="button" variant="outline" size="sm" aria-label={`Open ${url}`} onClick={open}>
          <ExternalLink aria-hidden />
          Open
        </Button>
      )}
    </li>
  );
});
