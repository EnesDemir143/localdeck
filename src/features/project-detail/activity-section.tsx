import { memo } from "react";
import { useNavigate } from "react-router";
import { SectionHeader } from "@/components/shared/section-header";
import { Button } from "@/components/ui/button";
import { formatDateTime, formatRelative } from "@/lib/format";
import { useUiStore } from "@/stores/ui-store";
import type { ActivityEvent } from "@/types";

const SHOWN = 5;

/** The latest project events, newest first (the backend already orders and bounds them). */
export const ActivitySection = memo(function ActivitySection({
  projectId,
  events,
}: {
  projectId: number;
  events: readonly ActivityEvent[];
}) {
  const navigate = useNavigate();
  const showAll = () => {
    const { setActivityProjectId, setActivityGroup } = useUiStore.getState();
    setActivityProjectId(projectId);
    setActivityGroup("all");
    void navigate("/activity");
  };
  return (
    <section aria-label="Recent activity" className="space-y-2">
      <SectionHeader
        title="Recent activity"
        actions={
          events.length > SHOWN && (
            <Button type="button" variant="ghost" size="xs" onClick={showAll}>
              Show all
            </Button>
          )
        }
      />
      {events.length === 0 ? (
        <p className="text-muted-foreground">No activity yet</p>
      ) : (
        <ol className="panel">
          {events.slice(0, SHOWN).map((event) => (
            <li key={event.id} className="flex items-baseline justify-between gap-3 px-3.5 py-2.5">
              <span className="min-w-0 break-words">{event.message}</span>
              <time
                dateTime={new Date(event.createdAt).toISOString()}
                title={formatRelative(event.createdAt)}
                className="shrink-0 text-xs text-muted-foreground tabular-nums"
              >
                {formatDateTime(event.createdAt)}
              </time>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
});
