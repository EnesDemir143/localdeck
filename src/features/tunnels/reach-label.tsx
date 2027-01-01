import { usePlatform } from "@/hooks/use-platform";
import { cn } from "@/lib/utils";
import type { TunnelReach } from "@/types";
import { REACH, reachLabel } from "./tunnel-model";

/** Who can open an address, in words. */
export function ReachLabel({ reach, id, title }: { reach: TunnelReach; id?: string; title?: string }) {
  const platform = usePlatform();
  return (
    <span id={id} title={title} className={cn("shrink-0 text-xs", REACH[reach].className)}>
      {reachLabel(reach, platform)}
    </span>
  );
}
