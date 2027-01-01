import type { ReactNode } from "react";
import { CopyButton } from "@/components/shared/copy-button";
import { Mono } from "@/components/shared/mono";
import { Button } from "@/components/ui/button";
import { runAction } from "@/lib/actions";
import { formatBytes, formatCpu } from "@/lib/format";
import { openProjectUrl, setPrimaryCommand } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import type { Project, StartOption } from "@/types";
import { URL_SOURCE_LABEL } from "./labels";
import { useSuggestedOption } from "./use-suggested-option";

export function Figure({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col-reverse">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="text-xl font-semibold tabular-nums">{children}</dd>
    </div>
  );
}

export function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-10.5 items-center gap-3 px-3.5 py-1.5">
      <dt className="w-28 shrink-0 text-muted-foreground">{label}</dt>
      <dd className="flex min-w-0 flex-1 items-center gap-1.5">{children}</dd>
    </div>
  );
}

/** While there is no start command: the one LocalDeck would pick, a click away. */
function StartCommand({ project, onChoose }: { project: Project; onChoose: () => void }) {
  const { id, primaryCommand } = project;
  const suggested = useSuggestedOption(primaryCommand === null ? project : null);
  const use = async (option: StartOption) => {
    await runAction("Set start command", () => setPrimaryCommand(id, option.id), {
      success: `Start command set to ${option.label}`,
    });
  };
  return (
    <>
      <span className={primaryCommand ? "min-w-0 truncate font-mono text-xs" : "text-muted-foreground"}>
        {primaryCommand?.label ?? "Not set"}
      </span>
      {/* A long suggestion gives way; beside a command, the command does. */}
      <span className={cn("ml-auto flex items-center gap-1.5", suggested ? "min-w-0" : "shrink-0")}>
        {suggested && (
          <Button
            type="button"
            variant="outline"
            size="xs"
            className="min-w-0 shrink"
            title={suggested.detail ?? undefined}
            onClick={() => void use(suggested)}
          >
            <span className="truncate">
              Use <Mono>{suggested.label}</Mono>
            </span>
          </Button>
        )}
        <Button type="button" variant="outline" size="xs" onClick={onChoose}>
          {primaryCommand ? "Change…" : "Choose…"}
        </Button>
      </span>
    </>
  );
}

/** What a running project costs, where to open it and how it is started. */
export function OverviewSection({ project, onChooseCommand }: { project: Project; onChooseCommand: () => void }) {
  const { id, metrics, primaryUrl } = project;
  const live = project.runtimeStatus !== "stopped";

  return (
    <section aria-label="Overview" className="space-y-5">
      {live && (
        <dl className="flex flex-wrap gap-x-10 gap-y-3">
          <Figure label="CPU">{formatCpu(metrics.cpuPercent)}</Figure>
          <Figure label="Memory">{formatBytes(metrics.memoryBytes)}</Figure>
          <Figure label="Processes">{metrics.processCount}</Figure>
        </dl>
      )}
      <dl className="panel">
        <Fact label="Address">
          {primaryUrl ? (
            <>
              {live ? (
                <button
                  type="button"
                  title={`Open ${primaryUrl.url}`}
                  className="min-w-0 truncate rounded-sm text-link underline-offset-2 outline-none hover:underline focus-visible:ring-1 focus-visible:ring-ring/50"
                  onClick={() =>
                    void runAction("Open URL", () => openProjectUrl(id), { success: `Opened ${primaryUrl.url}` })
                  }
                >
                  {primaryUrl.url}
                </button>
              ) : (
                <span className="min-w-0 truncate">{primaryUrl.url}</span>
              )}
              <CopyButton value={primaryUrl.url} label="Copy URL" />
              <span className="ml-auto shrink-0 text-xs text-muted-foreground">
                {URL_SOURCE_LABEL[primaryUrl.source]}
              </span>
            </>
          ) : (
            <span className="text-muted-foreground">No URL detected yet</span>
          )}
        </Fact>
        <Fact label="Start command">
          <StartCommand project={project} onChoose={onChooseCommand} />
        </Fact>
      </dl>
    </section>
  );
}
