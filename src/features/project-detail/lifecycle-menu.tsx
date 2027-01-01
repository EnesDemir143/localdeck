import { ChevronDown, Play, RotateCw } from "lucide-react";
import type { ReactNode } from "react";
import { Mono } from "@/components/shared/mono";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { ProjectAction } from "@/lib/project-actions";
import type { CommandedProject } from "./project-commands";

export type LifecycleMode = "start" | "restart";

/** The item's label, with the reason underneath when it is unavailable, as in `ActionItems explain`. */
function ItemBody({ children, reason }: { children: ReactNode; reason?: string }) {
  return (
    <span className="min-w-0 flex-1">
      <span className="block truncate">{children}</span>
      {reason && <span className="block text-xs">{reason}</span>}
    </span>
  );
}

/**
 * The chevron half of the header's Start / Restart split button: the primary command, each
 * launch profile, and the "on a free port" variants of both.
 */
export function LifecycleMenu({
  mode,
  project,
  primaryLabel = "Primary command",
  actions,
  onInvoke,
  onFreePort,
}: {
  mode: LifecycleMode;
  project: CommandedProject;
  /** What runs without a profile. */
  primaryLabel?: string;
  actions: readonly ProjectAction[];
  onInvoke: (action: ProjectAction) => void;
  /** Opens the free-port dialog for the primary command (`null`) or one profile. */
  onFreePort: (profileId: string | null) => void;
}) {
  const verb = mode === "start" ? "Start" : "Restart";
  const Icon = mode === "start" ? Play : RotateCw;
  const primary = actions.find((action) => action.id === mode);
  const profileActions = actions.filter(
    (action) => action.profileId !== undefined && action.id.startsWith(`${mode}-profile:`),
  );
  const primaryCommand = project.primaryCommand;
  const profileName = ({ profileId }: ProjectAction) =>
    project.launchProfiles.find((profile) => profile.id === profileId)?.name;
  const primaryDisabled = primary?.disabled ?? true;
  const primaryReason = primary?.disabled ? primary.disabledReason : undefined;
  const freePortPrimaryDisabled = primaryDisabled || primaryCommand === null;
  const freePortPrimaryReason = freePortPrimaryDisabled
    ? (primary?.disabledReason ?? (primaryCommand === null ? "No start command configured" : undefined))
    : undefined;

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button type="button" variant="outline" size="icon-sm" aria-label={`${verb} options`}>
          <ChevronDown aria-hidden />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-64">
        <DropdownMenuLabel className="text-xs font-medium text-muted-foreground">{verb}</DropdownMenuLabel>
        <DropdownMenuItem
          disabled={primaryDisabled}
          title={primaryReason}
          onSelect={() => primary && onInvoke(primary)}
        >
          <Icon aria-hidden />
          <ItemBody reason={primaryDisabled ? primaryReason : undefined}>
            {primaryLabel}
            {primaryCommand && <Mono className="ml-1.5 text-xs text-muted-foreground">{primaryCommand.label}</Mono>}
          </ItemBody>
        </DropdownMenuItem>
        {profileActions.map((action) => (
          <DropdownMenuItem
            key={action.id}
            disabled={action.disabled}
            title={action.disabled ? action.disabledReason : undefined}
            onSelect={() => onInvoke(action)}
          >
            <Icon aria-hidden />
            <ItemBody reason={action.disabled ? action.disabledReason : undefined}>{profileName(action)}</ItemBody>
          </DropdownMenuItem>
        ))}
        <DropdownMenuSeparator />
        <DropdownMenuLabel className="text-xs font-medium text-muted-foreground">{verb} on a free port</DropdownMenuLabel>
        <DropdownMenuItem
          disabled={freePortPrimaryDisabled}
          title={freePortPrimaryReason}
          onSelect={() => onFreePort(null)}
        >
          <Icon aria-hidden />
          <ItemBody reason={freePortPrimaryReason}>{primaryLabel}…</ItemBody>
        </DropdownMenuItem>
        {profileActions.map((action) => (
          <DropdownMenuItem
            key={`port-${action.id}`}
            disabled={action.disabled}
            title={action.disabled ? action.disabledReason : undefined}
            onSelect={() => action.profileId !== undefined && onFreePort(action.profileId)}
          >
            <Icon aria-hidden />
            <ItemBody reason={action.disabled ? action.disabledReason : undefined}>{profileName(action)}…</ItemBody>
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
