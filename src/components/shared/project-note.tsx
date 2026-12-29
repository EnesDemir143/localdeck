import { TriangleAlert } from "lucide-react";
import { mainPort } from "@/lib/project-list";
import { cn } from "@/lib/utils";
import type { Project } from "@/types";

/** The one thing worth knowing at a glance: a problem, a transition, or else where the project listens. */
export function ProjectNote({ project, className }: { project: Project; className?: string }) {
  if (project.attention.length > 0) {
    return (
      <span
        role="img"
        aria-label="Needs attention"
        title={project.attention.map((item) => item.message).join("\n")}
        className={cn("shrink-0 text-warning", className)}
      >
        <TriangleAlert className="size-3.5" />
      </span>
    );
  }
  const note = "shrink-0 text-xs text-muted-foreground tabular-nums";
  if (project.stopPending) return <span className={cn(note, className)}>Stopping…</span>;
  if (project.runtimeStatus === "partial") return <span className={cn(note, "text-warning", className)}>Partial</span>;
  const port = project.runtimeStatus === "running" ? mainPort(project) : null;
  return port === null ? null : <span className={cn(note, className)}>{port}</span>;
}
