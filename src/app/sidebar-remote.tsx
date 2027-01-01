import { memo, useEffect, useRef, useState } from "react";
import { Link, useLocation } from "react-router";
import { RemoteIcon } from "@/features/remotes/remote-icon";
import { mainRemotePort, matchesRemoteProject, remoteProjectPath } from "@/features/remotes/remote-model";
import { getRemoteProjectActions, selectProjectPending } from "@/features/remotes/remote-project-actions";
import { UNDER_WAY } from "@/features/services/service-model";
import { useConfirmedActions } from "@/hooks/use-confirmed-actions";
import { cn } from "@/lib/utils";
import { selectRemote, selectRemoteProjects, selectRemoteSnapshot, useRemoteStore } from "@/stores/remote-store";
import { useUiStore } from "@/stores/ui-store";
import type { Remote, RemoteProject, RemoteSnapshot } from "@/types";
import { ITEM, ON_ACCENT } from "./sidebar-item";
import { Group, RowMenu, StartButton } from "./sidebar-projects";

interface MenuTarget {
  projectId: string;
  x: number;
  y: number;
}

/** One project of a remote: the same row as for one of this machine. Memoised, as that one is. */
const RemoteItem = memo(function RemoteItem({
  remote,
  project,
  snapshot,
  current,
  menuOpen,
  onMenu,
}: {
  remote: Remote;
  project: RemoteProject;
  snapshot: RemoteSnapshot;
  current: boolean;
  menuOpen: boolean;
  onMenu: (target: MenuTarget) => void;
}) {
  const pending = useRemoteStore(selectProjectPending(remote.id, project.id));
  const row = useRef<HTMLLIElement>(null);
  // Opened from the palette, a project may be out of sight in the list.
  useEffect(() => {
    if (current) row.current?.scrollIntoView({ block: "nearest" });
  }, [current]);
  const stopped = project.status === "stopped";
  const partial = project.status === "partial";
  const port = stopped ? null : mainRemotePort(project, snapshot.addresses);
  const note = pending ? UNDER_WAY[pending.action] : partial ? "Partial" : port;
  const startable = stopped && !pending;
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
        to={remoteProjectPath(remote.id, project.id)}
        data-project
        draggable={false}
        aria-current={current ? "page" : undefined}
        title={project.rootPath ?? undefined}
        className={cn(ITEM, stopped && "text-muted-foreground", startable && "pr-8", menuOpen && "bg-accent")}
      >
        <RemoteIcon
          project={project}
          className={cn(
            "size-5 group-aria-[current=page]/item:bg-white/25 group-aria-[current=page]/item:opacity-100",
            ON_ACCENT,
            stopped && "opacity-60",
          )}
        />
        <span className="min-w-0 flex-1 truncate">{project.name}</span>
        {note !== null && " "}
        {note !== null && (
          <span
            className={cn(
              "shrink-0 text-xs text-muted-foreground tabular-nums",
              partial && !pending && "text-warning",
              ON_ACCENT,
            )}
          >
            {note}
          </span>
        )}
      </Link>
      {startable && (
        <StartButton
          name={project.name}
          start={getRemoteProjectActions(remote, project, snapshot, false).find(({ id }) => id === "start")}
        />
      )}
    </li>
  );
});

/** What a list without rows says: nothing is claimed before the server was read. */
function emptyText(read: boolean, failed: boolean): string {
  if (read) return "Nothing is running";
  return failed ? "Couldn't read the server" : "Connecting…";
}

/** The remote's projects that match the search field: pinned ones, then what runs, then what rests. */
export function SidebarRemote({ remoteId }: { remoteId: number }) {
  const { pathname } = useLocation();
  const remote = useRemoteStore(selectRemote(remoteId));
  const snapshot = useRemoteStore(selectRemoteSnapshot(remoteId));
  const projects = useRemoteStore(selectRemoteProjects(remoteId));
  const failed = useRemoteStore((state) => Boolean(state.views[remoteId]?.error));
  const pending = useRemoteStore((state) => state.pending);
  const query = useUiStore((state) => state.searchQuery);
  const [menu, setMenu] = useState<MenuTarget | null>(null);
  const { invoke, dialog } = useConfirmedActions();

  if (!remote || !snapshot) {
    return (
      <Group title="Running">
        <p className="px-2 py-1 text-muted-foreground">{emptyText(false, failed)}</p>
      </Group>
    );
  }
  const shown = projects.filter((project) => matchesRemoteProject(project, query));
  if (query.trim() !== "" && shown.length === 0) {
    return <p className="px-2 py-1.5 text-muted-foreground">No matching projects</p>;
  }
  const list = (items: readonly RemoteProject[]) => (
    <ul className="space-y-px">
      {items.map((project) => (
        <RemoteItem
          key={project.id}
          remote={remote}
          project={project}
          snapshot={snapshot}
          current={pathname === remoteProjectPath(remoteId, project.id)}
          menuOpen={menu?.projectId === project.id}
          onMenu={setMenu}
        />
      ))}
    </ul>
  );
  const pinned = shown.filter(({ favorite }) => favorite);
  const running = shown.filter(({ favorite, status }) => !favorite && status !== "stopped");
  const stopped = shown.filter(({ favorite, status }) => !favorite && status === "stopped");
  const clicked = menu === null ? undefined : projects.find(({ id }) => id === menu.projectId);
  return (
    <>
      {pinned.length > 0 && <Group title="Pinned">{list(pinned)}</Group>}
      {(running.length > 0 || pinned.length === 0) && (
        <Group title="Running">
          {running.length > 0 ? list(running) : <p className="px-2 py-1 text-muted-foreground">{emptyText(true, failed)}</p>}
        </Group>
      )}
      {stopped.length > 0 && <Group title="Stopped">{list(stopped)}</Group>}
      {menu && clicked && (
        <RowMenu
          label={clicked.name}
          at={menu}
          actions={getRemoteProjectActions(
            remote,
            clicked,
            snapshot,
            selectProjectPending(remoteId, clicked.id)({ pending }) !== undefined,
          ).filter(({ id, disabled, profileId }) => !disabled && id !== "copy-url" && profileId === undefined)}
          onInvoke={invoke}
          onClose={() => setMenu(null)}
        />
      )}
      {dialog}
    </>
  );
}
