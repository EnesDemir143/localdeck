import { useId, useState, type FormEvent } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { PrimaryCommandSection } from "@/features/project-detail/primary-command-section";
import type { ProjectCommands } from "@/features/project-detail/project-commands";
import { InlineError } from "@/features/project-detail/project-settings-dialog";
import { toErrorPayload } from "@/lib/errors";
import { useRemoteStore } from "@/stores/remote-store";
import type { ErrorPayload, RemoteProject } from "@/types";

function SettingsForm({
  remoteId,
  project,
  commands,
  onClose,
}: {
  remoteId: number;
  project: RemoteProject;
  commands: ProjectCommands;
  onClose: () => void;
}) {
  const nameId = useId();
  const setProjectName = useRemoteStore((state) => state.setProjectName);
  const before = project.name === project.detectedName ? "" : project.name;
  const [text, setText] = useState(before);
  const [error, setError] = useState<ErrorPayload | null>(null);
  const [busy, setBusy] = useState(false);

  const save = async (event: FormEvent) => {
    event.preventDefault();
    const name = text.trim();
    if (name === before) {
      onClose();
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await setProjectName(remoteId, project.id, name || null);
      toast.success("Project settings saved");
      onClose();
    } catch (failure) {
      setError(toErrorPayload(failure));
    } finally {
      setBusy(false);
    }
  };
  return (
    <form onSubmit={(event) => void save(event)} className="grid grid-cols-1 gap-3">
      <div className="grid gap-1.5">
        <Label htmlFor={nameId}>Display name</Label>
        <Input
          id={nameId}
          value={text}
          placeholder={project.detectedName}
          onChange={(event) => setText(event.target.value)}
        />
        <p className="text-xs text-muted-foreground">Leave blank to use the detected name.</p>
      </div>
      {project.rootPath !== null && <PrimaryCommandSection project={project} commands={commands} onError={setError} />}
      {error && <InlineError error={error} />}
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" disabled={busy}>
          {busy ? "Saving…" : "Save"}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** Name and start command of a project on a remote. */
export function RemoteProjectSettingsDialog({
  remoteId,
  project,
  commands,
  open,
  onOpenChange,
}: {
  remoteId: number;
  project: RemoteProject;
  commands: ProjectCommands;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[calc(100vh-2rem)] grid-cols-1 overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Project settings</DialogTitle>
          <DialogDescription>
            For <span className="font-medium wrap-anywhere text-foreground">{project.name}</span>. Saved on this machine
            only.
          </DialogDescription>
        </DialogHeader>
        {open && (
          <SettingsForm
            remoteId={remoteId}
            project={project}
            commands={commands}
            onClose={() => onOpenChange(false)}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
