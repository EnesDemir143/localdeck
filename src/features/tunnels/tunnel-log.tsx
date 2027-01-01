import { memo, useLayoutEffect, useRef } from "react";
import { CopyButton } from "@/components/shared";
import { formatTime } from "@/lib/format";
import type { LogLevel } from "@/types/generated/LogLevel";
import type { Tunnel, TunnelLogLine } from "@/types";
import { isLive, tunnelTitle } from "./tunnel-model";
import { useTunnelLog } from "./use-tunnel-log";

/** Said in words, and not in red: cloudflared calls harmless things errors. */
const LEVEL: Record<LogLevel, string | null> = { info: null, warning: "Warning", error: "Error" };

/** Close enough to the end to count as being there. */
const END_PX = 8;

const LogLine = memo(function LogLine({ at, level, text }: Omit<TunnelLogLine, "number">) {
  return (
    <div className="flex gap-2">
      <span className="shrink-0 text-muted-foreground tabular-nums">{formatTime(at)}</span>
      <span className="min-w-0 wrap-anywhere whitespace-pre-wrap">
        {LEVEL[level] && <span className="text-warning">{LEVEL[level]} </span>}
        {text}
      </span>
    </div>
  );
});

const asText = (lines: readonly TunnelLogLine[]): string =>
  lines.map(({ at, text }) => `${new Date(at).toISOString()} ${text}`).join("\n");

/** The end of the tunnel's log. Follows new lines until the user scrolls up, and again from the end. */
export function TunnelLog({ tunnel }: { tunnel: Tunnel }) {
  const { lines, error } = useTunnelLog(tunnel.id, isLive(tunnel));
  const scroller = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  useLayoutEffect(() => {
    if (following.current && scroller.current) scroller.current.scrollTop = scroller.current.scrollHeight;
  }, [lines]);

  return (
    <div className="space-y-1">
      <div className="flex items-start gap-1">
        <div
          ref={scroller}
          role="log"
          aria-label={`Log of ${tunnelTitle(tunnel)}`}
          tabIndex={0}
          className="max-h-64 min-w-0 flex-1 overflow-y-auto rounded-md bg-muted px-2.5 py-2 font-mono text-xs outline-none select-text focus-visible:ring-1 focus-visible:ring-ring/50"
          onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
            following.current = scrollHeight - scrollTop - clientHeight <= END_PX;
          }}
        >
          {lines?.map(({ number, at, level, text }) => <LogLine key={number} at={at} level={level} text={text} />)}
          {lines?.length === 0 && <p className="text-muted-foreground">Nothing logged yet</p>}
          {lines === null && error === null && <p className="text-muted-foreground">Loading…</p>}
        </div>
        {lines !== null && lines.length > 0 && <CopyButton value={asText(lines)} label="Copy log" />}
      </div>
      {error !== null && (
        <p role="alert" className="text-xs text-destructive">
          Couldn't read the log: {error}
        </p>
      )}
    </div>
  );
}
