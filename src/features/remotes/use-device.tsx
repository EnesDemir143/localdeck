import { useCallback, useEffect, useLayoutEffect, useRef } from "react";
import { useLocation } from "react-router";
import { usePolling } from "@/hooks/use-polling";
import { selectRemote, useRemoteStore } from "@/stores/remote-store";

const REFRESH_MS = 30_000;
/** CPU is the difference between two looks, so the first one is soon followed by another. */
const SECOND_LOOK_MS = 3_000;

const remoteIdOf = (pathname: string): number | null => {
  const id = /^\/remotes\/(\d+)(?:\/|$)/.exec(pathname)?.[1];
  return id === undefined ? null : Number(id);
};

/** The remote the sidebar shows; `null` is this machine. Settings keep the last one. */
export function useDeviceId(): number | null {
  const { pathname } = useLocation();
  const shownId = useRemoteStore((state) => state.shownId);
  if (pathname === "/settings") return shownId;
  return remoteIdOf(pathname);
}

function Poller({ remoteId }: { remoteId: number }) {
  const refresh = useRemoteStore((state) => state.refresh);
  usePolling(
    useCallback(() => refresh(remoteId), [refresh, remoteId]),
    REFRESH_MS,
  );
  const read = useRemoteStore((state) => Boolean(state.views[remoteId]?.snapshot));
  const readBefore = useRef(read);
  useEffect(() => {
    if (!read || readBefore.current) return;
    const timer = setTimeout(() => {
      if (document.visibilityState !== "hidden") void refresh(remoteId);
    }, SECOND_LOOK_MS);
    return () => clearTimeout(timer);
  }, [read, refresh, remoteId]);
  return null;
}

/** Mounted once: remembers the device on screen and keeps it up to date while the window can be seen. */
export function DeviceWatcher() {
  const { pathname } = useLocation();
  const id = remoteIdOf(pathname);
  const show = useRemoteStore((state) => state.show);
  const asks = useRemoteStore((state) => state.asks);
  const known = useRemoteStore((state) => selectRemote(id)(state) !== undefined);
  // Settings belong to no device: they keep the one the sidebar shows, without polling it.
  const keepShown = pathname === "/settings";
  useLayoutEffect(() => {
    if (!keepShown) show(id);
  }, [show, id, keepShown]);
  // A new poller looks at once, and doesn't wait for the other remote's answer.
  return id !== null && known ? <Poller key={`${id}:${asks}`} remoteId={id} /> : null;
}
