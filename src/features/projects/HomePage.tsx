import { FolderSearch } from "lucide-react";
import { useMemo } from "react";
import { Link, Navigate } from "react-router";
import { EmptyState } from "@/components/shared";
import { groupProjects } from "@/lib/project-list";
import { selectIgnoredProjects, selectVisibleProjects, useRuntimeStore } from "@/stores/runtime-store";
import { AddProjectButton } from "./add-project-button";

/** `/` opens the project at the top of the sidebar; without any, it explains how to get one. */
export function HomePage() {
  const projects = useRuntimeStore(selectVisibleProjects);
  const ignoredCount = useRuntimeStore((state) => selectIgnoredProjects(state).length);
  const { running, stopped } = useMemo(() => groupProjects(projects), [projects]);
  const first = running[0] ?? stopped[0];
  if (first) return <Navigate to={`/projects/${first.id}`} replace />;

  return (
    <EmptyState
      icon={FolderSearch}
      title="No projects yet"
      description={
        <>
          Start one of your development projects and LocalDeck will detect it automatically.
          {ignoredCount > 0 && (
            <>
              {" "}
              {ignoredCount} ignored {ignoredCount === 1 ? "project is" : "projects are"} hidden; manage{" "}
              {ignoredCount === 1 ? "it" : "them"} in{" "}
              <Link to="/settings" className="underline underline-offset-2">
                Settings
              </Link>
              .
            </>
          )}
        </>
      }
      action={<AddProjectButton />}
    />
  );
}
