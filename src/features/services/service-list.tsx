import { CircleStop, Ellipsis, Hourglass, OctagonX, Play, RotateCw, ScrollText } from "lucide-react";
import { memo, useCallback, useId, useState } from "react";
import { Link } from "react-router";
import { ConfirmDialog } from "@/components/shared";
import { ActionButton } from "@/components/shared/action-button";
import { ActionItems } from "@/components/shared/action-items";
import { Button } from "@/components/ui/button";
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { formatBytes, formatCpu, formatPortList } from "@/lib/format";
import type { ProjectAction } from "@/lib/project-actions";
import { cn } from "@/lib/utils";
import type { PendingAction } from "@/stores/remote-store";
import type { ControlAction, ControlTarget, ServiceLog as Log } from "@/types";
import { ServiceLog } from "./service-log";
import { describeService, forceStopConfirmation, UNDER_WAY, VERB, WAITS, type ServiceEntry } from "./service-model";

/** How a page carries out what its rows offer. Keep the object stable. */
export interface ServiceActions {
  /** The machine, in words: it is named before something is forced. */
  where: string;
  /* These report their outcome themselves and never reject. */
  control: (target: ControlTarget, name: string, action: ControlAction) => void;
  cancel: (target: ControlTarget, name: string) => void;
  readLog: (target: ControlTarget) => Promise<Log>;
}

/** Gives up waiting for an action; it may still happen. */
export function StopWaiting({
  name,
  pending,
  onCancel,
}: {
  name: string;
  pending: PendingAction;
  onCancel: () => void;
}) {
  // The outcome is known by then, and the machine is only being read again.
  if (pending.phase === "reading") return null;
  return (
    <ActionButton
      label="Stop waiting"
      name={`Stop waiting for ${name}`}
      icon={Hourglass}
      disabled={pending.phase === "cancelling"}
      disabledReason={pending.phase === "cancelling" ? "It is being cancelled already" : undefined}
      onClick={onCancel}
    />
  );
}

const ServiceRow = memo(function ServiceRow({
  kind,
  source,
  projectName,
  projectTo,
  pending,
  actions,
}: {
  kind: ServiceEntry["kind"];
  source: ServiceEntry["source"];
  projectName: string | undefined;
  projectTo: string | undefined;
  pending: PendingAction | undefined;
  actions: ServiceActions;
}) {
  const service = describeService({ kind, source } as ServiceEntry);
  const { target, name, controls, live, cpuPercent, memoryBytes, ports } = service;
  const [logOpen, setLogOpen] = useState(false);
  const [forcing, setForcing] = useState(false);
  const logId = useId();
  const readLog = useCallback(() => actions.readLog({ kind, id: source.id }), [actions, kind, source.id]);

  const item = (id: "restart" | "force-stop" | "start", action: ControlAction): ProjectAction => {
    const { available, reason } = controls[action];
    const icon = { start: Play, stop: CircleStop, restart: RotateCw, forceStop: OctagonX }[action];
    return {
      id,
      group: "lifecycle",
      label: action === "forceStop" ? "Force stop…" : VERB[action],
      icon,
      destructive: action === "forceStop",
      disabled: pending !== undefined || !available,
      disabledReason: pending ? WAITS : (reason ?? undefined),
      run: async () => (action === "forceStop" ? setForcing(true) : actions.control(target, name, action)),
    };
  };
  const main: ControlAction = live ? "stop" : "start";
  const { available, reason } = controls[main];
  const metrics = [
    cpuPercent === null ? null : `${formatCpu(cpuPercent)} CPU`,
    memoryBytes === null ? null : formatBytes(memoryBytes),
  ].filter((metric) => metric !== null);

  return (
    <li aria-label={name} className="space-y-2 py-2 pr-2 pl-3.5">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <div className="min-w-0 flex-1 basis-56 space-y-0.5">
          <div className="flex min-w-0 items-center gap-2">
            <span
              aria-hidden
              className={cn("size-2 shrink-0 rounded-full", service.dot, pending && "animate-pulse")}
            />
            <span className="min-w-0 truncate font-medium" title={name}>
              {name}
            </span>{" "}
            <span aria-live="polite" className={cn("shrink-0 text-xs", pending ? "text-muted-foreground" : service.text)}>
              {pending ? UNDER_WAY[pending.action] : service.status}
            </span>
          </div>
          <p className="flex min-w-0 flex-wrap items-center gap-x-3 pl-4 text-xs text-muted-foreground">
            {projectTo !== undefined && (
              <Link
                to={projectTo}
                className="min-w-0 truncate text-foreground underline-offset-2 hover:underline focus-visible:underline"
              >
                {projectName}
              </Link>
            )}{" "}
            <span className="min-w-0 truncate" title={service.facts.join(" · ")}>
              {service.facts.join(" · ")}
            </span>{" "}
            {ports.length > 0 && <span className="shrink-0 tabular-nums">{formatPortList(ports, 4)}</span>}{" "}
            {metrics.length > 0 && <span className="shrink-0 tabular-nums">{metrics.join(" · ")}</span>}
          </p>
        </div>
        <div className="ml-auto flex shrink-0 items-center gap-1" role="group" aria-label={`Actions for ${name}`}>
          {controls.logs.available || logOpen ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              aria-label={`Log of ${name}`}
              aria-expanded={logOpen}
              aria-controls={logOpen ? logId : undefined}
              onClick={() => setLogOpen((open) => !open)}
            >
              <ScrollText aria-hidden />
              Log
            </Button>
          ) : (
            <ActionButton
              label="Log"
              name={`Log of ${name}`}
              icon={ScrollText}
              disabled
              disabledReason={controls.logs.reason ?? undefined}
              onClick={() => undefined}
            />
          )}
          {pending && <StopWaiting name={name} pending={pending} onCancel={() => actions.cancel(target, name)} />}
          {/* Stays where it is, so that a double click doesn't hit what comes next to it. */}
          <ActionButton
            label={VERB[main]}
            name={`${VERB[main]} ${name}`}
            icon={live ? CircleStop : Play}
            disabled={pending !== undefined || !available}
            disabledReason={pending ? WAITS : (reason ?? undefined)}
            onClick={() => actions.control(target, name, main)}
          />
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button type="button" variant="ghost" size="icon-sm" aria-label={`More actions for ${name}`}>
                <Ellipsis aria-hidden />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-64">
              <ActionItems
                explain
                actions={[item("restart", "restart"), item("force-stop", "forceStop")]}
                onInvoke={(action) => void action.run()}
              />
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
      {logOpen && (
        <div id={logId} className="pl-4">
          <ServiceLog name={name} read={readLog} />
        </div>
      )}
      <ConfirmDialog
        open={forcing}
        onOpenChange={setForcing}
        destructive
        {...forceStopConfirmation(name, actions.where)}
        onConfirm={() => actions.control(target, name, "forceStop")}
      />
    </li>
  );
});

/** Units and containers of one machine, this one or a remote, each with its own controls and log. */
export function ServiceList({
  label,
  entries,
  pendingOf,
  actions,
}: {
  label: string;
  entries: readonly ServiceEntry[];
  pendingOf: (target: ControlTarget) => PendingAction | undefined;
  actions: ServiceActions;
}) {
  return (
    <ul aria-label={label} className="panel">
      {entries.map(({ kind, source, project }) => (
        <ServiceRow
          key={`${kind}:${source.id}`}
          kind={kind}
          source={source}
          projectName={project?.name}
          projectTo={project?.to}
          pending={pendingOf({ kind, id: source.id })}
          actions={actions}
        />
      ))}
    </ul>
  );
}
