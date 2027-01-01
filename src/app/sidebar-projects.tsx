import { Play } from "lucide-react";
import { memo, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Link, useLocation } from "react-router";
import { ActionItems, ProjectIcon, ProjectNote } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { useEditors } from "@/features/project-detail/use-editors";
import { AddProjectButton } from "@/features/projects/add-project-button";
import { useConfirmedActions } from "@/hooks/use-confirmed-actions";
import { getProjectActions, type ProjectAction, type ProjectActionId } from "@/lib/project-actions";
import { groupProjects } from "@/lib/project-list";
import { matchProject } from "@/lib/search";
import { cn } from "@/lib/utils";
import {
  selectPorts,
  selectProjectById,
  selectSettings,
  selectVisibleProjects,
  useRuntimeStore,
} from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";
import type { EditorInfo, Project } from "@/types";
import { ITEM, ON_ACCENT } from "./sidebar-item";

/** What a right click offers, as far as it can be done right now. The rest is on the project's page. */
const MENU_ACTIONS: Partial<Record<ProjectActionId, true>> = {
  "open-url": true,
  "open-folder": true,
  "open-editor": true,
  "open-terminal": true,
  "copy-path": true,
  start: true,
  restart: true,
  stop: true,
  "force-stop": true,
  favorite: true,
  ignore: true,
  forget: true,
};

/** Which project was right-clicked, and where. */
interface MenuTarget {
  projectId: number;
  x: number;
  y: number;
}

function ProjectMenu({
  target,
  editors,
  onInvoke,
  onClose,
}: {
  target: MenuTarget;
  editors: readonly EditorInfo[] | null;
  onInvoke: (action: ProjectAction) => void;
  onClose: () => void;
}) {
  const project = useRuntimeStore(selectProjectById(target.projectId));
  const defaultEditorId = useRuntimeStore(selectSettings)?.preferredEditor ?? null;
  if (!project) return null;
  const actions = getProjectActions(project, { editors: editors ?? undefined, defaultEditorId }).filter(
    // While the project is stopping, Force Stop takes the place of Stop.
    ({ id, disabled }) => MENU_ACTIONS[id] && !disabled && !(id === "stop" && project.stopPending),
  );
  return <RowMenu label={project.name} at={target} actions={actions} onInvoke={onInvoke} onClose={onClose} />;
}

/** The menu a right click on a row opens, where the pointer is. */
export function RowMenu({
  label,
  at,
  actions,
  onInvoke,
  onClose,
}: {
  label: string;
  at: { x: number; y: number };
  actions: readonly ProjectAction[];
  onInvoke: (action: ProjectAction) => void;
  onClose: () => void;
}) {
  return (
    <DropdownMenu
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DropdownMenuTrigger asChild>
        <span className="pointer-events-none fixed" style={{ left: at.x, top: at.y }} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-52" aria-label={label}>
        <ActionItems actions={actions} onInvoke={onInvoke} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Beside a stopped project's row; nothing while it can't be started. */
export function StartButton({ name, start }: { name: string; start: ProjectAction | undefined }) {
  if (!start || start.disabled) return null;
  const label = `Start ${name}`;
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon-xs"
      aria-label={label}
      title={label}
      className="absolute top-0.75 right-1 text-muted-foreground group-has-[[aria-current=page]]/row:text-primary-foreground"
      onClick={() => void start.run()}
    >
      <Play />
    </Button>
  );
}

/**
 * One project; the row opens its page, and a stopped one can be started right here. Memoised:
 * `project` keeps its identity across 2 s snapshots unless it really changed.
 */
const ProjectItem = memo(function ProjectItem({
  project,
  current,
  menuOpen,
  onMenu,
}: {
  project: Project;
  current: boolean;
  menuOpen: boolean;
  onMenu: (target: MenuTarget) => void;
}) {
  const stopped = project.runtimeStatus === "stopped";
  const row = useRef<HTMLLIElement>(null);
  // Opened from the palette or the tray, a project may be out of sight in the list.
  useEffect(() => {
    if (current) row.current?.scrollIntoView({ block: "nearest" });
  }, [current]);
  return (
    <li
      ref={row}
      className="group/row relative scroll-my-2"
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu({ projectId: project.id, x: event.clientX, y: event.clientY });
      }}
    >
      <Link
        to={`/projects/${project.id}`}
        data-project
        draggable={false}
        aria-current={current ? "page" : undefined}
        title={project.rootPath}
        className={cn(ITEM, stopped && "pr-8 text-muted-foreground", menuOpen && "bg-accent")}
      >
        <ProjectIcon
          projectId={project.id}
          className={cn(
            "size-5 group-aria-[current=page]/item:bg-white/25 group-aria-[current=page]/item:opacity-100",
            ON_ACCENT,
            stopped && "opacity-60",
          )}
        />
        <span className="min-w-0 flex-1 truncate">{project.name}</span>
        <ProjectNote project={project} className={ON_ACCENT} />
      </Link>
      {stopped && (
        <StartButton name={project.name} start={getProjectActions(project).find(({ id }) => id === "start")} />
      )}
    </li>
  );
});

export function Group({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} className="mb-3">
      <div className="flex h-7 items-center justify-between pr-1 pl-2">
        <h2 className="text-xs font-medium text-muted-foreground">{title}</h2>
        {action}
      </div>
      {children}
    </section>
  );
}

/** The projects that match the search field, running ones first. */
export function SidebarProjects() {
  const { pathname } = useLocation();
  const projects = useRuntimeStore(selectVisibleProjects);
  const ports = useRuntimeStore(selectPorts);
  const query = useUiStore((state) => state.searchQuery);
  const [menu, setMenu] = useState<MenuTarget | null>(null);
  const { editors } = useEditors();
  const { invoke, dialog } = useConfirmedActions();
  const { running, stopped } = useMemo(
    () => groupProjects(projects.filter((project) => matchProject(project, ports, query))),
    [projects, ports, query],
  );

  if (query.trim() !== "" && running.length + stopped.length === 0) {
    return <p className="px-2 py-1.5 text-muted-foreground">No matching projects</p>;
  }
  const list = (items: readonly Project[]) => (
    <ul className="space-y-px">
      {items.map((project) => (
        <ProjectItem
          key={project.id}
          project={project}
          current={pathname === `/projects/${project.id}`}
          menuOpen={menu?.projectId === project.id}
          onMenu={setMenu}
        />
      ))}
    </ul>
  );
  return (
    <>
      <Group title="Running" action={<AddProjectButton compact />}>
        {running.length > 0 ? list(running) : <p className="px-2 py-1 text-muted-foreground">Nothing is running</p>}
      </Group>
      {stopped.length > 0 && <Group title="Stopped">{list(stopped)}</Group>}
      {menu && <ProjectMenu target={menu} editors={editors} onInvoke={invoke} onClose={() => setMenu(null)} />}
      {dialog}
    </>
  );
}
