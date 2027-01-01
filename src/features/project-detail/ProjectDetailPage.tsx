import { SearchX } from "lucide-react";
import { useCallback, useMemo, useState } from "react";
import { Navigate, useParams } from "react-router";
import { EmptyState } from "@/components/shared/empty-state";
import { getProjectActions } from "@/lib/project-actions";
import {
  selectPortsForProject,
  selectProjectById,
  selectSettings,
  useRuntimeStore,
} from "@/stores/runtime-store";
import type { Project } from "@/types";
import { ActivitySection } from "./activity-section";
import { AttentionList } from "./attention-list";
import { ComponentsSection } from "./components-section";
import { LaunchProfilesSection } from "./launch-profiles-section";
import { localCommands } from "./project-commands";
import { OverviewSection } from "./overview-section";
import { PortsSection } from "./ports-section";
import { ProcessesSection } from "./processes-section";
import { ProjectHeader } from "./project-header";
import { ProjectSettingsDialog } from "./project-settings-dialog";
import { useEditors } from "./use-editors";

function ProjectNotFound() {
  return (
    <EmptyState
      icon={SearchX}
      title="Project not found"
      description="It may have been forgotten, or the link is out of date. Pick another one in the sidebar."
    />
  );
}

function ProjectDetail({ project }: { project: Project }) {
  const ports = useRuntimeStore(selectPortsForProject(project.id));
  const defaultEditorId = useRuntimeStore(selectSettings)?.preferredEditor ?? null;
  const { editors } = useEditors();
  const [settingsOpen, setSettingsOpen] = useState(false);

  const actions = useMemo(
    () => getProjectActions(project, { editors: editors ?? undefined, defaultEditorId }),
    [project, editors, defaultEditorId],
  );
  const commands = useMemo(() => localCommands(project.id), [project.id]);
  const openSettings = useCallback(() => setSettingsOpen(true), []);

  const live = project.runtimeStatus !== "stopped";
  return (
    <div className="flex flex-col gap-6">
      <ProjectHeader project={project} actions={actions} onOpenSettings={openSettings} />
      <AttentionList projectId={project.id} items={project.attention} />
      <OverviewSection project={project} onChooseCommand={openSettings} />
      {live && (
        <>
          <PortsSection ports={ports} components={project.components} />
          <ComponentsSection projectId={project.id} components={project.components} processes={project.processes} />
        </>
      )}
      <LaunchProfilesSection project={project} commands={commands} />
      <ActivitySection projectId={project.id} events={project.recentActivity} />
      {live && <ProcessesSection projectId={project.id} processes={project.processes} />}
      <ProjectSettingsDialog project={project} open={settingsOpen} onOpenChange={setSettingsOpen} />
    </div>
  );
}

/** `/projects/:projectId`: one scrollable, project-first page. */
export function ProjectDetailPage() {
  const { projectId: param } = useParams<{ projectId: string }>();
  const projectId = param !== undefined && /^\d+$/.test(param) ? Number(param) : null;
  const project = useRuntimeStore(selectProjectById(projectId));
  const [shown, setShown] = useState<number | null>(null);
  if (project && project.id !== shown) setShown(project.id);
  if (project) return <ProjectDetail key={project.id} project={project} />;
  // It was forgotten while it was on screen: here, in the sidebar or from the palette.
  if (projectId !== null && projectId === shown) return <Navigate to="/" replace />;
  return <ProjectNotFound />;
}
