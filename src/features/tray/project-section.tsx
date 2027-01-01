import { ChevronRight, CircleStop, ExternalLink, Play, RotateCw } from "lucide-react";
import { useId, useState } from "react";
// Not from the index: it would bring the main window's dialogs and menus into this small page.
import { ProjectIcon } from "@/components/shared/project-icon";
import { ProjectNote } from "@/components/shared/project-note";
import { openProjectUrl, restartProject, showMainWindow, startProject, stopProject } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import type { Project } from "@/types";
import { PortRow } from "./port-row";
import type { RunningProject } from "./tray-model";
import { QuickAction, TrayRow, TraySection } from "./tray-row";
import type { TrayActions, TrayJob } from "./use-tray-actions";

const job = (project: Project, label: string, action: (projectId: number) => Promise<unknown>): TrayJob => ({
  key: `project:${project.id}`,
  name: project.name,
  label,
  run: () => action(project.id),
});

/** A graceful stop only signals processes, so one that couldn't be signalled counts as a failure. */
export const stopJob = (project: Project): TrayJob =>
  job(project, "Stopping…", async (projectId) => {
    const { failed } = await stopProject(projectId);
    if (failed.length > 0) throw failed[0].error;
  });

/** A running project; the chevron shows its ports under it. */
function RunningRow({ entry: { project, ports }, actions }: { entry: RunningProject; actions: TrayActions }) {
  const [expanded, setExpanded] = useState(false);
  const portList = useId();
  const { id, name } = project;
  return (
    <li>
      <TrayRow
        lead={
          <span className="flex shrink-0 items-center">
            {ports.length > 0 ? (
              <button
                type="button"
                aria-label={`Ports of ${name}`}
                aria-expanded={expanded}
                aria-controls={expanded ? portList : undefined}
                className="relative z-10 -ml-1 grid h-8 w-6 place-items-center rounded-md text-muted-foreground outline-none hover:text-foreground focus-visible:ring-1 focus-visible:ring-ring"
                onClick={() => setExpanded(!expanded)}
              >
                <ChevronRight aria-hidden className={cn("size-3.5", expanded && "rotate-90")} />
              </button>
            ) : (
              <span className="w-5" />
            )}
            <ProjectIcon projectId={id} className="size-5" />
          </span>
        }
        title={project.rootPath}
        busy={actions.busy.get(`project:${id}`)}
        note={<ProjectNote project={project} />}
        actions={
          <>
            {project.primaryUrl && (
              <QuickAction
                label={`Open ${name}`}
                icon={ExternalLink}
                onClick={() => void actions.open(job(project, "Opening…", openProjectUrl))}
              />
            )}
            {project.primaryCommand && (
              <QuickAction
                label={`Restart ${name}`}
                icon={RotateCw}
                onClick={() => void actions.start(job(project, "Restarting…", restartProject))}
              />
            )}
            <QuickAction
              label={`Stop ${name}`}
              icon={CircleStop}
              onClick={() => void actions.start(stopJob(project))}
            />
          </>
        }
        onOpen={() => void showMainWindow(id)}
      >
        {name}
      </TrayRow>
      {expanded && ports.length > 0 && (
        <ul id={portList} aria-label={`Ports of ${name}`}>
          {ports.map((row) => (
            <li key={row.port.id}>
              <PortRow row={row} note={row.component?.name} actions={actions} className="min-h-7 pl-14" />
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

export function RunningSection({ running, actions }: { running: readonly RunningProject[]; actions: TrayActions }) {
  return (
    <TraySection title="Running">
      {running.map((entry) => (
        <RunningRow key={entry.project.id} entry={entry} actions={actions} />
      ))}
    </TraySection>
  );
}

export function StartSection({ projects, actions }: { projects: readonly Project[]; actions: TrayActions }) {
  return (
    <TraySection title="Start">
      {projects.map((project) => (
        <li key={project.id}>
          <TrayRow
            lead={<ProjectIcon projectId={project.id} className="ml-5 size-5 opacity-60" />}
            title={project.rootPath}
            busy={actions.busy.get(`project:${project.id}`)}
            actionsVisible
            actions={
              <QuickAction
                label={`Start ${project.name}`}
                icon={Play}
                onClick={() => void actions.start(job(project, "Starting…", startProject))}
              />
            }
            onOpen={() => void showMainWindow(project.id)}
          >
            {project.name}
          </TrayRow>
        </li>
      ))}
    </TraySection>
  );
}
