import { useEffect, useRef, useState, type FormEvent } from "react";
import { useNavigate } from "react-router";
import { Mono } from "@/components/shared/mono";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { DialogFooter } from "@/components/ui/dialog";
import { describeError, toErrorPayload } from "@/lib/errors";
import { refreshTunnels, sharePort } from "@/lib/tauri";
import { selectProjectById, selectTunnelOverview, useRuntimeStore } from "@/stores/runtime-store";
import type { ErrorPayload, PortInfo } from "@/types";
import { reportShareFailure } from "./share-failure";
import {
  checksHostNames,
  CONSEQUENCE,
  lastShare,
  parseEmails,
  preselect,
  reachOf,
  toolOf,
  type ShareProvider,
} from "./share-options";
import { ShareProviderList } from "./share-provider-list";
import { ShareQuickOptions, type QuickOptions } from "./share-quick-options";

export function ShareForm({
  port,
  busy,
  onBusyChange,
  onClose,
}: {
  port: PortInfo;
  /** The share is being started. */
  busy: boolean;
  onBusyChange: (busy: boolean) => void;
  onClose: () => void;
}) {
  const navigate = useNavigate();
  const overview = useRuntimeStore(selectTunnelOverview);
  const project = useRuntimeStore(selectProjectById(port.projectId));
  const checksHost = project !== undefined && checksHostNames(project.stack);

  const [provider, setProvider] = useState<ShareProvider | null>(null);
  const [quick, setQuick] = useState<QuickOptions>({ inviteOnly: false, emails: "", localHostHeader: checksHost });
  const [emailsMissing, setEmailsMissing] = useState(false);
  const [error, setError] = useState<ErrorPayload | null>(null);
  const emailsRef = useRef<HTMLTextAreaElement>(null);

  // Chosen once and then left alone: a tool that comes or goes must not change who gets in.
  const suggested = provider === null ? preselect(overview) : null;
  if (suggested) setProvider(suggested);

  useEffect(() => {
    refreshTunnels(false).catch((failure: unknown) => setError(toErrorPayload(failure)));
  }, []);

  const reach = provider && reachOf(provider, quick.inviteOnly);
  const ready = provider !== null && overview?.[toolOf(provider)].state === "ready";

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!provider || !ready || busy) return;
    const isQuick = provider === "cloudflareQuick";
    const allowedEmails = isQuick && quick.inviteOnly ? parseEmails(quick.emails) : [];
    // An empty list means public, which is not what was asked for.
    if (isQuick && quick.inviteOnly && allowedEmails.length === 0) {
      setEmailsMissing(true);
      emailsRef.current?.focus();
      return;
    }

    onBusyChange(true);
    setError(null);
    try {
      const tunnelId = await sharePort({
        portId: port.id,
        provider,
        allowedEmails,
        localHostHeader: isQuick && quick.localHostHeader,
      });
      lastShare.provider = provider;
      reportShareFailure(tunnelId, port.port, () => void navigate("/tunnels"));
      onClose();
    } catch (failure) {
      setError(toErrorPayload(failure));
    } finally {
      onBusyChange(false);
    }
  };

  const problem = error && describeError(error);
  return (
    <form onSubmit={(event) => void submit(event)} className="grid gap-4">
      <ShareProviderList
        overview={overview}
        selected={provider}
        inviteOnly={quick.inviteOnly}
        onSelect={(next) => {
          setProvider(next);
          setError(null);
        }}
      />

      {provider === "cloudflareQuick" && (
        <ShareQuickOptions
          options={quick}
          version={overview?.cloudflared.version ?? null}
          emailsMissing={emailsMissing}
          emailsRef={emailsRef}
          onChange={(change) => {
            setQuick((current) => ({ ...current, ...change }));
            setEmailsMissing(false);
          }}
        />
      )}
      {provider !== null && provider !== "cloudflareQuick" && checksHost && (
        <p className="text-xs text-muted-foreground">
          If the dev server refuses the address, add <Mono>.ts.net</Mono> to its allowed hosts.
        </p>
      )}

      <p aria-live="polite" className="empty:hidden">
        {reach && CONSEQUENCE[reach].text}
      </p>

      {problem && (
        <Alert variant="destructive">
          <AlertTitle>{problem.title}</AlertTitle>
          <AlertDescription>{problem.message}</AlertDescription>
        </Alert>
      )}

      <DialogFooter>
        <Button type="button" variant="outline" disabled={busy} onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" disabled={!ready || busy}>
          {busy ? "Starting…" : reach ? CONSEQUENCE[reach].action : "Share"}
        </Button>
      </DialogFooter>
    </form>
  );
}
