import { ScrollText, SearchX } from "lucide-react";
import { useCallback, useId, useMemo, useState } from "react";
import { Navigate, useParams } from "react-router";
import { EmptyState, Mono, SectionHeader } from "@/components/shared";
import { ActionButton } from "@/components/shared/action-button";
import { Button } from "@/components/ui/button";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { LaunchProfilesSection } from "@/features/project-detail/launch-profiles-section";
import { Fact, Figure } from "@/features/project-detail/overview-section";
import type { ProjectCommands } from "@/features/project-detail/project-commands";
import { Limits } from "@/features/services/limits";
import { ServiceList } from "@/features/services/service-list";
import { ServiceLog } from "@/features/services/service-log";
import { fixesOf, type ServiceEntry } from "@/features/services/service-model";
import { containerEntry, unitEntry } from "@/features/services/services-view";
import { formatBytes, formatCpu } from "@/lib/format";
import {
  listRemoteProjectScripts,
  readRemoteLog,
  setRemoteLaunchProfiles,
  setRemotePrimaryCommand,
} from "@/lib/tauri";
import { useRemoteStore } from "@/stores/remote-store";
import type { Remote, RemoteProcess, RemoteProject, RemoteSnapshot } from "@/types";
import { RefreshButton } from "./refresh-button";
import { remoteName, remotePath } from "./remote-model";
import { ProjectAddresses } from "./remote-project-addresses";
import { projectTarget } from "./remote-project-actions";
import { RemoteProjectHeader, runsServices } from "./remote-project-header";
import { RemoteProjectSettingsDialog } from "./remote-project-settings-dialog";
import { useRemotePage } from "./RemoteLayout";
import { useRemoteServices } from "./use-remote-services";

/** The commands of a project on a remote. They are read from its files there, and kept here. */
const remoteCommands = (remoteId: number, projectId: string): ProjectCommands => {
  const reread = () => void useRemoteStore.getState().reread(remoteId);
  return {
    listScripts: () => listRemoteProjectScripts(remoteId, projectId),
    setPrimary: async (optionId) => {
      await setRemotePrimaryCommand(remoteId, projectId, optionId);
      reread();
    },
    setProfiles: async (profiles) => {
      await setRemoteLaunchProfiles(remoteId, projectId, profiles);
      reread();
    },
  };
};

/** What it costs, as far as the account may see it. */
function Overview({ project }: { project: RemoteProject }) {
  const { processes, containers, memoryBytes, cpuPercent } = project;
  if (project.status === "stopped" || (memoryBytes === 0 && processes.length === 0)) return null;
  const hidden = containers.some(({ state, memoryBytes }) => state === "running" && memoryBytes === null);
  return (
    <dl aria-label="Overview" className="flex flex-wrap gap-x-10 gap-y-3">
      <Figure label={cpuPercent === null ? "CPU, still measuring" : "CPU"}>
        {cpuPercent === null ? "—" : formatCpu(cpuPercent)}
      </Figure>
      <Figure label={hidden ? "Memory, without some containers" : "Memory"}>{formatBytes(memoryBytes)}</Figure>
      {processes.length > 0 && <Figure label="Processes">{processes.length}</Figure>}
    </dl>
  );
}

function StartCommand({ project, onChoose }: { project: RemoteProject; onChoose: () => void }) {
  const { primaryCommand } = project;
  return (
    <dl className="panel">
      <Fact label="Start command">
        <span className={primaryCommand ? "min-w-0 truncate font-mono text-xs" : "min-w-0 text-muted-foreground"}>
          {primaryCommand?.label ?? (runsServices(project) ? "Not needed: Start runs its containers and services" : "Not set")}
        </span>
        <Button type="button" variant="outline" size="xs" className="ml-auto" onClick={onChoose}>
          {primaryCommand ? "Change…" : "Choose…"}
        </Button>
      </Fact>
    </dl>
  );
}

/** For reading only: LocalDeck acts on the services and containers they belong to. */
function Processes({ processes }: { processes: readonly RemoteProcess[] }) {
  if (processes.length === 0) return null;
  return (
    <section aria-label="Processes" className="space-y-2">
      <SectionHeader title="Processes" count={processes.length} />
      <div className="panel px-1.5">
        <Table>
          <TableHeader>
            <TableRow className="hover:bg-transparent">
              <TableHead>Name</TableHead>
              <TableHead>Service</TableHead>
              <TableHead>CPU</TableHead>
              <TableHead>Memory</TableHead>
              <TableHead>PID</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {processes.map(({ pid, name, service, cpuPercent, memoryBytes }) => (
              <TableRow key={pid}>
                <TableCell>{name}</TableCell>
                <TableCell className="text-muted-foreground">{service ?? "—"}</TableCell>
                <TableCell className="tabular-nums">{cpuPercent === null ? "—" : formatCpu(cpuPercent)}</TableCell>
                <TableCell className="tabular-nums">{formatBytes(memoryBytes)}</TableCell>
                <TableCell>
                  <Mono className="tabular-nums">{pid}</Mono>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
    </section>
  );
}

/** The project's log as one, read only when it is opened. */
function ProjectLog({ remoteId, project }: { remoteId: number; project: RemoteProject }) {
  const [open, setOpen] = useState(false);
  const logId = useId();
  const { id, name } = project;
  const { available, reason } = project.controls.logs;
  const read = useCallback(() => readRemoteLog(remoteId, projectTarget(id)), [remoteId, id]);
  return (
    <section aria-label="Log" className="space-y-2">
      <SectionHeader
        title="Log"
        actions={
          available || open ? (
            <Button
              type="button"
              variant="outline"
              size="sm"
              aria-expanded={open}
              aria-controls={open ? logId : undefined}
              onClick={() => setOpen((shown) => !shown)}
            >
              <ScrollText aria-hidden />
              {open ? "Hide log" : "Show log"}
            </Button>
          ) : (
            <ActionButton
              label="Show log"
              icon={ScrollText}
              disabled
              disabledReason={reason ?? undefined}
              onClick={() => undefined}
            />
          )
        }
      />
      {open && (
        <div id={logId}>
          <ServiceLog name={name} read={read} />
        </div>
      )}
    </section>
  );
}

function ProjectDetail({
  remote,
  snapshot,
  project,
}: {
  remote: Remote;
  snapshot: RemoteSnapshot;
  project: RemoteProject;
}) {
  const { id, rootPath, containers, units } = project;
  const [settingsOpen, setSettingsOpen] = useState(false);
  const commands = useMemo(() => remoteCommands(remote.id, id), [remote.id, id]);
  const { pendingOf, actions } = useRemoteServices(remote);
  const services: ReadonlyArray<{ title: string; entries: ServiceEntry[] }> = [
    { title: "Containers", entries: containers.map((container) => containerEntry(container)) },
    { title: "Services", entries: units.map((unit) => unitEntry(unit)) },
  ];
  // Said once: the header has those of the project as a whole.
  const said = fixesOf([project.controls]).map(({ fixCommand }) => fixCommand);
  const limits = fixesOf([...containers, ...units].map(({ controls }) => controls)).filter(
    ({ fixCommand }) => !said.includes(fixCommand),
  );
  const openSettings = () => setSettingsOpen(true);

  return (
    <div className="flex flex-col gap-6">
      <RemoteProjectHeader remote={remote} snapshot={snapshot} project={project} onOpenSettings={openSettings} />
      <Overview project={project} />
      {rootPath !== null && <StartCommand project={project} onChoose={openSettings} />}
      <ProjectAddresses remote={remote} project={project} snapshot={snapshot} />
      {services.map(
        ({ title, entries }) =>
          entries.length > 0 && (
            <section key={title} aria-label={title} className="space-y-2">
              <SectionHeader title={title} count={entries.length} />
              <ServiceList label={title} entries={entries} pendingOf={pendingOf} actions={actions} />
            </section>
          ),
      )}
      <Limits label="What is limited for its services" limits={limits} where={remoteName(remote)} />
      {rootPath !== null && <LaunchProfilesSection project={project} commands={commands} />}
      <Processes processes={project.processes} />
      <ProjectLog remoteId={remote.id} project={project} />
      <RemoteProjectSettingsDialog
        remoteId={remote.id}
        project={project}
        commands={commands}
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
      />
    </div>
  );
}

/** `/remotes/:remoteId/projects/:projectId`: the same page as for a project on this machine. */
export function RemoteProjectPage() {
  const { remote, snapshot } = useRemotePage();
  const { projectId } = useParams<{ projectId: string }>();
  const project = snapshot.projects.find(({ id }) => id === projectId);
  const [shown, setShown] = useState<string | null>(null);
  if (project && project.id !== shown) setShown(project.id);
  if (project) return <ProjectDetail key={project.id} remote={remote} snapshot={snapshot} project={project} />;
  // It was forgotten while it was on screen: here, in the sidebar or from the palette.
  if (projectId !== undefined && projectId === shown) return <Navigate to={remotePath(remote.id)} replace />;
  return (
    <EmptyState
      icon={SearchX}
      title="Project not found"
      description={`It isn't on ${remoteName(remote)} any more, or the link is out of date. Pick another one in the sidebar.`}
      action={<RefreshButton remoteId={remote.id} />}
    />
  );
}
