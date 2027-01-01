import { create } from "zustand";
import { toErrorPayload } from "@/lib/errors";
import { structuralShare } from "@/lib/structural-share";
import {
  addRemote,
  cancelRemoteAction,
  controlRemote,
  forgetRemoteProject,
  listRemotes,
  orderRemotes,
  refreshRemote,
  removeRemote,
  setRemoteAgentAccess,
  setRemoteAlias,
  setRemoteProjectFavorite,
  setRemoteProjectName,
  startRemoteProject,
} from "@/lib/tauri";
import type {
  ActionOutcome,
  ControlAction,
  ControlTarget,
  ErrorPayload,
  Remote,
  RemoteAddress,
  RemoteAgentAccess,
  RemoteProject,
  RemoteSnapshot,
} from "@/types";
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

/** Something the user started that hasn't shown its result yet. */
export interface PendingAction {
  action: ControlAction;
  /**
   * `waiting` for the machine to show the wanted state, `cancelling` that wait, or `reading` the
   * machine again now that the outcome is known.
   */
  phase: "waiting" | "cancelling" | "reading";
}

export interface RemoteState {
  /** In the user's order; `null` until the list could be loaded. */
  remotes: readonly Remote[] | null;
  listError: ErrorPayload | null;
  views: Readonly<Record<number, RemoteView>>;
  /** By `pendingKey`. */
  pending: Readonly<Record<string, PendingAction>>;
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
  /** Reads the server after something changed there: an answer that is under way may be older. */
  reread: (remoteId: number) => Promise<void>;
  /** Connects first and rejects when that fails. */
  add: (target: string) => Promise<Remote>;
  remove: (remoteId: number) => Promise<void>;
  show: (remoteId: number | null) => void;
  setAddOpen: (open: boolean) => void;

  /* These reject when the backend refuses, and then change nothing here. */

  orderRemotes: (remoteIds: readonly number[]) => Promise<void>;
  setRemoteAlias: (remoteId: number, alias: string | null) => Promise<void>;
  /** Changes these switches and no other. */
  setAgentAccess: (remoteId: number, patch: Partial<RemoteAgentAccess>) => Promise<void>;
  setProjectFavorite: (remoteId: number, projectId: string, favorite: boolean) => Promise<void>;
  /** `null` goes back to the detected name. */
  setProjectName: (remoteId: number, projectId: string, name: string | null) => Promise<void>;
  forgetProject: (remoteId: number, projectId: string) => Promise<void>;

  /* Actions on the server. Each is in `pending` until the server has been read again. */

  startRemoteProject: (
    remoteId: number,
    projectId: string,
    options?: { profileId?: string | null; port?: number | null; restart?: boolean },
  ) => Promise<ActionOutcome>;
  controlRemote: (remoteId: number, target: ControlTarget, action: ControlAction) => Promise<ActionOutcome>;
  /** Stops waiting for what goes on with `target`. */
  cancelRemoteAction: (remoteId: number, target: ControlTarget) => Promise<void>;
}

const UNREAD: RemoteView = { snapshot: null, error: null, asked: false, reading: null };

export const pendingKey = (remoteId: number, { kind, id }: ControlTarget): string => `${remoteId}/${kind}/${id}`;

/** `state` with what was decided about one project of a remote, before the server is read again. */
function withProjects(
  state: RemoteState,
  remoteId: number,
  change: (projects: RemoteProject[]) => RemoteProject[],
): Partial<RemoteState> {
  const view = state.views[remoteId];
  if (!view?.snapshot) return {};
  const snapshot = { ...view.snapshot, projects: change(view.snapshot.projects) };
  return { views: { ...state.views, [remoteId]: { ...view, snapshot } } };
}

const patched =
  (projectId: string, patch: (project: RemoteProject) => Partial<RemoteProject>) =>
  (projects: RemoteProject[]): RemoteProject[] =>
    projects.map((project) => (project.id === projectId ? { ...project, ...patch(project) } : project));

function without(state: RemoteState, remoteId: number): Partial<RemoteState> {
  const { [remoteId]: _removed, ...views } = state.views;
  return {
    remotes: state.remotes?.filter(({ id }) => id !== remoteId) ?? null,
    views,
    shownId: state.shownId === remoteId ? null : state.shownId,
  };
}

/** One after the other: each change of the switches builds on what the one before left. */
let lastAccessChange: Promise<unknown> = Promise.resolve();

export const useRemoteStore = create<RemoteState>()((set, get) => {
  const replace = (remote: Remote) =>
    set(({ remotes }) => ({ remotes: remotes?.map((other) => (other.id === remote.id ? remote : other)) ?? null }));

  /** Keeps `target` pending until the server was read after `run`, whatever the outcome. */
  const act = async (
    remoteId: number,
    target: ControlTarget,
    action: ControlAction,
    run: () => Promise<ActionOutcome>,
  ): Promise<ActionOutcome> => {
    const key = pendingKey(remoteId, target);
    const mark = (phase: PendingAction["phase"]) =>
      set(({ pending }) => ({ pending: { ...pending, [key]: { action, phase } } }));
    mark("waiting");
    try {
      return await run();
    } finally {
      mark("reading");
      void get()
        .reread(remoteId)
        .then(() => set(({ pending: { [key]: _ended, ...pending } }) => ({ pending })));
    }
  };

  return {
    remotes: null,
    listError: null,
    views: {},
    pending: {},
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

    reread: async (remoteId) => {
      await get().views[remoteId]?.reading;
      // It may have been removed in the meantime.
      if (selectRemote(remoteId)(get())) await get().refresh(remoteId);
    },

    add: async (target) => {
      const remote = await addRemote(target);
      set(({ remotes }) => ({ remotes: [...(remotes ?? []).filter(({ id }) => id !== remote.id), remote] }));
      // The backend knows its place among the others.
      void get().load();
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

    orderRemotes: async (remoteIds) => set({ remotes: await orderRemotes(remoteIds) }),
    setRemoteAlias: async (remoteId, alias) => {
      replace(await setRemoteAlias(remoteId, alias));
    },
    setAgentAccess: (remoteId, patch) => {
      const change = lastAccessChange.then(async () => {
        const remote = selectRemote(remoteId)(get());
        if (remote) replace(await setRemoteAgentAccess(remoteId, { ...remote.agentAccess, ...patch }));
      });
      lastAccessChange = change.catch(() => undefined);
      return change;
    },

    setProjectFavorite: async (remoteId, projectId, favorite) => {
      await setRemoteProjectFavorite(remoteId, projectId, favorite);
      set((state) => withProjects(state, remoteId, patched(projectId, () => ({ favorite }))));
      void get().reread(remoteId);
    },
    setProjectName: async (remoteId, projectId, name) => {
      await setRemoteProjectName(remoteId, projectId, name);
      set((state) =>
        withProjects(state, remoteId, patched(projectId, ({ detectedName }) => ({ name: name ?? detectedName }))),
      );
      void get().reread(remoteId);
    },
    forgetProject: async (remoteId, projectId) => {
      await forgetRemoteProject(remoteId, projectId);
      set((state) => withProjects(state, remoteId, (projects) => projects.filter(({ id }) => id !== projectId)));
      void get().reread(remoteId);
    },

    startRemoteProject: (remoteId, projectId, options) =>
      act(remoteId, { kind: "project", id: projectId }, "start", () =>
        startRemoteProject(remoteId, projectId, options),
      ),
    controlRemote: (remoteId, target, action) =>
      act(remoteId, target, action, () => controlRemote(remoteId, target, action)),
    cancelRemoteAction: async (remoteId, target) => {
      const key = pendingKey(remoteId, target);
      const move = (from: PendingAction["phase"], to: PendingAction["phase"]) =>
        set(({ pending }) => {
          const current = pending[key];
          return current?.phase === from ? { pending: { ...pending, [key]: { ...current, phase: to } } } : {};
        });
      move("waiting", "cancelling");
      try {
        await cancelRemoteAction(remoteId, target);
      } catch (failure) {
        move("cancelling", "waiting");
        throw failure;
      }
    },
  };
});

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
