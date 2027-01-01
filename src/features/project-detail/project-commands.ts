import { getSnapshot, listProjectScripts, setLaunchProfiles, setPrimaryCommand } from "@/lib/tauri";
import { useRuntimeStore } from "@/stores/runtime-store";
import type { LaunchProfile, LaunchProfileInput, PrimaryCommand, ProjectScripts } from "@/types";

/** What the dialogs about commands need to know of a project, here or on a remote. */
export interface CommandedProject {
  name: string;
  primaryCommand: PrimaryCommand | null;
  launchProfiles: readonly LaunchProfile[];
}

/** Where a project's commands are found and kept. Keep the object stable: a new one is read anew. */
export interface ProjectCommands {
  listScripts: () => Promise<ProjectScripts>;
  setPrimary: (optionId: string | null) => Promise<void>;
  setProfiles: (profiles: LaunchProfileInput[]) => Promise<void>;
}

/** Pull a fresh snapshot so the page reflects the change before the next 2 s scan. Best effort. */
function refreshSnapshot(): void {
  getSnapshot().then(
    (snapshot) => useRuntimeStore.getState().setSnapshot(snapshot),
    () => {
      // The next runtime update delivers the change.
    },
  );
}

/** Of a project on this machine. */
export const localCommands = (projectId: number): ProjectCommands => ({
  listScripts: () => listProjectScripts(projectId),
  setPrimary: (optionId) => setPrimaryCommand(projectId, optionId),
  setProfiles: async (profiles) => {
    await setLaunchProfiles(projectId, profiles);
    refreshSnapshot();
  },
});
