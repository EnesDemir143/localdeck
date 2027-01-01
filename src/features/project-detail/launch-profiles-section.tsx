import { Pencil, Plus, Trash2 } from "lucide-react";
import { Fragment, useId, useState } from "react";
import { ConfirmDialog } from "@/components/shared/confirm-dialog";
import { Mono } from "@/components/shared/mono";
import { SectionHeader } from "@/components/shared/section-header";
import { Button } from "@/components/ui/button";
import { runAction } from "@/lib/actions";
import type { LaunchProfile } from "@/types";
import { LaunchProfileDialog, MAX_PROFILES, toProfileInput } from "./launch-profile-dialog";
import type { CommandedProject, ProjectCommands } from "./project-commands";

/** Named sets of commands that start together; managed here, started from the header menu. */
export function LaunchProfilesSection({
  project,
  commands,
}: {
  project: CommandedProject;
  commands: ProjectCommands;
}) {
  const [editing, setEditing] = useState<LaunchProfile | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const [deleting, setDeleting] = useState<LaunchProfile | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);

  const profiles = project.launchProfiles;
  const full = profiles.length >= MAX_PROFILES;
  const limitId = useId();
  const limitReason = full ? `At most ${MAX_PROFILES} profiles per project` : undefined;

  const openEditor = (profile: LaunchProfile | null) => {
    setEditing(profile);
    setEditorOpen(true);
  };

  const confirmDelete = async () => {
    if (!deleting) return;
    const target = deleting;
    const remaining = profiles.filter((profile) => profile.id !== target.id).map(toProfileInput);
    await runAction(`Delete profile ${target.name}`, () => commands.setProfiles(remaining), {
      success: `Deleted profile “${target.name}”`,
    });
  };

  return (
    <section aria-label="Launch profiles" className="space-y-2">
      <SectionHeader
        title="Launch profiles"
        count={profiles.length}
        actions={
          <>
            <Button
              type="button"
              variant="ghost"
              size="xs"
              className="-mr-2.5"
              disabled={full}
              title={limitReason}
              aria-describedby={full ? limitId : undefined}
              onClick={() => openEditor(null)}
            >
              <Plus aria-hidden />
              New profile
            </Button>
            {limitReason && (
              <span id={limitId} className="sr-only">
                {limitReason}
              </span>
            )}
          </>
        }
      />
      {profiles.length === 0 ? (
        <p className="text-muted-foreground">
          A profile starts several commands together, such as a web server and its API.
        </p>
      ) : (
        <ul className="panel">
          {profiles.map((profile) => (
            <li key={profile.id} className="flex items-start gap-2 px-3.5 py-3">
              <div className="min-w-0 flex-1 space-y-0.5">
                <p className="font-medium">{profile.name}</p>
                <p className="flex flex-wrap gap-x-2 gap-y-0.5 text-xs text-muted-foreground">
                  {profile.commands.map((command, index) => (
                    <Fragment key={`${command.label}-${index}`}>
                      {index > 0 && <span aria-hidden>+</span>}
                      <Mono>{command.label}</Mono>
                    </Fragment>
                  ))}
                </p>
              </div>
              <Button
                type="button"
                variant="ghost"
                size="icon-xs"
                aria-label={`Edit ${profile.name}`}
                title="Edit"
                className="text-muted-foreground"
                onClick={() => openEditor(profile)}
              >
                <Pencil aria-hidden />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon-xs"
                aria-label={`Delete ${profile.name}`}
                title="Delete"
                className="text-muted-foreground"
                onClick={() => {
                  setDeleting(profile);
                  setDeleteOpen(true);
                }}
              >
                <Trash2 aria-hidden />
              </Button>
            </li>
          ))}
        </ul>
      )}

      <LaunchProfileDialog
        project={project}
        commands={commands}
        profile={editing}
        open={editorOpen}
        onOpenChange={setEditorOpen}
      />
      <ConfirmDialog
        open={deleteOpen}
        onOpenChange={setDeleteOpen}
        destructive
        title={deleting ? `Delete profile “${deleting.name}”?` : "Delete profile?"}
        description="The profile is removed from LocalDeck. Running processes and your project files are not touched."
        confirmLabel="Delete"
        onConfirm={confirmDelete}
      />
    </section>
  );
}
