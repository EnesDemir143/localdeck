import { Fragment } from "react";
import { DropdownMenuItem, DropdownMenuSeparator } from "@/components/ui/dropdown-menu";
import type { ProjectAction, ProjectActionGroup } from "@/lib/project-actions";

const GROUP_ORDER: readonly ProjectActionGroup[] = ["open", "lifecycle", "manage"];

/** Project actions as menu items, with a divider between groups. */
export function ActionItems({
  actions,
  explain = false,
  onInvoke,
}: {
  actions: readonly ProjectAction[];
  /** Says under a disabled action why it is, for everyone to see. */
  explain?: boolean;
  onInvoke: (action: ProjectAction) => void;
}) {
  const groups = GROUP_ORDER.map((group) => actions.filter((action) => action.group === group)).filter(
    (group) => group.length > 0,
  );
  return groups.map((group, index) => (
    <Fragment key={group[0].group}>
      {index > 0 && <DropdownMenuSeparator />}
      {group.map((action) => (
        <DropdownMenuItem
          key={action.id}
          variant={action.destructive ? "destructive" : "default"}
          disabled={action.disabled}
          title={action.disabled ? action.disabledReason : undefined}
          onSelect={() => onInvoke(action)}
        >
          <action.icon aria-hidden />
          <span className="min-w-0 flex-1">
            <span className="block truncate">{action.label}</span>
            {action.disabled && action.disabledReason && (
              <span className={explain ? "block text-xs" : "sr-only"}>{action.disabledReason}</span>
            )}
          </span>
        </DropdownMenuItem>
      ))}
    </Fragment>
  ));
}
