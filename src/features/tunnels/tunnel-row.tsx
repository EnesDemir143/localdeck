import { CircleStop, ExternalLink, Play, QrCode, ScrollText, X } from "lucide-react";
import { Fragment, useId, useState, type ReactNode } from "react";
import { Link } from "react-router";
import { ConfirmDialog, CopyButton } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { ActionButton } from "@/components/shared/action-button";
import { formatPort } from "@/lib/format";
import { cn } from "@/lib/utils";
import type { Tunnel, TunnelRoute } from "@/types";
import { ReachLabel } from "./reach-label";
import { dismiss, openAddress, openSetup, run, runConfirmation, stop, stopConfirmation } from "./tunnel-actions";
import { TunnelLog } from "./tunnel-log";
import { describeStatus, isLive, PROVIDER_LABEL, stripScheme, tunnelTitle } from "./tunnel-model";
import { TunnelQr } from "./tunnel-qr";
import { useIsOpenable } from "./use-tunnels";

/** What the rest of the tunnel's machine says about the ports behind it. See `useLocalPorts` and `useRemotePorts`. */
interface PortProject {
  id: number | string;
  name: string;
  /** Its page, when it isn't a project of this machine. */
  path?: string;
}

export interface LocalPorts {
  /** `null` when the ports can't be read. */
  listening: ReadonlySet<number> | null;
  projects: ReadonlyMap<number, readonly PortProject[]>;
}

/* ── Actions ───────────────────────────────────────────────────────────── */

function StopButton({ tunnel, title }: { tunnel: Tunnel; title: string }) {
  const [asking, setAsking] = useState(false);
  const confirmation = stopConfirmation(tunnel);
  if (tunnel.status === "stopping" || !tunnel.canStop) {
    const reason = tunnel.status === "stopping" ? "It is stopping already" : "It can only be stopped where it was started";
    return <ActionButton label="Stop" icon={CircleStop} disabled disabledReason={reason} onClick={() => undefined} />;
  }
  return (
    <>
      <Button
        type="button"
        variant="outline"
        size="sm"
        aria-label={`Stop ${title}`}
        onClick={() => (confirmation ? setAsking(true) : void stop(tunnel))}
      >
        <CircleStop aria-hidden />
        Stop
      </Button>
      {confirmation && (
        <ConfirmDialog open={asking} onOpenChange={setAsking} {...confirmation} onConfirm={() => stop(tunnel)} />
      )}
    </>
  );
}

function RunButton({ tunnel, title }: { tunnel: Tunnel; title: string }) {
  const [asking, setAsking] = useState(false);
  const confirmation = runConfirmation(tunnel);
  return (
    <>
      <Button
        type="button"
        variant="outline"
        size="sm"
        aria-label={`Run ${title}`}
        onClick={() => (confirmation ? setAsking(true) : void run(tunnel))}
      >
        <Play aria-hidden />
        Run
      </Button>
      {confirmation && (
        <ConfirmDialog open={asking} onOpenChange={setAsking} {...confirmation} onConfirm={() => run(tunnel)} />
      )}
    </>
  );
}

/** Shows or hides the element `controls` in place. */
function Toggle({
  open,
  controls,
  label,
  onToggle,
  children,
}: {
  open: boolean;
  controls: string;
  label: string;
  onToggle: () => void;
  children: ReactNode;
}) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="sm"
      aria-label={label}
      aria-expanded={open}
      aria-controls={open ? controls : undefined}
      onClick={onToggle}
    >
      {children}
    </Button>
  );
}

/* ── Addresses ─────────────────────────────────────────────────────────── */

/** The project and port an address leads to, as far as the row's title doesn't say it already. */
function Target({ port, service, title, projects }: {
  port: number | null;
  service: string | null;
  title: string;
  projects: LocalPorts["projects"];
}) {
  const owners = port === null ? [] : (projects.get(port) ?? []);
  const place = port === null ? service && stripScheme(service) : formatPort(port);
  const shownPlace = place === title ? null : place;
  if (owners.length === 0 && !shownPlace) return null;
  return (
    <span className="min-w-0 truncate text-muted-foreground">
      {owners.map((project, index) => (
        <Fragment key={project.id}>
          {index > 0 && ", "}
          <Link
            to={project.path ?? `/projects/${project.id}`}
            className="text-foreground underline-offset-2 hover:underline focus-visible:underline"
          >
            {project.name}
          </Link>
        </Fragment>
      ))}
      {owners.length > 0 && shownPlace && " "}
      {shownPlace && <span className="tabular-nums">{shownPlace}</span>}
    </span>
  );
}

function RouteLine({
  tunnel,
  route,
  routeIndex,
  projects,
}: {
  tunnel: Tunnel;
  route: TunnelRoute;
  routeIndex: number;
  projects: LocalPorts["projects"];
}) {
  const [showQr, setShowQr] = useState(false);
  const qrId = useId();
  const { url } = route;
  const address = stripScheme(url);
  // A stopped tunnel's address answers only where another machine runs it.
  const openable = useIsOpenable(tunnel);
  const reachable = openable && (isLive(tunnel) || tunnel.runsElsewhere);
  return (
    <li className="space-y-2">
      <div className="flex min-h-7 flex-wrap items-center gap-x-3 gap-y-1">
        <span className="flex max-w-full min-w-0 items-center gap-1.5">
          {reachable ? (
            <button
              type="button"
              title={`Open ${url}`}
              className="min-w-0 truncate rounded-sm text-link underline-offset-2 outline-none hover:underline focus-visible:ring-1 focus-visible:ring-ring/50"
              onClick={() => void openAddress(tunnel, routeIndex)}
            >
              {address}
            </button>
          ) : (
            <span className="min-w-0 truncate" title={url}>
              {address}
            </span>
          )}
          <CopyButton value={url} label={`Copy ${url}`} />
          <ReachLabel reach={tunnel.reach} />
        </span>
        <Target port={route.localPort} service={route.service} title={tunnelTitle(tunnel)} projects={projects} />
        {reachable && (
          <span className="ml-auto flex shrink-0 items-center gap-1">
            {tunnel.reach !== "thisDevice" && (
              <Toggle
                open={showQr}
                controls={qrId}
                label={`QR code for ${address}`}
                onToggle={() => setShowQr((shown) => !shown)}
              >
                <QrCode aria-hidden />
                QR code
              </Toggle>
            )}
            <Button
              type="button"
              variant="outline"
              size="sm"
              aria-label={`Open ${url}`}
              onClick={() => void openAddress(tunnel, routeIndex)}
            >
              <ExternalLink aria-hidden />
              Open
            </Button>
          </span>
        )}
      </div>
      {reachable && showQr && (
        <div id={qrId}>
          <TunnelQr tunnelId={tunnel.id} routeIndex={routeIndex} url={url} />
        </div>
      )}
    </li>
  );
}

/** What is known of where a tunnel leads before, or without, an address. */
function NoAddress({ tunnel, projects }: { tunnel: Tunnel; projects: LocalPorts["projects"] }) {
  return (
    <p className="flex min-h-7 flex-wrap items-center gap-x-3 gap-y-1">
      {tunnel.status !== "failed" && (
        <span className="text-muted-foreground">
          {tunnel.status === "connecting" ? "Waiting for the address…" : "Address not known"}
        </span>
      )}
      <ReachLabel reach={tunnel.reach} />
      <Target port={tunnel.localPort} service={null} title={tunnelTitle(tunnel)} projects={projects} />
    </p>
  );
}

/* ── Row ───────────────────────────────────────────────────────────────── */

function Setup({ tunnel }: { tunnel: Tunnel }) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
      <p>
        Your tailnet has to allow this first. Allow it in the Tailscale settings
        {tunnel.status === "failed" && ", then share the port again"}.
      </p>
      <Button type="button" variant="outline" size="sm" onClick={() => void openSetup(tunnel)}>
        <ExternalLink aria-hidden />
        Open Tailscale settings
      </Button>
    </div>
  );
}

/** One tunnel, here or on a remote: how it is doing, who can reach it where, and what can be done about it. */
export function TunnelRow({
  tunnel,
  local,
  remoteName,
}: {
  tunnel: Tunnel;
  /** The ports of the machine the tunnel leads to. */
  local: LocalPorts;
  /** Named where the page isn't about that remote. */
  remoteName?: string;
}) {
  const [showLog, setShowLog] = useState(false);
  const titleId = useId();
  const logId = useId();
  const title = remoteName === undefined ? tunnelTitle(tunnel) : `${tunnelTitle(tunnel)} on ${remoteName}`;
  const live = isLive(tunnel);
  const status = describeStatus(tunnel, local.listening);
  const provider = PROVIDER_LABEL[tunnel.provider];
  const notes = [
    provider === title ? null : provider,
    live && !tunnel.managed ? "Started outside LocalDeck" : null,
    !live && tunnel.runsElsewhere ? "Running on another machine" : null,
    tunnel.allowedEmails.length > 0 ? tunnel.allowedEmails.join(", ") : null,
  ].filter((note) => note !== null);

  return (
    <li aria-labelledby={titleId} className="space-y-1 py-2.5 pr-2 pl-3.5">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <div className="flex min-w-0 flex-1 basis-40 flex-wrap items-center gap-x-2">
          <div className="flex max-w-full min-w-0 items-center gap-2">
            <span aria-hidden className={cn("size-2 shrink-0 rounded-full", status.dot)} />
            <h2 id={titleId} className="min-w-0 truncate font-medium" title={title}>
              {title}
            </h2>
          </div>
          <span aria-live="polite" className={cn("text-xs", status.className)}>
            {status.label}
          </span>
        </div>
        <div className="ml-auto flex shrink-0 items-center gap-1">
          {tunnel.hasLog && (
            <Toggle
              open={showLog}
              controls={logId}
              label={`Log of ${title}`}
              onToggle={() => setShowLog((shown) => !shown)}
            >
              <ScrollText aria-hidden />
              Log
            </Toggle>
          )}
          {tunnel.canStart && <RunButton tunnel={tunnel} title={title} />}
          {live && <StopButton tunnel={tunnel} title={title} />}
          {tunnel.status === "failed" && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              aria-label={`Dismiss ${title}`}
              onClick={() => void dismiss(tunnel)}
            >
              <X aria-hidden />
              Dismiss
            </Button>
          )}
        </div>
      </div>
      {notes.length > 0 && <p className="text-xs text-muted-foreground">{notes.join(" · ")}</p>}
      {tunnel.routes.length > 0 ? (
        <ul aria-label={`Addresses of ${title}`} className="space-y-1">
          {tunnel.routes.map((route, index) => (
            <RouteLine key={index} tunnel={tunnel} route={route} routeIndex={index} projects={local.projects} />
          ))}
        </ul>
      ) : (
        <NoAddress tunnel={tunnel} projects={local.projects} />
      )}
      {tunnel.status === "failed" && tunnel.error !== null && (
        <p role="alert" className="text-destructive">
          {tunnel.error}
        </p>
      )}
      {tunnel.needsSetup && <Setup tunnel={tunnel} />}
      {tunnel.hasLog && showLog && (
        <div id={logId}>
          <TunnelLog tunnel={tunnel} />
        </div>
      )}
    </li>
  );
}
