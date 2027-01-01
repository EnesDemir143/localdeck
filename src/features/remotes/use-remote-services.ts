import { useMemo } from "react";
import type { ServiceActions } from "@/features/services/service-list";
import { readRemoteLog } from "@/lib/tauri";
import { pendingKey, useRemoteStore, type PendingAction } from "@/stores/remote-store";
import type { ControlTarget, Remote } from "@/types";
import { controlTarget, stopWaiting } from "./remote-actions";
import { remoteName } from "./remote-model";

/** What the service list needs to control the units and containers of `remote`. */
export function useRemoteServices(remote: Remote): {
  pendingOf: (target: ControlTarget) => PendingAction | undefined;
  actions: ServiceActions;
} {
  const pending = useRemoteStore((state) => state.pending);
  const { id } = remote;
  const where = remoteName(remote);
  const actions = useMemo<ServiceActions>(
    () => ({
      where,
      control: (target, name, action) => void controlTarget(id, target, name, action),
      cancel: (target, name) => void stopWaiting(id, target, name),
      readLog: (target) => readRemoteLog(id, target),
    }),
    [id, where],
  );
  return { pendingOf: (target) => pending[pendingKey(id, target)], actions };
}
