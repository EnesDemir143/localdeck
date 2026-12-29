import { useState, type ReactNode } from "react";
import { ConfirmDialog } from "@/components/shared/confirm-dialog";
import type { ProjectAction } from "@/lib/project-actions";

/**
 * Runs project actions, after asking where an action wants to be confirmed. Render `dialog` where it
 * stays mounted once the menu that started the action has closed.
 */
export function useConfirmedActions(): {
  /** Does nothing for a missing or disabled action. */
  invoke: (action: ProjectAction | undefined) => void;
  dialog: ReactNode;
} {
  const [asking, setAsking] = useState<ProjectAction | null>(null);
  const [open, setOpen] = useState(false);

  const invoke = (action: ProjectAction | undefined) => {
    if (!action || action.disabled) return;
    if (action.confirm) {
      setAsking(action);
      setOpen(true);
    } else {
      void action.run();
    }
  };

  const dialog = asking?.confirm && (
    <ConfirmDialog
      open={open}
      onOpenChange={setOpen}
      title={asking.confirm.title}
      description={asking.confirm.description}
      confirmLabel={asking.confirm.confirmLabel}
      destructive={asking.destructive}
      onConfirm={asking.run}
    />
  );
  return { invoke, dialog };
}
