import type { Project } from "@/types";

const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

/** Favourites first, then name (case-insensitive, locale-aware); id keeps the order stable. */
export function compareProjects(a: Project, b: Project): number {
  if (a.favorite !== b.favorite) return a.favorite ? -1 : 1;
  return collator.compare(a.name, b.name) || a.id - b.id;
}

/** The sidebar's two groups, each in display order. */
export function groupProjects(projects: readonly Project[]): { running: Project[]; stopped: Project[] } {
  const sorted = [...projects].sort(compareProjects);
  return {
    running: sorted.filter((project) => project.runtimeStatus !== "stopped"),
    stopped: sorted.filter((project) => project.runtimeStatus === "stopped"),
  };
}

/** The port a project is known by: the one its URL uses, otherwise its first. */
export function mainPort({ primaryUrl, ports }: Project): number | null {
  const port = primaryUrl ? Number(new URL(primaryUrl.url).port) : 0;
  return port || (ports[0] ?? null);
}
