import { useEffect, useState } from "react";
import { listProjectScripts } from "@/lib/tauri";
import type { Project, StartOption } from "@/types";

/**
 * The start command to offer for `project`, or `null` when there is none (yet). Asked for again when
 * the project starts or stops: what is running is the best hint.
 */
export function useSuggestedOption(project: Project | null): StartOption | null {
  const [suggested, setSuggested] = useState<StartOption | null>(null);
  const id = project?.id ?? null;
  const live = project !== null && project.runtimeStatus !== "stopped";
  useEffect(() => {
    if (id === null) {
      setSuggested(null);
      return;
    }
    let cancelled = false;
    listProjectScripts(id).then(
      ({ options, suggestedOption }) => {
        if (!cancelled) setSuggested(options.find((option) => option.id === suggestedOption) ?? null);
      },
      // Only an offer: the command can still be chosen by hand.
      () => undefined,
    );
    return () => {
      cancelled = true;
    };
  }, [id, live]);
  return suggested;
}
