import { announceOutcome } from "@/features/services/announce";
import { VERB } from "@/features/services/service-model";
import { runAction } from "@/lib/actions";
import { useRemoteStore } from "@/stores/remote-store";
import type { ControlAction, ControlTarget, RemoteProject } from "@/types";

/* Every action reports its outcome itself and never rejects. */

export const controlTarget = (
  remoteId: number,
  target: ControlTarget,
  name: string,
  action: ControlAction,
): Promise<void> =>
  announceOutcome(`${VERB[action]} ${name}`, () =>
    useRemoteStore.getState().controlRemote(remoteId, target, action),
  );

/** With neither a profile nor a port: as the project was last started. */
export const startProject = (
  remoteId: number,
  { id, name, launchProfiles }: RemoteProject,
  options: { profileId?: string | null; port?: number | null; restart?: boolean } = {},
): Promise<void> => {
  const profile = options.profileId
    ? launchProfiles.find(({ id }) => id === options.profileId)?.name
    : undefined;
  const label = options.restart
    ? `Restart ${name}${profile === undefined ? "" : ` (${profile})`}`
    : `Start ${name}`;
  return announceOutcome(label, () => useRemoteStore.getState().startRemoteProject(remoteId, id, options));
};

/** The action that was waited for says itself that it was given up. */
export async function stopWaiting(remoteId: number, target: ControlTarget, name: string): Promise<void> {
  await runAction(
    `Stop waiting for ${name}`,
    () => useRemoteStore.getState().cancelRemoteAction(remoteId, target),
    { success: false },
  );
}

/** One place up or down in the device list. */
export async function moveRemote(remoteId: number, by: -1 | 1): Promise<void> {
  const { remotes, orderRemotes } = useRemoteStore.getState();
  const ids = remotes?.map(({ id }) => id) ?? [];
  const from = ids.indexOf(remoteId);
  const to = from + by;
  if (from === -1 || to < 0 || to >= ids.length) return;
  [ids[from], ids[to]] = [ids[to], ids[from]];
  await runAction("Change the order of devices", () => orderRemotes(ids), { success: false });
}
