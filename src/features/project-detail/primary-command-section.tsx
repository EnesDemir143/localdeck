import { useCallback, useEffect, useId, useState } from "react";
import { toast } from "sonner";
import { ErrorState } from "@/components/shared/error-state";
import { Mono } from "@/components/shared/mono";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { toErrorPayload } from "@/lib/errors";
import type { ErrorPayload, ProjectScripts, StartOption } from "@/types";
import type { CommandedProject, ProjectCommands } from "./project-commands";
import { groupBySource, SOURCE_LABEL } from "./start-options";

type ScriptsState =
  | { status: "loading"; data: null }
  | { status: "error"; data: null; error: ErrorPayload }
  | { status: "ready"; data: ProjectScripts };

/** Start command: pick one discovered start option, grouped by where it was found. */
export function PrimaryCommandSection({
  project,
  commands,
  onError,
}: {
  project: CommandedProject;
  commands: ProjectCommands;
  onError: (error: ErrorPayload | null) => void;
}) {
  const groupId = useId();
  const [state, setState] = useState<ScriptsState>({ status: "loading", data: null });
  const [pending, setPending] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let cancelled = false;
    commands.listScripts().then(
      (data) => {
        if (!cancelled) setState({ status: "ready", data });
      },
      (failure: unknown) => {
        if (!cancelled) setState({ status: "error", data: null, error: toErrorPayload(failure) });
      },
    );
    return () => {
      cancelled = true;
    };
  }, [commands, attempt]);

  const choose = useCallback(
    async (option: StartOption | null) => {
      setPending(true);
      onError(null);
      try {
        await commands.setPrimary(option?.id ?? null);
        toast.success(option === null ? "Start command cleared" : `Start command set to ${option.label}`);
        setAttempt((n) => n + 1);
      } catch (failure) {
        onError(toErrorPayload(failure));
      } finally {
        setPending(false);
      }
    },
    [commands, onError],
  );

  const data = state.data;
  const groups = data === null ? [] : groupBySource(data.options);
  const usesPackageManager = data?.options.some((option) => option.source === "packageJson") ?? false;
  return (
    <section className="space-y-2 rounded-xl bg-muted p-3" aria-labelledby={groupId}>
      <div className="flex items-center justify-between gap-2">
        <h3 id={groupId} className="font-medium">
          Start command
        </h3>
        <Button
          type="button"
          variant="ghost"
          size="xs"
          disabled={pending || data === null || data.primaryOption === null}
          onClick={() => void choose(null)}
        >
          Clear
        </Button>
      </div>
      <p className="text-muted-foreground">
        Currently:{" "}
        {project.primaryCommand ? <Mono className="wrap-anywhere">{project.primaryCommand.label}</Mono> : "Not set"}
      </p>

      {state.status === "loading" && (
        <div role="status" aria-label="Loading start options" className="space-y-1.5">
          <Skeleton className="h-6 w-full" />
          <Skeleton className="h-6 w-full" />
        </div>
      )}
      {state.status === "error" && (
        <ErrorState error={state.error} className="py-3" onRetry={() => setAttempt((n) => n + 1)} />
      )}
      {data !== null && (
        <>
          {usesPackageManager && (
            <p className="text-xs text-muted-foreground">
              Package manager: <Mono>{data.packageManager}</Mono>
              {!data.packageManagerDetected && " (assumed: no lockfile found)"}
            </p>
          )}
          {data.options.length === 0 ? (
            <p className="text-muted-foreground">
              No start options found. LocalDeck reads package.json scripts, Makefile targets, justfile recipes,
              composer.json scripts, Cargo.toml (crates with a binary), docker-compose files and Python project
              scripts (pyproject.toml) in the project root.
            </p>
          ) : (
            <div className="max-h-52 space-y-2 overflow-y-auto">
              {groups.map((group) => {
                const headingId = `${groupId}-${group.source}`;
                return (
                  <div key={group.source} role="radiogroup" aria-labelledby={headingId} className="space-y-0.5">
                    <p id={headingId} className="px-1.5 text-xs font-medium text-muted-foreground">
                      {SOURCE_LABEL[group.source]}
                    </p>
                    {group.options.map((option) => (
                      <label
                        key={option.id}
                        className="flex cursor-pointer items-baseline gap-2 rounded-md px-1.5 py-1 hover:bg-muted/60"
                      >
                        <input
                          type="radio"
                          name={`${groupId}-option`}
                          className="shrink-0 translate-y-0.5 accent-primary"
                          checked={data.primaryOption === option.id}
                          disabled={pending}
                          onChange={() => void choose(option)}
                        />
                        <Mono className="min-w-0 font-medium wrap-anywhere">{option.label}</Mono>
                        {option.detail && (
                          <Mono
                            className="min-w-0 flex-1 truncate text-xs text-muted-foreground"
                            title={option.detail}
                          >
                            {option.detail}
                          </Mono>
                        )}
                      </label>
                    ))}
                  </div>
                );
              })}
            </div>
          )}
        </>
      )}
    </section>
  );
}
