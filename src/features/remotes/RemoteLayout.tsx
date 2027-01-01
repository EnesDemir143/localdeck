import { ServerOff, TriangleAlert } from "lucide-react";
import { Link, Navigate, Outlet, useOutletContext, useParams } from "react-router";
import { EmptyState, ErrorState, PageHeader } from "@/components/shared";
import { useNow } from "@/features/project-detail/use-now";
import { formatListCount, formatRelative } from "@/lib/format";
import { selectRemote, useRemoteStore } from "@/stores/remote-store";
import type { ErrorPayload, Remote, RemoteSnapshot } from "@/types";
import { FixCommand } from "./fix-command";
import { RefreshButton } from "./refresh-button";
import { remotePath, remoteProjectPath } from "./remote-model";

/** What every page of a remote shows: the last facts read from it. */
export interface RemotePageContext {
  remote: Remote;
  snapshot: RemoteSnapshot;
}

export const useRemotePage = (): RemotePageContext => useOutletContext<RemotePageContext>();

const Waiting = ({ children }: { children: string }) => (
  <p role="status" className="py-10 text-center text-muted-foreground">
    {children}
  </p>
);

/** The last look failed, and what is shown is from an earlier one. */
function StaleNotice({ error, checkedAt }: { error: ErrorPayload; checkedAt: number }) {
  const now = useNow(10_000);
  return (
    <div className="flex items-start gap-1.5 text-xs text-muted-foreground">
      <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0 text-warning" />
      <div className="min-w-0 space-y-1">
        <p role="alert">Couldn't refresh, so this may be out of date: {error.message}</p>
        <p>Last read {formatRelative(checkedAt, now)}.</p>
        <FixCommand error={error} />
      </div>
    </div>
  );
}

function FirstFailure({ remote, error }: { remote: Remote; error: ErrorPayload }) {
  const askRefresh = useRemoteStore((state) => state.askRefresh);
  // The command gets its own place, with a button to copy it.
  const { fixCommand: _shownBelow, ...context } = error.context ?? {};
  return (
    <div className="text-center">
      <ErrorState
        error={{ ...error, context }}
        onRetry={() => askRefresh(remote.id)}
        retryLabel="Retry"
        className="pb-4"
      />
      <FixCommand error={error} />
    </div>
  );
}

function RemotePages({ remote }: { remote: Remote }) {
  const snapshot = useRemoteStore((state) => state.views[remote.id]?.snapshot ?? null);
  const error = useRemoteStore((state) => state.views[remote.id]?.error ?? null);
  const asked = useRemoteStore((state) => state.views[remote.id]?.asked ?? false);

  if (!snapshot) {
    return (
      <section className="flex flex-col gap-4">
        <PageHeader title={remote.name} />
        {error && !asked ? (
          <FirstFailure remote={remote} error={error} />
        ) : (
          <Waiting>{`Connecting to ${remote.name}…`}</Waiting>
        )}
      </section>
    );
  }
  return (
    <>
      {error && <StaleNotice error={error} checkedAt={snapshot.checkedAt} />}
      <Outlet context={{ remote, snapshot } satisfies RemotePageContext} />
      {snapshot.notes.length > 0 && (
        <ul aria-label="What could not be read" className="space-y-0.5 text-xs text-muted-foreground">
          {snapshot.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      )}
    </>
  );
}

/** `/remotes/:remoteId/…`: waits for the first facts, and leads back to this machine when there is no such remote. */
export function RemoteLayout() {
  const { remoteId = "" } = useParams<{ remoteId: string }>();
  const remote = useRemoteStore(selectRemote(Number(remoteId)));
  const loaded = useRemoteStore((state) => state.remotes !== null);
  const listError = useRemoteStore((state) => state.listError);
  const load = useRemoteStore((state) => state.load);

  // The key keeps one server's search and scroll out of the other's page.
  if (remote) return <RemotePages key={remote.id} remote={remote} />;
  if (loaded) return <Navigate to="/" replace />;
  if (listError) return <ErrorState error={listError} onRetry={() => void load()} retryLabel="Retry" />;
  return <Waiting>Loading your remotes…</Waiting>;
}

/** `/remotes/:remoteId` opens the project at the top of the sidebar; without any, it says what was found. */
export function RemoteHome() {
  const { remote, snapshot } = useRemotePage();
  const { projects, ports, addresses } = snapshot;
  if (projects.length > 0) return <Navigate to={remoteProjectPath(remote.id, projects[0].id)} replace />;
  const link = "underline underline-offset-2";
  return (
    <section className="flex flex-col gap-4">
      <PageHeader title={remote.name} actions={<RefreshButton remoteId={remote.id} />} />
      <EmptyState
        icon={ServerOff}
        title="No running projects"
        description={
          <>
            LocalDeck read {remote.name} and found{" "}
            <Link to={remotePath(remote.id, "/ports")} className={link}>
              {formatListCount(ports.length, ports.length, "port")}
            </Link>{" "}
            and{" "}
            <Link to={remotePath(remote.id, "/tunnels")} className={link}>
              {addresses.length === 1 ? "1 published address" : `${addresses.length} published addresses`}
            </Link>
            , but no project that runs there.
          </>
        }
      />
    </section>
  );
}
