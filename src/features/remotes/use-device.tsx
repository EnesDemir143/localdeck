import { useCallback, useLayoutEffect } from "react";
import { useLocation } from "react-router";
import { usePolling } from "@/hooks/use-polling";
import { selectRemote, useRemoteStore } from "@/stores/remote-store";

const REFRESH_MS = 30_000;

/** The remote the route is about; `null` is this machine. Settings belong to no device and keep the last one. */
export function useDeviceId(): number | null {
  const { pathname } = useLocation();
  const shownId = useRemoteStore((state) => state.shownId);
  if (pathname === "/settings") return shownId;
  const id = /^\/remotes\/(\d+)(?:\/|$)/.exec(pathname)?.[1];
  return id === undefined ? null : Number(id);
}

function Poller({ remoteId }: { remoteId: number }) {
  const refresh = useRemoteStore((state) => state.refresh);
  usePolling(
    useCallback(() => refresh(remoteId), [refresh, remoteId]),
    REFRESH_MS,
  );
  return null;
}

/** Mounted once: remembers the device on screen and keeps it up to date while the window can be seen. */
export function DeviceWatcher() {
  const id = useDeviceId();
  const show = useRemoteStore((state) => state.show);
  const asks = useRemoteStore((state) => state.asks);
  const known = useRemoteStore((state) => selectRemote(id)(state) !== undefined);
  useLayoutEffect(() => show(id), [show, id]);
  // A new poller looks at once, and doesn't wait for the other remote's answer.
  return id !== null && known ? <Poller key={`${id}:${asks}`} remoteId={id} /> : null;
}
