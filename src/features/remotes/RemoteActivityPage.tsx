import { CirclePlay, CircleStop, History, OctagonX, RotateCw, Share2, Trash2, Unplug, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Link } from "react-router";
import { ConfirmDialog, EmptyState, ErrorState, PageHeader, SectionHeader } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { groupByDay } from "@/features/activity/activity-model";
import { runAction } from "@/lib/actions";
import { toErrorPayload } from "@/lib/errors";
import { formatListCount, formatTime } from "@/lib/format";
import { clearRemoteActivity, listRemoteActivity } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { selectRemoteProjects, useRemoteStore } from "@/stores/remote-store";
import type { ActionResult, ErrorPayload, RemoteActivityEvent, RemoteActivityKind } from "@/types";
import { remoteName, remoteProjectPath } from "./remote-model";
import { useRemote } from "./RemoteLayout";

/** `done` is only said of what the server has shown; otherwise it was asked for. */
const KIND: Record<RemoteActivityKind, { icon: LucideIcon; done: string; asked: string }> = {
  started: { icon: CirclePlay, done: "Started", asked: "Start" },
  stopped: { icon: CircleStop, done: "Stopped", asked: "Stop" },
  restarted: { icon: RotateCw, done: "Restarted", asked: "Restart" },
  forceStopped: { icon: OctagonX, done: "Force stopped", asked: "Force stop" },
  shared: { icon: Share2, done: "Shared", asked: "Share" },
  sharingStopped: { icon: Unplug, done: "Stopped sharing", asked: "Stop sharing" },
  portOpened: { icon: Share2, done: "Opened here", asked: "Open here" },
  portClosed: { icon: Unplug, done: "Closed here", asked: "Close here" },
};

const RESULT: Record<ActionResult, { label: string; className: string }> = {
  done: { label: "Done", className: "text-success" },
  unconfirmed: { label: "Not confirmed", className: "text-warning" },
  failed: { label: "Failed", className: "text-destructive" },
};

function useRemoteActivity(remoteId: number) {
  const [events, setEvents] = useState<readonly RemoteActivityEvent[] | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);
  const latest = useRef(0);
  const load = useCallback(() => {
    const mine = ++latest.current;
    listRemoteActivity(remoteId).then(
      (answer) => {
        if (mine !== latest.current) return;
        setEvents(answer);
        setError(null);
      },
      (failure: unknown) => mine === latest.current && setError(toErrorPayload(failure)),
    );
  }, [remoteId]);
  // Every action is followed by a look at the server, whether that works or not. It is recorded by then.
  const reading = useRemoteStore((state) => Boolean(state.views[remoteId]?.reading));
  useEffect(load, [reading, load]);
  useEffect(
    () => () => {
      latest.current++;
    },
    [],
  );
  return { events, error, load };
}

function ActivityRow({ event, to }: { event: RemoteActivityEvent; to: string | undefined }) {
  const { kind, target, result, detail, byAgent, createdAt } = event;
  const { icon: Icon, done, asked } = KIND[kind];
  return (
    <li className="flex items-start gap-3 px-3.5 py-2.5">
      <Icon aria-hidden className={cn("mt-0.5 size-3.5 shrink-0", RESULT[result].className)} />
      <div className="min-w-0 flex-1">
        <p className="wrap-anywhere">
          {result === "done" ? done : asked}{" "}
          {to === undefined ? (
            <span className="font-medium">{target}</span>
          ) : (
            <Link to={to} className="font-medium underline-offset-2 hover:underline focus-visible:underline">
              {target}
            </Link>
          )}
        </p>
        {detail !== null && <p className="text-xs wrap-anywhere text-muted-foreground">{detail}</p>}
      </div>{" "}
      <span className="shrink-0 text-xs text-muted-foreground">{byAgent ? "Agent" : "You"}</span>{" "}
      <span className={cn("shrink-0 text-xs", RESULT[result].className)}>{RESULT[result].label}</span>{" "}
      <time
        dateTime={new Date(createdAt).toISOString()}
        className="shrink-0 text-xs text-muted-foreground tabular-nums"
      >
        {formatTime(createdAt)}
      </time>
    </li>
  );
}

/** `/remotes/:remoteId/activity`: what you and agents did on the server through LocalDeck, newest first. */
export function RemoteActivityPage() {
  const remote = useRemote();
  const { events, error, load } = useRemoteActivity(remote.id);
  const projects = useRemoteStore(selectRemoteProjects(remote.id));
  const [asking, setAsking] = useState(false);
  const name = remoteName(remote);
  const total = events?.length ?? 0;

  const clear = async () => {
    await runAction(`Clear activity on ${name}`, () => clearRemoteActivity(remote.id), {
      success: "Activity history cleared",
    });
    load();
  };
  return (
    <div className="flex flex-col gap-5">
      <PageHeader
        title="Activity"
        count={`${formatListCount(total, total, "event")} on ${name}`}
        actions={
          <Button variant="outline" size="sm" disabled={total === 0} onClick={() => setAsking(true)}>
            <Trash2 aria-hidden /> Clear history
          </Button>
        }
      />
      {events === null && error && <ErrorState error={error} onRetry={load} />}
      {events === null && !error && (
        <p role="status" className="py-10 text-center text-muted-foreground">
          Loading activity…
        </p>
      )}
      {events !== null && error && (
        <p role="alert" className="text-xs text-warning">
          Couldn't refresh activity: {error.message}
        </p>
      )}
      {events !== null && total === 0 && (
        <EmptyState
          icon={History}
          title="No activity yet"
          description={`What you or an agent do on ${name} through LocalDeck shows up here.`}
        />
      )}
      {groupByDay(events ?? [], Date.now()).map((day) => (
        <section key={day.key} aria-label={day.label} className="space-y-2">
          <SectionHeader title={day.label} />
          <ul className="panel">
            {day.events.map((event) => (
              <ActivityRow
                key={event.id}
                event={event}
                to={
                  event.projectId !== null && projects.some(({ id }) => id === event.projectId)
                    ? remoteProjectPath(remote.id, event.projectId)
                    : undefined
                }
              />
            ))}
          </ul>
        </section>
      ))}
      <ConfirmDialog
        open={asking}
        onOpenChange={setAsking}
        title={`Clear the activity of ${name}?`}
        description="This deletes what LocalDeck recorded about this server. Nothing changes on the server, and new actions keep being recorded."
        confirmLabel="Clear history"
        destructive
        onConfirm={clear}
      />
    </div>
  );
}
