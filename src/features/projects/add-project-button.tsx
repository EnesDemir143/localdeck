import { FolderPlus, Plus } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router";
import { Button } from "@/components/ui/button";
import { runAction } from "@/lib/actions";
import { pickAndAddProject } from "@/lib/tauri";

/**
 * Opens the native folder picker (owned by the backend), remembers the chosen folder as a
 * project and opens its page. Cancelling the picker does nothing. `compact` is the icon-only form
 * beside a heading; the label is then its accessible name and tooltip.
 */
export function AddProjectButton({ compact = false }: { compact?: boolean }) {
  const navigate = useNavigate();
  const [busy, setBusy] = useState(false);

  const add = async () => {
    setBusy(true);
    try {
      const id = await runAction("Add project", pickAndAddProject, { success: false });
      if (typeof id === "number") void navigate(`/projects/${id}`);
    } finally {
      setBusy(false);
    }
  };

  if (compact) {
    return (
      <Button
        type="button"
        variant="ghost"
        size="icon-xs"
        className="text-muted-foreground"
        aria-label="Add project"
        title="Add project"
        disabled={busy}
        onClick={() => void add()}
      >
        <Plus aria-hidden />
      </Button>
    );
  }
  return (
    <Button type="button" size="sm" disabled={busy} onClick={() => void add()}>
      <FolderPlus aria-hidden />
      Add project
    </Button>
  );
}
