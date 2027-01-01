import { useId } from "react";
import { cn } from "@/lib/utils";
import type { TunnelProvider } from "@/types";
import { ReachLabel } from "./reach-label";
import { isReady, reachOf, type Audience, type ShareGroup, type ShareTools } from "./share-options";
import { ShareToolNote } from "./share-tool-note";

/** The ways to share as radio buttons. One that can't be used stays listed and says why. */
export function ShareProviderList({
  groups,
  tools,
  server,
  selected,
  audience,
  onSelect,
}: {
  groups: readonly ShareGroup[];
  tools: ShareTools | null;
  /** The remote the port is on; `null` for this machine. */
  server: string | null;
  selected: TunnelProvider | null;
  audience: Audience;
  onSelect: (provider: TunnelProvider) => void;
}) {
  const id = useId();
  return (
    <fieldset className="min-w-0">
      <legend className="sr-only">Share with</legend>
      <div className="space-y-0.5 rounded-xl bg-muted p-1.5">
        {groups.map(({ tool, blocked, ways }) => {
          const noteId = `${id}-${ways[0].provider}-note`;
          return (
            <div key={ways[0].provider}>
              {ways.map(({ provider, name, description }) => {
                const optionId = `${id}-${provider}`;
                const ready = blocked === undefined && isReady(provider, tools);
                return (
                  <label
                    key={provider}
                    className={cn(
                      "flex items-baseline gap-2 rounded-md px-2 py-1.5",
                      ready ? "hover:bg-accent has-checked:bg-accent" : "opacity-60",
                    )}
                  >
                    <input
                      type="radio"
                      name={`${id}-provider`}
                      className="translate-y-0.5 accent-primary"
                      checked={selected === provider}
                      disabled={!ready}
                      aria-labelledby={`${optionId}-name`}
                      aria-describedby={`${optionId}-reach ${optionId}-description${ready ? "" : ` ${noteId}`}`}
                      onChange={() => onSelect(provider)}
                    />
                    <span className="min-w-0 flex-1">
                      <span className="flex flex-wrap items-baseline justify-between gap-x-3">
                        <span id={`${optionId}-name`} className="font-medium">
                          {name}
                        </span>
                        <ReachLabel id={`${optionId}-reach`} reach={reachOf(provider, audience)} />
                      </span>
                      <span id={`${optionId}-description`} className="block text-xs text-muted-foreground">
                        {description}
                      </span>
                    </span>
                  </label>
                );
              })}
              {blocked !== undefined && (
                <p id={noteId} className="py-1.5 pr-2 pl-7.5 text-xs text-muted-foreground">
                  {blocked}
                </p>
              )}
              {blocked === undefined && tool !== null && (
                <ShareToolNote id={noteId} toolId={tool} tool={tools?.[tool]} server={server} />
              )}
            </div>
          );
        })}
      </div>
    </fieldset>
  );
}
