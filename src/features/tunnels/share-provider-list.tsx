import { useId } from "react";
import { cn } from "@/lib/utils";
import type { TunnelOverview } from "@/types";
import { reachOf, SHARE_TOOLS, type ShareProvider } from "./share-options";
import { ShareToolNote } from "./share-tool-note";
import { PROVIDER_LABEL, REACH } from "./tunnel-model";

/** The ways to share as radio buttons. One whose tool isn't ready stays listed and says why. */
export function ShareProviderList({
  overview,
  selected,
  inviteOnly,
  onSelect,
}: {
  overview: TunnelOverview | null;
  selected: ShareProvider | null;
  inviteOnly: boolean;
  onSelect: (provider: ShareProvider) => void;
}) {
  const id = useId();
  return (
    <fieldset className="min-w-0">
      <legend className="sr-only">Share with</legend>
      <div className="space-y-0.5 rounded-xl bg-muted p-1.5">
        {SHARE_TOOLS.map(({ tool, name, providers }) => {
          const ready = overview?.[tool].state === "ready";
          const noteId = `${id}-${tool}`;
          return (
            <div key={tool}>
              {providers.map(({ provider, description }) => {
                const optionId = `${id}-${provider}`;
                const reach = REACH[reachOf(provider, inviteOnly)];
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
                          {PROVIDER_LABEL[provider]}
                        </span>
                        <span id={`${optionId}-reach`} className={cn("text-xs", reach.className)}>
                          {reach.label}
                        </span>
                      </span>
                      <span id={`${optionId}-description`} className="block text-xs text-muted-foreground">
                        {description}
                      </span>
                    </span>
                  </label>
                );
              })}
              <ShareToolNote id={noteId} name={name} tool={overview?.[tool]} />
            </div>
          );
        })}
      </div>
    </fieldset>
  );
}
