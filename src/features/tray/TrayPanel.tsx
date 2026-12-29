import { CircleStop, ExternalLink, Play, Power, RotateCw, type LucideIcon } from "lucide-react";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
// Not from the index: it would bring the main window's dialogs and menus into this small page.
import { ProjectIcon } from "@/components/shared/project-icon";
import { ProjectNote } from "@/components/shared/project-note";
import { Button } from "@/components/ui/button";
import { describeError } from "@/lib/errors";
import {
  hideTrayPanel,
  openProjectUrl,
  quitApp,
  resizeTrayPanel,
  restartProject,
  showMainWindow,
  startProject,
  stopProject,
} from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { selectVisibleProjects, useRuntimeStore } from "@/stores/runtime-store";
import type { Project } from "@/types";
import { useTrayRuntime } from "./use-tray-runtime";

const MAX_STARTABLE = 4;

/** What the arrow keys move between; a row's quick actions are reached with Tab. */
const ITEM = "[data-tray-item]";

const byName = (a: Project, b: Project) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" });

/** A graceful stop only signals processes, so one that couldn't be signalled counts as a failure. */
async function requestStop(projectId: number): Promise<void> {
  const { failed } = await stopProject(projectId);
  if (failed.length > 0) throw failed[0].error;
}

/** The native panel is exactly as tall as its content, also while it is still hidden. */
function usePanelHeight(): RefObject<HTMLDivElement | null> {
  const content = useRef<HTMLDivElement>(null);
  const reported = useRef(0);
  useLayoutEffect(() => {
    const height = content.current?.offsetHeight ?? 0;
    if (height === 0 || height === reported.current) return;
    reported.current = height;
    // Not worth a message: the list still scrolls inside the previous height.
    resizeTrayPanel(height).catch(() => undefined);
  });
  return content;
}

/** Menu-like keys: Esc closes, ↑/↓ walk the rows. */
function useMenuKeys(content: RefObject<HTMLDivElement | null>): void {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") return void hideTrayPanel();
      if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
      event.preventDefault();
      const items = [...(content.current?.querySelectorAll<HTMLElement>(ITEM) ?? [])];
      const focused = document.activeElement;
      const at = items.findIndex((item) => item === focused || item === focused?.closest("li")?.querySelector(ITEM));
      const next = event.key === "ArrowDown" ? at + 1 : at <= 0 ? items.length - 1 : at - 1;
      items[next % items.length]?.focus();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [content]);
}

/**
 * Whether the pointer moved since this was last set to `false`. When the panel opens again, WebKit
 * still hovers what was under the pointer when it closed; a repeated position doesn't count.
 */
function usePointerMoved() {
  const [moved, setMoved] = useState(false);
  const last = useRef<readonly [x: number, y: number] | null>(null);
  useEffect(() => {
    const onPointerMove = ({ screenX, screenY }: PointerEvent) => {
      if (last.current?.[0] === screenX && last.current[1] === screenY) return;
      last.current = [screenX, screenY];
      setMoved(true);
    };
    window.addEventListener("pointermove", onPointerMove);
    return () => window.removeEventListener("pointermove", onPointerMove);
  }, []);
  return [moved, setMoved] as const;
}

function QuickAction({ label, icon: Icon, onClick }: { label: string; icon: LucideIcon; onClick: () => void }) {
  return (
    <Button type="button" variant="ghost" size="icon-sm" aria-label={label} title={label} onClick={onClick}>
      <Icon />
    </Button>
  );
}

/**
 * One project. The whole row opens its page in the main window; `children` sit at the right end,
 * or `busy` instead while an action runs.
 */
function Row({ project, busy, children }: { project: Project; busy: string | undefined; children: ReactNode }) {
  return (
    <li className="group/row relative flex h-8 items-center gap-2.5 rounded-lg px-2 hover:bg-accent has-focus-visible:bg-accent">
      <ProjectIcon
        projectId={project.id}
        className={cn("size-5", project.runtimeStatus === "stopped" && "opacity-60")}
      />
      <button
        type="button"
        data-tray-item
        title={project.rootPath}
        className="min-w-0 flex-1 truncate text-left font-medium outline-none after:absolute after:inset-0"
        onClick={() => void showMainWindow(project.id)}
      >
        {project.name}
      </button>
      {busy === undefined ? (
        children
      ) : (
        <span role="status" className="text-xs text-muted-foreground">
          {busy}
        </span>
      )}
    </li>
  );
}

/** The menu-bar panel: what is running, its quick actions, and what can be started. */
export function TrayPanel() {
  /** What is being done to a project right now, by project id. */
  const [busy, setBusy] = useState<ReadonlyMap<number, string>>(new Map());
  const [failure, setFailure] = useState<string | null>(null);
  // Every opening starts clean, like a menu. Remounting drops focus and scroll position, and the
  // focus styles WebKit otherwise keeps once the window has lost the keyboard.
  const [opening, setOpening] = useState(0);
  const [pointing, setPointing] = usePointerMoved();
  const reset = useCallback(() => {
    setFailure(null);
    setOpening((count) => count + 1);
    setPointing(false);
  }, [setPointing]);
  useTrayRuntime(reset);
  const content = usePanelHeight();
  useMenuKeys(content);

  const loaded = useRuntimeStore((state) => state.snapshot !== null);
  const loadError = useRuntimeStore((state) => state.error);
  const projects = useRuntimeStore(selectVisibleProjects);
  const running = useMemo(
    () => projects.filter((project) => project.runtimeStatus !== "stopped").sort(byName),
    [projects],
  );
  const startable = useMemo(
    () =>
      projects
        .filter((project) => project.runtimeStatus === "stopped" && project.primaryCommand !== null)
        .sort((a, b) => Number(b.favorite) - Number(a.favorite) || byName(a, b))
        .slice(0, MAX_STARTABLE),
    [projects],
  );

  const act = async (project: Project, label: string, action: (projectId: number) => Promise<unknown>) => {
    setBusy((current) => new Map(current).set(project.id, label));
    setFailure(null);
    try {
      await action(project.id);
      return true;
    } catch (error) {
      setFailure(`${project.name}: ${describeError(error).message}`);
      return false;
    } finally {
      setBusy((current) => new Map([...current].filter(([projectId]) => projectId !== project.id)));
    }
  };

  const open = async (project: Project) => {
    if (await act(project, "Opening…", openProjectUrl)) await hideTrayPanel();
  };

  const problem = failure ?? (loadError ? describeError(loadError).message : null);

  return (
    <div key={opening} ref={content} className={cn("p-1.5 text-sm select-none", !pointing && "pointer-events-none")}>
      <section aria-label="Running">
        <h2 className="px-2 pt-1.5 pb-1 text-xs font-medium text-muted-foreground">Running</h2>
        {loaded && running.length === 0 && <p className="px-2 py-1.5 text-muted-foreground">Nothing is running.</p>}
        <ul className="max-h-100 overflow-y-auto">
          {running.map((project) => (
            <Row key={project.id} project={project} busy={busy.get(project.id)}>
              <ProjectNote
                project={project}
                className="group-hover/row:hidden group-has-focus-visible/row:hidden"
              />
              {/* Collapsed rather than hidden, so Tab still reaches the buttons. */}
              <div className="relative z-10 -mr-1 -ml-2.5 flex w-0 overflow-hidden group-hover/row:w-auto group-has-focus-visible/row:w-auto group-has-focus-visible/row:overflow-visible">
                {project.primaryUrl && (
                  <QuickAction label={`Open ${project.name}`} icon={ExternalLink} onClick={() => void open(project)} />
                )}
                {project.primaryCommand && (
                  <QuickAction
                    label={`Restart ${project.name}`}
                    icon={RotateCw}
                    onClick={() => void act(project, "Restarting…", restartProject)}
                  />
                )}
                <QuickAction
                  label={`Stop ${project.name}`}
                  icon={CircleStop}
                  onClick={() => void act(project, "Stopping…", requestStop)}
                />
              </div>
            </Row>
          ))}
        </ul>
      </section>

      {startable.length > 0 && (
        <section aria-label="Start">
          <h2 className="px-2 pt-2.5 pb-1 text-xs font-medium text-muted-foreground">Start</h2>
          <ul>
            {startable.map((project) => (
              <Row key={project.id} project={project} busy={busy.get(project.id)}>
                <div className="relative z-10 -mr-1 text-muted-foreground group-hover/row:text-foreground">
                  <QuickAction
                    label={`Start ${project.name}`}
                    icon={Play}
                    onClick={() => void act(project, "Starting…", startProject)}
                  />
                </div>
              </Row>
            ))}
          </ul>
        </section>
      )}

      {problem && (
        <p role="alert" className="px-2 pt-2 text-xs text-destructive">
          {problem}
        </p>
      )}

      <div className="mt-1.5 flex items-center justify-between border-t px-1 pt-1.5">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="-ml-1 px-2"
          data-tray-item
          onClick={() => void showMainWindow()}
        >
          Open LocalDeck
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          data-tray-item
          aria-label="Quit LocalDeck"
          title="Quit LocalDeck"
          onClick={() => void quitApp()}
        >
          <Power />
        </Button>
      </div>
    </div>
  );
}
