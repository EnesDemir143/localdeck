import { formatUptime } from "@/lib/format";
import type { Project } from "@/types";
import { useNow } from "./use-now";

/** Uptime of the project = age of its oldest component root process. */
function oldestRootStart(project: Project): number | null {
  let oldest: number | null = null;
  for (const component of project.components) {
    const root = project.processes.find((process) => process.pid === component.rootPid);
    if (root?.startedAt != null && (oldest === null || root.startedAt < oldest)) oldest = root.startedAt;
  }
  return oldest;
}

const HOUR_MS = 3_600_000;

/** Ticks on its own, so the page around it doesn't re-render: every second while seconds are shown. */
export function Uptime({ project }: { project: Project }) {
  const startedAt = oldestRootStart(project);
  const showsSeconds = startedAt !== null && Date.now() - startedAt < HOUR_MS;
  const now = useNow(showsSeconds ? 1000 : 30_000);
  return startedAt === null ? null : (
    <span title="Uptime" className="tabular-nums">
      {formatUptime(startedAt, now)}
    </span>
  );
}
