import { History, Trash2 } from "lucide-react";
import { memo, useMemo, useState } from "react";
import { Link } from "react-router";
import { ConfirmDialog, EmptyState, ErrorState, PageHeader, SectionHeader } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { runAction } from "@/lib/actions";
import { formatListCount, formatTime } from "@/lib/format";
import { clearActivity } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { selectProjects, useRuntimeStore } from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";
import type { ActivityEvent } from "@/types";
import {
  ACTIVITY_GROUPS,
  ACTIVITY_KINDS,
  filterActivity,
  groupByDay,
  isActivityGroup,
  TONE_CLASS,
} from "./activity-model";
import { useActivity } from "./use-activity";

const ALL_PROJECTS = "all";

const ActivityRow = memo(function ActivityRow({
  event,
  projectName,
}: {
  event: ActivityEvent;
  /** `undefined` = the project no longer exists; `null` = the event has no project. */
  projectName: string | null | undefined;
}) {
  const kind = ACTIVITY_KINDS[event.kind];
  const Icon = kind.icon;
  return (
    <li data-slot="activity-row" data-kind={event.kind} className="flex items-center gap-3 px-3.5 py-2.5">
      <span
        title={kind.label}
        className={cn("inline-flex shrink-0", TONE_CLASS[kind.tone])}
      >
        <Icon aria-hidden className="size-3.5" />
        <span className="sr-only">{kind.label}</span>
      </span>
      <span className="min-w-0 flex-1 break-words">{event.message}</span>
      {event.projectId !== null &&
        (projectName ? (
          <Link
            to={`/projects/${event.projectId}`}
            className="max-w-44 truncate text-xs text-muted-foreground underline-offset-2 hover:text-foreground hover:underline focus-visible:underline"
          >
            {projectName}
          </Link>
        ) : (
          <span className="text-xs text-muted-foreground" title="This project was forgotten or removed">
            Unknown project
          </span>
        ))}
      <time
        dateTime={new Date(event.createdAt).toISOString()}
        className="shrink-0 text-xs text-muted-foreground tabular-nums"
      >
        {formatTime(event.createdAt)}
      </time>
    </li>
  );
});

/** Global timeline of everything LocalDeck observed, newest first, grouped by local day. */
export function ActivityPage() {
  const { events, error, loading, reload } = useActivity();
  const projects = useRuntimeStore(selectProjects);
  // Subscribing to `updatedAt` re-renders every scan, so "Today" stays right past midnight.
  useRuntimeStore((state) => state.snapshot?.updatedAt);
  const projectId = useUiStore((state) => state.activityProjectId);
  const group = useUiStore((state) => state.activityGroup);
  const setProjectId = useUiStore((state) => state.setActivityProjectId);
  const setGroup = useUiStore((state) => state.setActivityGroup);
  const [confirmClear, setConfirmClear] = useState(false);

  const names = useMemo(() => new Map(projects.map((project) => [project.id, project.name])), [projects]);
  const sortedProjects = useMemo(
    () => [...projects].sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" })),
    [projects],
  );
  const visible = useMemo(
    () => (events ? filterActivity(events, { projectId, group }) : []),
    [events, projectId, group],
  );
  const days = groupByDay(visible, Date.now());

  const clear = async () => {
    const done = await runAction("Clear activity history", async () => {
      await clearActivity();
      return true;
    }, { success: "Activity history cleared" });
    if (done) reload();
  };

  const total = events?.length ?? 0;

  return (
    <div className="flex flex-col gap-5">
      <PageHeader
        title="Activity"
        count={total > 0 ? formatListCount(visible.length, total, "event") : undefined}
        filters={
          <ToggleGroup
            type="single"
            size="sm"
            aria-label="Event kind"
            value={group}
            onValueChange={(value) => {
              // Radix reports "" when the pressed item is clicked again: keep the selection.
              if (isActivityGroup(value)) setGroup(value);
            }}
          >
            {ACTIVITY_GROUPS.map(({ value, label }) => (
              <ToggleGroupItem key={value} value={value}>
                {label}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        }
        actions={
          <>
            <Select
              value={projectId === null ? ALL_PROJECTS : String(projectId)}
              onValueChange={(value) => setProjectId(value === ALL_PROJECTS ? null : Number(value))}
            >
              <SelectTrigger size="sm" aria-label="Project" className="w-40">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={ALL_PROJECTS}>All projects</SelectItem>
                {projectId !== null && !names.has(projectId) && (
                  <SelectItem value={String(projectId)}>Unknown project</SelectItem>
                )}
                {sortedProjects.map((project) => (
                  <SelectItem key={project.id} value={String(project.id)}>
                    {project.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <Button variant="outline" size="sm" disabled={total === 0} onClick={() => setConfirmClear(true)}>
              <Trash2 /> Clear history
            </Button>
          </>
        }
      />

      {events === null && loading && (
        <div role="status" aria-label="Loading activity" className="space-y-2">
          {Array.from({ length: 6 }, (_, index) => (
            <Skeleton key={index} className="h-6 w-full" />
          ))}
        </div>
      )}

      {events === null && !loading && error && <ErrorState error={error} onRetry={reload} />}

      {events !== null && error && (
        <p role="alert" className="text-xs text-warning">
          Couldn't refresh activity: {error.message}
        </p>
      )}

      {events !== null && total === 0 && (
        <EmptyState
          icon={History}
          title="No activity yet"
          description="Starts, stops, crashes, port changes and conflicts show up here as LocalDeck sees them."
        />
      )}

      {events !== null && total > 0 && visible.length === 0 && (
        <EmptyState
          title="Nothing matches these filters"
          action={
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setProjectId(null);
                setGroup("all");
              }}
            >
              Show everything
            </Button>
          }
        />
      )}

      {days.map((day) => (
        <section key={day.key} aria-label={day.label} className="space-y-2">
          <SectionHeader title={day.label} />
          <ul className="panel">
            {day.events.map((event) => (
              <ActivityRow
                key={event.id}
                event={event}
                projectName={event.projectId === null ? null : names.get(event.projectId)}
              />
            ))}
          </ul>
        </section>
      ))}

      <ConfirmDialog
        open={confirmClear}
        onOpenChange={setConfirmClear}
        title="Clear activity history?"
        description="This deletes every recorded event for all projects, including the recent activity shown on project pages. New events keep being recorded."
        confirmLabel="Clear history"
        destructive
        onConfirm={clear}
      />
    </div>
  );
}
