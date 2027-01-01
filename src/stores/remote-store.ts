import { create } from "zustand";
import { toErrorPayload } from "@/lib/errors";
import { structuralShare } from "@/lib/structural-share";
import { addRemote, listRemotes, refreshRemote, removeRemote } from "@/lib/tauri";
import type { ErrorPayload, Remote, RemoteAddress, RemoteProject, RemoteSnapshot } from "@/types";
import { useUiStore } from "./ui-store";

/** What is known of one remote since the window opened. */
export interface RemoteView {
  /** The last facts read; they stay when a later look fails. */
  snapshot: RemoteSnapshot | null;
  /** Why the last look failed. */
  error: ErrorPayload | null;
  /** The user asked for the look that is under way. The ones in between stay quiet. */
  asked: boolean;
  /** The look that is under way. */
  reading: Promise<void> | null;
}

export interface RemoteState {
  /** By name; `null` until the list could be loaded. */
  remotes: readonly Remote[] | null;
  listError: ErrorPayload | null;
  views: Readonly<Record<number, RemoteView>>;
  /** The device on screen, for pages that belong to none; `null` is this machine. */
  shownId: number | null;
  /** Counts the looks the user asked for. */
  asks: number;
  addOpen: boolean;

  load: () => Promise<void>;
  /** Reads the server; joins a look that is under way. Never rejects: the outcome is in `views`. */
  refresh: (remoteId: number) => Promise<void>;
  /** Has the poller look now. */
  askRefresh: (remoteId: number) => void;
  /** Connects first and rejects when that fails. */
  add: (target: string) => Promise<Remote>;
  remove: (remoteId: number) => Promise<void>;
  show: (remoteId: number | null) => void;
  setAddOpen: (open: boolean) => void;
}

const UNREAD: RemoteView = { snapshot: null, error: null, asked: false, reading: null };

const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

function without(state: RemoteState, remoteId: number): Partial<RemoteState> {
  const { [remoteId]: _removed, ...views } = state.views;
  return {
    remotes: state.remotes?.filter(({ id }) => id !== remoteId) ?? null,
    views,
    shownId: state.shownId === remoteId ? null : state.shownId,
  };
}

export const useRemoteStore = create<RemoteState>()((set, get) => ({
  remotes: null,
  listError: null,
  views: {},
  shownId: null,
  asks: 0,
  addOpen: false,

  load: () =>
    listRemotes().then(
      (remotes) => set({ remotes, listError: null }),
      (failure: unknown) => set({ listError: toErrorPayload(failure) }),
    ),

  refresh: (remoteId) => {
    const underWay = get().views[remoteId]?.reading;
    if (underWay) return underWay;
    const settle = (outcome: (view: RemoteView) => Partial<RemoteView>) =>
      set((state) => {
        const view = state.views[remoteId];
        // The remote was removed in the meantime.
        if (!view || view.reading !== reading) return state;
        return { views: { ...state.views, [remoteId]: { ...view, asked: false, reading: null, ...outcome(view) } } };
      });
    const reading: Promise<void> = refreshRemote(remoteId).then(
      (snapshot) => settle((view) => ({ snapshot: structuralShare(view.snapshot, snapshot), error: null })),
      (failure: unknown) => {
        const error = toErrorPayload(failure);
        if (error.code === "REMOTE_NOT_FOUND") set((state) => without(state, remoteId));
        else settle(() => ({ error }));
      },
    );
    set(({ views }) => ({ views: { ...views, [remoteId]: { ...(views[remoteId] ?? UNREAD), reading } } }));
    return reading;
  },

  askRefresh: (remoteId) =>
    set(({ views, asks }) => ({
      asks: asks + 1,
      views: { ...views, [remoteId]: { ...(views[remoteId] ?? UNREAD), asked: true } },
    })),

  add: async (target) => {
    const remote = await addRemote(target);
    const known = get().remotes;
    const others = known?.filter(({ id }) => id !== remote.id) ?? [];
    set({ remotes: [...others, remote].sort((a, b) => collator.compare(a.name, b.name) || a.id - b.id) });
    // The others are not known yet.
    if (known === null) void get().load();
    return remote;
  },

  remove: async (remoteId) => {
    await removeRemote(remoteId);
    set((state) => without(state, remoteId));
  },

  show: (shownId) => {
    if (get().shownId === shownId) return;
    set({ shownId });
    // It was about the other device's projects.
    useUiStore.getState().setSearchQuery("");
  },
  setAddOpen: (addOpen) => set({ addOpen }),
}));

/* ── Selectors: stable while that part of the remote is unchanged ───────── */

const NO_PROJECTS: readonly RemoteProject[] = [];
const NO_ADDRESSES: readonly RemoteAddress[] = [];

export const selectRemote =
  (remoteId: number | null) =>
  (state: RemoteState): Remote | undefined =>
    remoteId === null ? undefined : state.remotes?.find(({ id }) => id === remoteId);

export const selectRemoteSnapshot =
  (remoteId: number | null) =>
  (state: RemoteState): RemoteSnapshot | null =>
    remoteId === null ? null : (state.views[remoteId]?.snapshot ?? null);

export const selectRemoteProjects =
  (remoteId: number) =>
  (state: RemoteState): readonly RemoteProject[] =>
    state.views[remoteId]?.snapshot?.projects ?? NO_PROJECTS;

export const selectRemoteAddresses =
  (remoteId: number) =>
  (state: RemoteState): readonly RemoteAddress[] =>
    state.views[remoteId]?.snapshot?.addresses ?? NO_ADDRESSES;
