import { CircleStop, Copy, ExternalLink, OctagonX, Pin, PinOff, Play, RotateCw, Trash2 } from "lucide-react";
import { forceStopConfirmation, WAITS } from "@/features/services/service-model";
import { copyToClipboard, runAction } from "@/lib/actions";
import type { ProjectAction } from "@/lib/project-actions";
import { pendingKey, useRemoteStore, type PendingAction, type RemoteState } from "@/stores/remote-store";
import type { Availability, ControlTarget, Remote, RemoteProject, RemoteSnapshot } from "@/types";
import { openAddress } from "./address-row";
import { controlTarget, startProject } from "./remote-actions";
import { remoteName } from "./remote-model";

export const projectTarget = (projectId: string): ControlTarget => ({ kind: "project", id: projectId });

/** What goes on with the project as a whole. */
export const selectProjectPending =
  (remoteId: number, projectId: string) =>
  ({ pending }: Pick<RemoteState, "pending">): PendingAction | undefined =>
    pending[pendingKey(remoteId, projectTarget(projectId))];

/**
 * What can be done with a project of a remote, for its page, the sidebar and the palette: the same
 * actions in the same form as for a project here, but none of them reaches this machine.
 */
export function getRemoteProjectActions(
  remote: Remote,
  project: RemoteProject,
  { addresses, capabilities }: RemoteSnapshot,
  /** Something goes on with the whole project already. */
  pending: boolean,
): ProjectAction[] {
  const remoteId = remote.id;
  const { id, name, controls, rootPath, favorite, url } = project;
  const stopped = project.status === "stopped";
  const target = projectTarget(id);
  const address = url === null ? undefined : addresses.find((candidate) => candidate.url === url);

  const gate = ({ available, reason }: Availability) => ({
    disabled: pending || !available,
    disabledReason: pending ? WAITS : (reason ?? undefined),
  });
  const actions: ProjectAction[] = [];

  if (address) {
    actions.push(
      {
        id: "open-url",
        group: "open",
        label: "Open",
        icon: ExternalLink,
        run: () => openAddress(remoteId, address),
      },
      {
        id: "copy-url",
        group: "open",
        label: "Copy URL",
        icon: Copy,
        run: async () => {
          await runAction("Copy URL", () => copyToClipboard(address.url), { success: "URL copied" });
        },
      },
    );
  }
  if (rootPath !== null) {
    actions.push({
      id: "copy-path",
      group: "open",
      label: "Copy path",
      icon: Copy,
      run: async () => {
        await runAction("Copy path", () => copyToClipboard(rootPath), { success: "Path copied" });
      },
    });
  }

  // A partial project can be started too: what rests of it.
  if (stopped || controls.start.available) {
    actions.push({
      id: "start",
      group: "lifecycle",
      label: "Start",
      icon: Play,
      ...gate(controls.start),
      run: () => startProject(remoteId, project),
    });
  }
  if (stopped) {
    for (const profile of project.launchProfiles) {
      const empty = profile.commands.length === 0;
      actions.push({
        id: `start-profile:${profile.id}`,
        profileId: profile.id,
        group: "lifecycle",
        label: `Start “${profile.name}”`,
        icon: Play,
        ...gate(
          empty
            ? { available: false, reason: "This profile has no commands", fixCommand: null }
            : // A profile brings its own commands, whatever Start would run.
              capabilities.startCommands,
        ),
        run: () => startProject(remoteId, project, { profileId: profile.id }),
      });
    }
  } else {
    actions.push(
      {
        id: "restart",
        group: "lifecycle",
        label: "Restart",
        icon: RotateCw,
        ...gate(controls.restart),
        run: () => controlTarget(remoteId, target, name, "restart"),
      },
      {
        id: "stop",
        group: "lifecycle",
        label: "Stop",
        icon: CircleStop,
        ...gate(controls.stop),
        run: () => controlTarget(remoteId, target, name, "stop"),
      },
    );
    for (const profile of project.launchProfiles) {
      const empty = profile.commands.length === 0;
      actions.push({
        id: `restart-profile:${profile.id}`,
        profileId: profile.id,
        group: "lifecycle",
        label: `Restart “${profile.name}”`,
        icon: RotateCw,
        ...gate(
          empty
            ? { available: false, reason: "This profile has no commands", fixCommand: null }
            : !controls.restart.available
              ? controls.restart
              : capabilities.startCommands,
        ),
        run: () => startProject(remoteId, project, { profileId: profile.id, restart: true }),
      });
    }
    actions.push({
      id: "force-stop",
      group: "lifecycle",
      label: "Force stop…",
      icon: OctagonX,
      destructive: true,
      ...gate(controls.forceStop),
      confirm: forceStopConfirmation(name, remoteName(remote)),
      run: () => controlTarget(remoteId, target, name, "forceStop"),
    });
  }

  actions.push(
    {
      id: "favorite",
      group: "manage",
      label: favorite ? "Unpin" : "Pin",
      icon: favorite ? PinOff : Pin,
      run: async () => {
        await runAction(
          favorite ? "Unpin" : "Pin",
          () => useRemoteStore.getState().setProjectFavorite(remoteId, id, !favorite),
          { success: favorite ? `Unpinned ${name}` : `Pinned ${name}` },
        );
      },
    },
    {
      id: "forget",
      group: "manage",
      label: "Forget…",
      icon: Trash2,
      destructive: true,
      ...gate({ available: stopped, reason: "Stop the project first", fixCommand: null }),
      confirm: {
        title: `Forget ${name}?`,
        description: `LocalDeck forgets this project with its name, start command and launch profiles. Nothing changes on ${remoteName(remote)}. It shows up again if it runs there later.`,
        confirmLabel: "Forget",
      },
      run: async () => {
        await runAction("Forget project", () => useRemoteStore.getState().forgetProject(remoteId, id), {
          success: `Forgot ${name}`,
        });
      },
    },
  );
  return actions;
}
