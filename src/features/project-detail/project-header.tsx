import { Ellipsis, ExternalLink, FolderOpen, Play, RotateCw, Settings2 } from "lucide-react";
import { useState } from "react";
import { ActionItems } from "@/components/shared/action-items";
import { CopyButton } from "@/components/shared/copy-button";
import { ProjectIcon } from "@/components/shared/project-icon";
import { StatusBadge } from "@/components/shared/status-badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useConfirmedActions } from "@/hooks/use-confirmed-actions";
import { shortenHome } from "@/lib/format";
import type { ProjectAction, ProjectActionId } from "@/lib/project-actions";
import type { Project } from "@/types";
import { ActionButton } from "@/components/shared/action-button";
import { FreePortDialog, type FreePortMode } from "./free-port-dialog";
import { ROOT_KIND_LABEL } from "./labels";
import { LifecycleMenu } from "./lifecycle-menu";
import { Uptime } from "./uptime";

/** Shown as header buttons (per state) or beside the path, so they stay out of the overflow menu. */
const ALWAYS_OUTSIDE_MENU: ReadonlySet<ProjectActionId> = new Set([
  "start",
  "restart",
  "stop",
  "force-stop",
  "open-folder",
]);

/** Profile start/restart live in the Start / Restart split menu instead of the overflow menu. */
const isProfileAction = (action: ProjectAction) => action.profileId !== undefined;

function stackLine(project: Project): string {
  const parts = project.stack.map((tag) => tag.label);
  // Bun is both a stack and a package manager; say it once.
  const manager = project.packageManager;
  if (manager && !parts.some((part) => part.toLowerCase() === manager)) parts.push(manager);
  return parts.join(" · ");
}

export function ProjectHeader({
  project,
  actions,
  onOpenSettings,
}: {
  project: Project;
  actions: readonly ProjectAction[];
  onOpenSettings: () => void;
}) {
  const { invoke, dialog } = useConfirmedActions();
  const [freePort, setFreePort] = useState<{ mode: FreePortMode; profileId: string | null } | null>(null);
  const [freePortOpen, setFreePortOpen] = useState(false);

  const openFreePort = (mode: FreePortMode, profileId: string | null) => {
    setFreePort({ mode, profileId });
    setFreePortOpen(true);
  };

  const byId = (id: ProjectActionId) => actions.find((action) => action.id === id);
  const stopped = project.runtimeStatus === "stopped";
  const start = byId("start");
  const openUrl = byId("open-url");
  const restart = byId("restart");
  const stop = byId("stop");
  const forceStop = byId("force-stop");
  const openFolder = byId("open-folder");
  const showOpen = !stopped && project.primaryUrl !== null && openUrl !== undefined;

  const hasProfiles = project.launchProfiles.length > 0;
  const menuActions = actions.filter(
    (action) =>
      !ALWAYS_OUTSIDE_MENU.has(action.id) && !isProfileAction(action) && !(showOpen && action.id === "open-url"),
  );

  const stack = stackLine(project);

  return (
    <header>
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-3">
        {/* Whatever has to give way in here, the actions beside it stay where they are. */}
        <div className="flex min-w-0 flex-1 basis-80 items-center gap-3.5">
          <ProjectIcon projectId={project.id} className="size-14" />
          <div className="min-w-0 space-y-0.5">
            <h1 className="truncate text-xl font-bold tracking-tight" title={project.name}>
              {project.name}
            </h1>
            <div className="flex flex-wrap items-center gap-x-2.5 text-xs text-muted-foreground">
              <StatusBadge
                status={project.runtimeStatus}
                stopPending={project.stopPending}
                attention={project.attention.length > 0}
              />
              {!stopped && <Uptime project={project} />}
              {project.overrides.autoRestart && (
                <span title="Restarts LocalDeck-started commands if they crash">Auto-restart on</span>
              )}
              {stack && (
                <span className="min-w-0 truncate" title={stack}>
                  {stack}
                </span>
              )}
            </div>
            <div className="flex min-w-0 items-center text-xs text-muted-foreground">
              <span className="mr-1 min-w-0 truncate" title={project.rootPath}>
                {shortenHome(project.rootPath)}
              </span>
              <CopyButton value={project.rootPath} label="Copy path" />
              {openFolder && (
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-xs"
                  aria-label="Open folder"
                  title="Open folder"
                  onClick={() => invoke(openFolder)}
                >
                  <FolderOpen aria-hidden />
                </Button>
              )}
              <span className="ml-1 shrink-0">{ROOT_KIND_LABEL[project.rootKind]}</span>
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Project actions">
          {stopped && start && (
            <div className="inline-flex items-center gap-0.5">
              <ActionButton
                label="Start"
                icon={start.icon}
                variant="default"
                disabled={start.disabled}
                disabledReason={start.disabledReason}
                onClick={() => invoke(start)}
              />
              {hasProfiles && (
                <LifecycleMenu
                  mode="start"
                  project={project}
                  actions={actions}
                  onInvoke={invoke}
                  onFreePort={(profileId) => openFreePort("start", profileId)}
                />
              )}
            </div>
          )}
          {showOpen && openUrl && (
            <ActionButton
              label="Open"
              icon={ExternalLink}
              variant="default"
              disabled={openUrl.disabled}
              disabledReason={openUrl.disabledReason}
              onClick={() => invoke(openUrl)}
            />
          )}
          {!stopped && restart && (
            <div className="inline-flex items-center gap-0.5">
              <ActionButton
                label="Restart"
                icon={restart.icon}
                disabled={restart.disabled}
                disabledReason={restart.disabledReason}
                onClick={() => invoke(restart)}
              />
              {hasProfiles && (
                <LifecycleMenu
                  mode="restart"
                  project={project}
                  actions={actions}
                  onInvoke={invoke}
                  onFreePort={(profileId) => openFreePort("restart", profileId)}
                />
              )}
            </div>
          )}
          {!stopped && !project.stopPending && stop && (
            <ActionButton
              label="Stop"
              icon={stop.icon}
              disabled={stop.disabled}
              disabledReason={stop.disabledReason}
              onClick={() => invoke(stop)}
            />
          )}
          {forceStop && (
            <ActionButton
              label="Force Stop"
              icon={forceStop.icon}
              variant="destructive"
              disabled={forceStop.disabled}
              disabledReason={forceStop.disabledReason}
              onClick={() => invoke(forceStop)}
            />
          )}

          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button type="button" variant="ghost" size="icon-sm" aria-label="More actions">
                <Ellipsis aria-hidden />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-56">
              <ActionItems actions={menuActions} onInvoke={invoke} />
              {!hasProfiles && (stopped ? start : restart) && (
                <>
                  <DropdownMenuSeparator />
                  <DropdownMenuItem
                    disabled={(stopped ? start : restart)?.disabled}
                    onSelect={() => openFreePort(stopped ? "start" : "restart", null)}
                  >
                    {stopped ? <Play aria-hidden /> : <RotateCw aria-hidden />}
                    {stopped ? "Start on a free port…" : "Restart on a free port…"}
                  </DropdownMenuItem>
                </>
              )}
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={onOpenSettings}>
                <Settings2 aria-hidden />
                Project settings…
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>

      {freePort && (
        <FreePortDialog
          project={project}
          mode={freePort.mode}
          profileId={freePort.profileId}
          open={freePortOpen}
          onOpenChange={setFreePortOpen}
        />
      )}

      {dialog}
    </header>
  );
}
