import { RefreshCw, TriangleAlert } from "lucide-react";
import { useCallback, useMemo, useRef, useState } from "react";
import { Navigate } from "react-router";
import { ErrorState, PageHeader } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { usePlatform } from "@/hooks/use-platform";
import { usePolling } from "@/hooks/use-polling";
import { runAction } from "@/lib/actions";
import { toErrorPayload } from "@/lib/errors";
import { structuralShare } from "@/lib/structural-share";
import {
  cancelLocalServiceAction,
  controlLocalService,
  getLocalServices,
  readLocalServiceLog,
} from "@/lib/tauri";
import type { PendingAction } from "@/stores/remote-store";
import type { ControlTarget, ErrorPayload, LocalServices } from "@/types";
import { announceOutcome } from "./announce";
import type { ServiceActions } from "./service-list";
import { VERB } from "./service-model";
import { containerEntry, ServicesView, unitEntry } from "./services-view";

const REFRESH_MS = 10_000;

const keyOf = ({ kind, id }: ControlTarget): string => `${kind}/${id}`;

/** The services of this machine while the page is open, and what the user does with them. */
function useLocalServices() {
  const [services, setServices] = useState<LocalServices | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);
  const [asked, setAsked] = useState(true);
  const [pending, setPending] = useState<Readonly<Record<string, PendingAction>>>({});
  const latest = useRef(0);

  const look = useCallback(async () => {
    const mine = ++latest.current;
    try {
      const answer = await getLocalServices();
      // A later look knows more.
      if (mine !== latest.current) return;
      setServices((before) => structuralShare(before, answer));
      setError(null);
    } catch (failure) {
      if (mine !== latest.current) return;
      setError(toErrorPayload(failure));
    }
    setAsked(false);
  }, []);
  usePolling(look, REFRESH_MS);

  const actions = useMemo<ServiceActions>(() => {
    const move = (target: ControlTarget, from: PendingAction["phase"], phase: PendingAction["phase"]) =>
      setPending((all) => {
        const current = all[keyOf(target)];
        return current?.phase === from ? { ...all, [keyOf(target)]: { ...current, phase } } : all;
      });
    return {
      where: "this computer",
      control: (target, name, action) =>
        void (async () => {
          const key = keyOf(target);
          setPending((all) => ({ ...all, [key]: { action, phase: "waiting" } }));
          await announceOutcome(`${VERB[action]} ${name}`, () => controlLocalService(target, action));
          setPending((all) => ({ ...all, [key]: { action, phase: "reading" } }));
          await look();
          setPending(({ [key]: _ended, ...others }) => others);
        })(),
      cancel: (target, name) =>
        void (async () => {
          move(target, "waiting", "cancelling");
          const done = await runAction(
            `Stop waiting for ${name}`,
            () => cancelLocalServiceAction(target).then(() => true),
            { success: false },
          );
          if (!done) move(target, "cancelling", "waiting");
        })(),
      readLog: readLocalServiceLog,
    };
  }, [look]);

  const refresh = () => {
    setAsked(true);
    void look();
  };
  return { services, error, asked, pending, actions, refresh };
}

/** `/services`: systemd services and containers of this machine. There are none on macOS. */
export function LocalServicesPage() {
  return usePlatform() === "linux" ? <Services /> : <Navigate to="/" replace />;
}

function Services() {
  const { services, error, asked, pending, actions, refresh } = useLocalServices();
  const entries = useMemo(
    () =>
      services === null
        ? []
        : [
            ...services.units.map((unit) => unitEntry(unit)),
            ...services.containers.map((container) => containerEntry(container)),
          ],
    [services],
  );

  if (services === null) {
    return (
      <section className="flex flex-col gap-4">
        <PageHeader title="Services" />
        {error && !asked ? (
          <ErrorState error={error} onRetry={refresh} retryLabel="Retry" />
        ) : (
          <p role="status" className="py-10 text-center text-muted-foreground">
            Looking for services…
          </p>
        )}
      </section>
    );
  }
  return (
    <>
      {error && (
        <p role="alert" className="flex items-start gap-1.5 text-xs text-muted-foreground">
          <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0 text-warning" />
          Couldn't refresh, so this may be out of date: {error.message}
        </p>
      )}
      <ServicesView
        entries={entries}
        capabilities={services.capabilities}
        pendingOf={(target) => pending[keyOf(target)]}
        actions={actions}
        refresh={
          <Button type="button" variant="outline" size="sm" disabled={asked} onClick={refresh}>
            <RefreshCw aria-hidden />
            {asked ? "Refreshing…" : "Refresh"}
          </Button>
        }
      />
      {services.notes.length > 0 && (
        <ul aria-label="What could not be read" className="space-y-0.5 text-xs text-muted-foreground">
          {services.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      )}
    </>
  );
}
