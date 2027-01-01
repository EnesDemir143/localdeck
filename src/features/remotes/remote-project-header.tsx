import { Ellipsis, Play, RotateCw, Settings2 } from "lucide-react";
import { useState } from "react";
import { ActionItems, CopyButton, StatusBadge, StatusDot } from "@/components/shared";
import { ActionButton } from "@/components/shared/action-button";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { PortDialog, type FreePortMode, type FreePortSource } from "@/features/project-detail/free-port-dialog";
import { LifecycleMenu } from "@/features/project-detail/lifecycle-menu";
import { Limits } from "@/features/services/limits";
import { StopWaiting } from "@/features/services/service-list";
import { fixesOf, UNDER_WAY, WAITS } from "@/features/services/service-model";
import { useConfirmedActions } from "@/hooks/use-confirmed-actions";
import { shortenHome } from "@/lib/format";
import type { ProjectAction, ProjectActionId } from "@/lib/project-actions";
import { suggestRemoteFreePort } from "@/lib/tauri";
import { useRemoteStore } from "@/stores/remote-store";
import type { Remote, RemoteProject, RemoteSnapshot } from "@/types";
import { RefreshButton } from "./refresh-button";
import { startProject, stopWaiting } from "./remote-actions";
import { RemoteIcon } from "./remote-icon";
import { remoteName } from "./remote-model";
import { getRemoteProjectActions, projectTarget, selectProjectPending } from "./remote-project-actions";

const FALLBACK_PORT = 3000;

/** Buttons of their own, or beside the path. */
const OUTSIDE_MENU: ReadonlySet<ProjectActionId> = new Set(["open-url", "copy-path", "restart", "stop"]);

/** It has something to start besides a command. */
export const runsServices = ({ containers, units }: RemoteProject): boolean =>
  containers.length > 0 || units.some(({ managed }) => !managed);

/** Name, state and the main actions, in the same places as for a project on this machine. */
export function RemoteProjectHeader({
  remote,
  snapshot,
  project,
  onOpenSettings,
}: {
  remote: Remote;
  snapshot: RemoteSnapshot;
  project: RemoteProject;
  onOpenSettings: () => void;
}) {
  const { id, name, status, rootPath, primaryCommand, launchProfiles } = project;
  const pending = useRemoteStore(selectProjectPending(remote.id, id));
  const { invoke, dialog } = useConfirmedActions();
  /** The profile to run on another port; `null` for the primary command. */
  const [portFor, setPortFor] = useState<string | null>(null);
  const [portMode, setPortMode] = useState<FreePortMode>("start");
  const [portOpen, setPortOpen] = useState(false);

  const stopped = status === "stopped";
  const where = remoteName(remote);
  const actions = getRemoteProjectActions(remote, project, snapshot, pending !== undefined);
  const byId = (wanted: ProjectActionId) => actions.find((action) => action.id === wanted);
  const button = (action: ProjectAction | undefined, main = false) =>
    action && (
      <ActionButton
        label={action.label}
        icon={action.icon}
        variant={main ? "default" : "outline"}
        disabled={action.disabled}
        disabledReason={action.disabledReason}
        onClick={() => invoke(action)}
      />
    );
  const menu = actions.filter(
    (action) => !OUTSIDE_MENU.has(action.id) && action.profileId === undefined && !(stopped && action.id === "start"),
  );
  const openPort = (mode: FreePortMode, profileId: string | null) => {
    setPortMode(mode);
    setPortFor(profileId);
    setPortOpen(true);
  };
  const portSource: FreePortSource = {
    name: `${name} on ${where}`,
    preferred: project.ports[0] ?? FALLBACK_PORT,
    suggest: (from) => suggestRemoteFreePort(remote.id, from),
    holder: (number) => {
      const port = snapshot.ports.find((candidate) => candidate.port === number);
      // A restart frees the project's own ports first, so they are not a conflict.
      const own = portMode === "restart" && port?.projectId === project.id;
      return port && !own ? (port.owner ?? "something LocalDeck can't see") : null;
    },
    // The page shows how it goes on.
    run: async (port) => {
      void startProject(remote.id, project, {
        profileId: portFor,
        port,
        restart: portMode === "restart",
      });
      return true;
    },
  };
  const startAction = byId("start");
  const restartAction = byId("restart");
  const freePortDisabled =
    pending !== undefined ||
    !snapshot.capabilities.startCommands.available ||
    (stopped
      ? startAction === undefined || startAction.disabled === true
      : restartAction === undefined || restartAction.disabled === true);
  const freePortReason =
    pending !== undefined
      ? WAITS
      : !snapshot.capabilities.startCommands.available
        ? (snapshot.capabilities.startCommands.reason ?? "Starting commands on the server isn't allowed.")
        : stopped
          ? startAction?.disabledReason
          : restartAction?.disabledReason;

  return (
    <header className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-3">
        <div className="flex min-w-0 flex-1 basis-80 items-center gap-3.5">
          <RemoteIcon project={project} className="size-14" />
          <div className="min-w-0 space-y-0.5">
            <h1 className="truncate text-xl font-bold tracking-tight" title={name}>
              {name}
            </h1>
            <div className="flex flex-wrap items-center gap-x-2.5 text-xs text-muted-foreground">
              <span role="status" className="inline-flex">
                {pending ? (
                  <span className="inline-flex items-center gap-1.5 font-medium">
                    <StatusDot status={status} pulse />
                    {UNDER_WAY[pending.action]}
                  </span>
                ) : (
                  <StatusBadge status={status} />
                )}
              </span>
              <span title={remote.target}>on {where}</span>
            </div>
            {rootPath !== null && (
              <div className="flex min-w-0 items-center text-xs text-muted-foreground">
                <span className="mr-1 min-w-0 truncate" title={rootPath}>
                  {shortenHome(rootPath)}
                </span>
                <CopyButton value={rootPath} label="Copy path" />
              </div>
            )}
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Project actions">
          {stopped && (
            <div className="inline-flex items-center gap-0.5">
              {button(byId("start"), true)}
              {launchProfiles.length > 0 && (
                <LifecycleMenu
                  mode="start"
                  project={project}
                  primaryLabel={runsServices(project) ? "Containers and services" : undefined}
                  actions={actions}
                  onInvoke={invoke}
                  onFreePort={(profileId) => openPort("start", profileId)}
                />
              )}
            </div>
          )}
          {!stopped && button(byId("open-url"), true)}
          {!stopped && (
            <div className="inline-flex items-center gap-0.5">
              {button(byId("restart"))}
              {launchProfiles.length > 0 && (
                <LifecycleMenu
                  mode="restart"
                  project={project}
                  primaryLabel={runsServices(project) ? "Containers and services" : undefined}
                  actions={actions}
                  onInvoke={invoke}
                  onFreePort={(profileId) => openPort("restart", profileId)}
                />
              )}
            </div>
          )}
          {button(byId("stop"))}
          <RefreshButton remoteId={remote.id} />
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button type="button" variant="ghost" size="icon-sm" aria-label="More actions">
                <Ellipsis aria-hidden />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-64">
              <ActionItems explain actions={menu} onInvoke={invoke} />
              <DropdownMenuSeparator />
              {launchProfiles.length === 0 && primaryCommand !== null && (
                <DropdownMenuItem
                  disabled={freePortDisabled}
                  title={freePortDisabled ? freePortReason : undefined}
                  onSelect={() => openPort(stopped ? "start" : "restart", null)}
                >
                  {stopped ? <Play aria-hidden /> : <RotateCw aria-hidden />}
                  {stopped ? "Start on a free port…" : "Restart on a free port…"}
                </DropdownMenuItem>
              )}
              <DropdownMenuItem onSelect={onOpenSettings}>
                <Settings2 aria-hidden />
                Project settings…
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
      {/* On its own line: beside the buttons it would move them under a double click. */}
      {pending && pending.phase !== "reading" && (
        <div className="flex">
          <StopWaiting
            name={name}
            pending={pending}
            onCancel={() => void stopWaiting(remote.id, projectTarget(id), name)}
          />
        </div>
      )}
      <Limits label="What is limited for this project" limits={fixesOf([project.controls])} where={where} />
      <PortDialog
        source={portSource}
        mode={portMode}
        profileName={launchProfiles.find((profile) => profile.id === portFor)?.name}
        open={portOpen}
        onOpenChange={setPortOpen}
      />
      {dialog}
    </header>
  );
}

