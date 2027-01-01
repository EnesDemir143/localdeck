import { memo, useEffect, useRef } from "react";
import { Link, useLocation } from "react-router";
import { RemoteIcon } from "@/features/remotes/remote-icon";
import { mainRemotePort, matchesRemoteProject, remoteProjectPath } from "@/features/remotes/remote-model";
import { cn } from "@/lib/utils";
import { selectRemoteAddresses, selectRemoteProjects, useRemoteStore } from "@/stores/remote-store";
import { useUiStore } from "@/stores/ui-store";
import type { RemoteProject } from "@/types";
import { ITEM, ON_ACCENT } from "./sidebar-item";
import { Group } from "./sidebar-projects";

/** One project of a remote. Memoised: `project` keeps its identity while it is unchanged. */
const RemoteItem = memo(function RemoteItem({
  to,
  project,
  port,
  current,
}: {
  to: string;
  project: RemoteProject;
  port: number | null;
  current: boolean;
}) {
  const row = useRef<HTMLLIElement>(null);
  // Opened from the palette, a project may be out of sight in the list.
  useEffect(() => {
    if (current) row.current?.scrollIntoView({ block: "nearest" });
  }, [current]);
  const partial = project.status === "partial";
  return (
    <li ref={row} className="scroll-my-2">
      <Link
        to={to}
        data-project
        draggable={false}
        aria-current={current ? "page" : undefined}
        title={project.rootPath ?? undefined}
        className={ITEM}
      >
        <RemoteIcon project={project} className={cn("size-5 group-aria-[current=page]/item:bg-white/25", ON_ACCENT)} />
        <span className="min-w-0 flex-1 truncate">{project.name}</span>
        {(partial || port !== null) && " "}
        {(partial || port !== null) && (
          <span
            className={cn("shrink-0 text-xs text-muted-foreground tabular-nums", partial && "text-warning", ON_ACCENT)}
          >
            {partial ? "Partial" : port}
          </span>
        )}
      </Link>
    </li>
  );
});

/** What a list without rows says: nothing is claimed before the server was read. */
function emptyText(read: boolean, failed: boolean, query: string): string {
  if (!read) return failed ? "Couldn't read the server" : "Connecting…";
  return query.trim() === "" ? "Nothing is running" : "No matching projects";
}

/** The remote's projects that match the search field. Nothing can be started or stopped there. */
export function SidebarRemote({ remoteId }: { remoteId: number }) {
  const { pathname } = useLocation();
  const projects = useRemoteStore(selectRemoteProjects(remoteId));
  const addresses = useRemoteStore(selectRemoteAddresses(remoteId));
  const read = useRemoteStore((state) => Boolean(state.views[remoteId]?.snapshot));
  const failed = useRemoteStore((state) => Boolean(state.views[remoteId]?.error));
  const query = useUiStore((state) => state.searchQuery);
  const shown = projects.filter((project) => matchesRemoteProject(project, query));

  return (
    <Group title="Running">
      {shown.length === 0 ? (
        <p className="px-2 py-1 text-muted-foreground">{emptyText(read, failed, query)}</p>
      ) : (
        <ul className="space-y-px">
          {shown.map((project) => {
            const to = remoteProjectPath(remoteId, project.id);
            return (
              <RemoteItem
                key={project.id}
                to={to}
                project={project}
                port={mainRemotePort(project, addresses)}
                current={pathname === to}
              />
            );
          })}
        </ul>
      )}
    </Group>
  );
}
