import {
  AppWindow,
  CircleStop,
  List,
  ListTree,
  Power,
  RefreshCw,
  Settings,
  Waypoints,
} from "lucide-react";
import { useCallback, useMemo, useState } from "react";
import { describeError } from "@/lib/errors";
import { hideTrayPanel, quitApp, showMainPage, showMainWindow } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { selectPorts, selectProjects, selectTunnels, useRuntimeStore } from "@/stores/runtime-store";
import { FooterMenu, type TrayCommand } from "./footer-menu";
import { ConfirmButtons, useInlineConfirm } from "./inline-confirm";
import { PortRow } from "./port-row";
import { RunningSection, StartSection, stopJob } from "./project-section";
import { TrayHeader } from "./tray-header";
import { buildTrayList, runningProjects, type TrayView } from "./tray-model";
import { TraySection } from "./tray-row";
import { TunnelRow } from "./tunnel-row";
import { usePanelHeight, usePointerMoved } from "./use-panel-window";
import { useTrayActions, type TrayActions } from "./use-tray-actions";
import { useTrayKeys } from "./use-tray-keys";
import { refreshRuntime, useTrayRuntime } from "./use-tray-runtime";
import { useTrayView } from "./use-tray-view";

const STOP_ALL = "stop-all";

/** Why nothing is listed. */
function EmptyNote({ query, view }: { query: string; view: TrayView }) {
  const socketsReadable = useRuntimeStore((state) => state.snapshot?.scanner.socketsAvailable ?? true);
  let text = "Nothing is running.";
  if (query.trim() !== "") text = `Nothing matches “${query.trim()}”.`;
  else if (!socketsReadable) text = "Listening ports can't be read right now.";
  else if (view === "ports") text = "Nothing is listening.";
  return <p className="px-2 py-6 text-center text-muted-foreground">{text}</p>;
}

/** What one opening shows. Mounted anew each time, so search, open questions and focus start over. */
function PanelContent({
  actions,
  view,
  onToggleView,
  pointing,
}: {
  actions: TrayActions;
  view: TrayView;
  onToggleView: () => void;
  pointing: boolean;
}) {
  const [query, setQuery] = useState("");
  const confirm = useInlineConfirm();
  const content = usePanelHeight();

  const loaded = useRuntimeStore((state) => state.snapshot !== null);
  const loadError = useRuntimeStore((state) => state.error);
  const projects = useRuntimeStore(selectProjects);
  const ports = useRuntimeStore(selectPorts);
  const everywhere = useRuntimeStore(selectTunnels);
  // The panel is about this machine; what runs on a remote is on that remote's pages.
  const tunnels = useMemo(() => everywhere.filter(({ remoteId }) => remoteId === null), [everywhere]);
  const list = useMemo(
    () => buildTrayList({ projects, ports, tunnels }, view, query),
    [projects, ports, tunnels, view, query],
  );
  const running = useMemo(() => runningProjects(projects), [projects]);
  const stopAllQuestion = `Stop ${running.length} ${running.length === 1 ? "project" : "projects"}?`;

  const commands: TrayCommand[] = [
    {
      label: actions.busy.get("refresh") ?? "Refresh",
      icon: RefreshCw,
      shortcut: "r",
      run: () => void actions.start({ key: "refresh", name: "Refresh", label: "Refreshing…", run: refreshRuntime }),
    },
    {
      label: view === "projects" ? "Show All Ports" : "Show Projects",
      icon: view === "projects" ? List : ListTree,
      shortcut: "t",
      run: onToggleView,
    },
    {
      label: "Stop All Projects",
      icon: CircleStop,
      shortcut: "k",
      disabledReason: running.length === 0 ? "No project is running" : undefined,
      run: () => confirm.ask(STOP_ALL),
      question: confirm.asking === STOP_ALL && running.length > 0 && (
        <div className="flex h-7 items-center gap-2 pr-1 pl-2">
          <span className="flex-1 truncate">{stopAllQuestion}</span>
          <ConfirmButtons
            question={stopAllQuestion}
            action="Stop"
            onClose={confirm.close}
            onConfirm={() => void actions.start(...running.map(stopJob))}
          />
        </div>
      ),
    },
  ];
  const places: TrayCommand[] = [
    { label: "Open LocalDeck", icon: AppWindow, shortcut: "o", run: () => void showMainWindow() },
    { label: "Tunnels…", icon: Waypoints, run: () => void showMainPage("tunnels") },
    { label: "Settings…", icon: Settings, shortcut: ",", run: () => void showMainPage("settings") },
    { label: "Quit LocalDeck", icon: Power, shortcut: "q", run: () => void quitApp() },
  ];

  useTrayKeys(content, [...commands, ...places], () => {
    if (confirm.asking !== null) confirm.close();
    else if (query !== "") setQuery("");
    else void hideTrayPanel();
  });

  const problems = loadError ? [...actions.failures, describeError(loadError).message] : actions.failures;

  return (
    <div ref={content} className={cn("text-sm select-none", !pointing && "pointer-events-none")}>
      <TrayHeader query={query} onQueryChange={setQuery} count={list.count} />
      <div className="max-h-100 overflow-y-auto px-1.5 pt-1">
        {list.running.length > 0 && <RunningSection running={list.running} actions={actions} />}
        {list.ports.length > 0 && (
          <TraySection title={view === "ports" ? "Ports" : "Other ports"}>
            {list.ports.map((row) => (
              <li key={row.port.id}>
                <PortRow row={row} note={row.project?.name} actions={actions} confirm={confirm} />
              </li>
            ))}
          </TraySection>
        )}
        {list.tunnels.length > 0 && (
          <TraySection title="Tunnels">
            {list.tunnels.map((tunnel) => (
              <li key={tunnel.id}>
                <TunnelRow tunnel={tunnel} actions={actions} confirm={confirm} />
              </li>
            ))}
          </TraySection>
        )}
        {list.startable.length > 0 && <StartSection projects={list.startable} actions={actions} />}
        {loaded && list.count === 0 && <EmptyNote query={query} view={view} />}
      </div>
      {problems.length > 0 && (
        <div role="alert" className="max-h-20 overflow-y-auto border-t px-3.5 py-2 text-xs text-destructive">
          {problems.map((problem, index) => (
            <p key={index}>{problem}</p>
          ))}
        </div>
      )}
      <FooterMenu groups={[commands, places]} />
    </div>
  );
}

/**
 * The menu-bar panel: what is running and listening, tunnels, and what can be started.
 * Layout after PortKiller's menu-bar panel, MIT; see THIRD_PARTY_NOTICES.md.
 */
export function TrayPanel() {
  // Outlive an opening: an action goes on after the panel closed, and the view is remembered.
  const actions = useTrayActions();
  const [view, toggleView] = useTrayView();
  // Every opening starts clean, like a menu. Remounting drops focus and scroll position, and the
  // focus styles WebKit otherwise keeps once the window has lost the keyboard.
  const [opening, setOpening] = useState(0);
  const [pointing, setPointing] = usePointerMoved();
  const { clearFailures } = actions;
  const reset = useCallback(() => {
    clearFailures();
    setOpening((count) => count + 1);
    setPointing(false);
  }, [clearFailures, setPointing]);
  useTrayRuntime(reset);

  return <PanelContent key={opening} actions={actions} view={view} onToggleView={toggleView} pointing={pointing} />;
}
