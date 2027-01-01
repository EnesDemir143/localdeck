import { RefreshCw } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { CopyButton } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { describeError } from "@/lib/errors";
import { formatDateTime } from "@/lib/format";
import type { ServiceLog as Log, ServiceLogLine } from "@/types";

/** Close enough to the end to count as being there. */
const END_PX = 8;

const asText = (lines: readonly ServiceLogLine[]): string =>
  lines
    .map(({ at, source, text }) =>
      [at === null ? null : new Date(at).toISOString(), source, text].filter((part) => part !== null).join(" "),
    )
    .join("\n");

/**
 * The end of a log, read once when it is shown and again on Refresh. Stays at the end unless the user
 * scrolled up. `read` must be stable.
 */
export function ServiceLog({ name, read }: { name: string; read: () => Promise<Log> }) {
  const [log, setLog] = useState<Log | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reading, setReading] = useState(true);
  const latest = useRef(0);
  const scroller = useRef<HTMLDivElement>(null);
  const following = useRef(true);

  const load = useCallback(async () => {
    const mine = ++latest.current;
    setReading(true);
    try {
      const answer = await read();
      if (mine !== latest.current) return;
      setLog(answer);
      setError(null);
    } catch (failure) {
      if (mine !== latest.current) return;
      setError(describeError(failure).message);
    }
    setReading(false);
  }, [read]);

  useEffect(() => {
    void load();
    return () => {
      latest.current++;
    };
  }, [load]);
  useLayoutEffect(() => {
    if (following.current && scroller.current) scroller.current.scrollTop = scroller.current.scrollHeight;
  }, [log]);

  const lines = log?.lines ?? [];
  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between gap-3">
        <p className="text-xs text-muted-foreground">
          Known credentials are removed, but secrets can still appear here.
          {log?.more && " Older lines are left out."}
        </p>
        <div className="flex shrink-0 items-center gap-1">
          {lines.length > 0 && <CopyButton value={asText(lines)} label="Copy log" />}
          <Button
            type="button"
            variant="ghost"
            size="xs"
            aria-label={`Refresh log of ${name}`}
            disabled={reading}
            onClick={() => void load()}
          >
            <RefreshCw aria-hidden />
            {reading ? "Reading…" : "Refresh"}
          </Button>
        </div>
      </div>
      <div
        ref={scroller}
        role="log"
        aria-label={`Log of ${name}`}
        tabIndex={0}
        className="max-h-64 overflow-y-auto rounded-md bg-muted px-2.5 py-2 font-mono text-xs outline-none select-text focus-visible:ring-1 focus-visible:ring-ring/50"
        onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
          following.current = scrollHeight - scrollTop - clientHeight <= END_PX;
        }}
      >
        {lines.map(({ at, source, text }, index) => (
          <div key={index} className="flex gap-2">
            {at !== null && (
              <span className="shrink-0 text-muted-foreground tabular-nums">{formatDateTime(at)}</span>
            )}
            <span className="min-w-0 wrap-anywhere whitespace-pre-wrap">
              {source !== null && <span className="text-muted-foreground">{source} </span>}
              {text}
            </span>
          </div>
        ))}
        {log !== null && lines.length === 0 && <p className="text-muted-foreground">Nothing logged yet</p>}
        {log === null && error === null && <p className="text-muted-foreground">Loading…</p>}
        {log === null && error !== null && <p className="text-muted-foreground">Not read</p>}
      </div>
      {error !== null && (
        <p role="alert" className="text-xs text-destructive">
          Couldn't read the log: {error}
        </p>
      )}
    </div>
  );
}
