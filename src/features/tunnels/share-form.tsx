import { useRef, useState, type FormEvent } from "react";
import { Mono } from "@/components/shared/mono";
import { Button } from "@/components/ui/button";
import { DialogFooter } from "@/components/ui/dialog";
import { thisDevice } from "@/features/remotes/remote-model";
import { usePlatform } from "@/hooks/use-platform";
import type { ErrorPayload, TunnelProvider } from "@/types";
import { ShareDomainOptions, type DomainOptions } from "./share-domain-options";
import { consequenceOf, isReady, parseEmails, reachOf, type ShareGroup, type ShareTools } from "./share-options";
import { ShareProblem, useAttempt } from "./share-problem";
import { ShareProviderList } from "./share-provider-list";
import { HostHeaderOption, ShareQuickOptions, type QuickOptions } from "./share-quick-options";

export interface ShareChoice {
  provider: TunnelProvider;
  /** Empty means public. */
  allowedEmails: string[];
  localHostHeader: boolean;
  /** For an own domain only. */
  domain: { address: string; protected: boolean } | null;
}

/** Choose how to share a port, and confirm it. Where the port is, and what sharing means, is for `onShare`. */
export function ShareForm({
  groups,
  tools,
  suggested,
  checksHost = false,
  knownAddresses = [],
  server = null,
  loadError = null,
  busy,
  onBusyChange,
  onCancel,
  onShare,
  signal,
}: {
  groups: readonly ShareGroup[];
  tools: ShareTools | null;
  /** The way to start with; `null` until it is known. */
  suggested: TunnelProvider | null;
  /** The dev server answers only to host names it knows. */
  checksHost?: boolean;
  knownAddresses?: readonly string[];
  /** The remote the port is on; `null` for this machine. */
  server?: string | null;
  /** Why the tools couldn't be looked at. */
  loadError?: ErrorPayload | null;
  /** The share is being started. */
  busy: boolean;
  onBusyChange: (busy: boolean) => void;
  onCancel: () => void;
  /** Aborted when waiting stops; the task decides what may still finish. */
  signal: AbortSignal;
  /** Rejects with what to show here. */
  onShare: (choice: ShareChoice, signal: AbortSignal) => Promise<void>;
}) {
  const platform = usePlatform();
  const [provider, setProvider] = useState<TunnelProvider | null>(null);
  const [quick, setQuick] = useState<QuickOptions>({ inviteOnly: false, emails: "", localHostHeader: checksHost });
  const [domain, setDomain] = useState<DomainOptions>({ address: "", allowedOnly: true });
  /** The chosen way lacks its emails or its address. */
  const [incomplete, setIncomplete] = useState(false);
  const { error, attempt, clearError } = useAttempt(onBusyChange, signal);
  const emailsRef = useRef<HTMLTextAreaElement>(null);
  const addressRef = useRef<HTMLInputElement>(null);

  // Chosen once and then left alone: a tool that comes or goes must not change who gets in.
  if (provider === null && suggested !== null) setProvider(suggested);

  const isQuick = provider === "cloudflareQuick";
  const isDomain = provider === "cloudflareNamed";
  const group = groups.find(({ ways }) => ways.some((way) => way.provider === provider));
  const note = group?.ways.find((way) => way.provider === provider)?.note;
  const audience = { inviteOnly: quick.inviteOnly, allowedOnly: domain.allowedOnly };
  const device = thisDevice(platform).replace("This", "this");
  const consequence = provider && consequenceOf(reachOf(provider, audience), device);
  const ready = provider !== null && group?.blocked === undefined && isReady(provider, tools);
  /** There is something left to do before anything is shared. */
  const continues = isDomain && domain.allowedOnly;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!provider || !ready || busy) return;
    const allowedEmails = isQuick && quick.inviteOnly ? parseEmails(quick.emails) : [];
    // An empty list means public, which is not what was asked for.
    if (isQuick && quick.inviteOnly && allowedEmails.length === 0) {
      setIncomplete(true);
      emailsRef.current?.focus();
      return;
    }
    const address = domain.address.trim();
    if (isDomain && address === "") {
      setIncomplete(true);
      addressRef.current?.focus();
      return;
    }
    await attempt((waitSignal) =>
      onShare(
        {
          provider,
          allowedEmails,
          localHostHeader: (isQuick || isDomain) && quick.localHostHeader,
          domain: isDomain ? { address, protected: domain.allowedOnly } : null,
        },
        waitSignal,
      ),
    );
  };

  const problem = error ?? loadError;
  let action = consequence?.action ?? "Share";
  if (continues) action = "Continue";
  if (busy) action = continues ? "Preparing…" : "Starting…";
  return (
    <form onSubmit={(event) => void submit(event)} className="grid gap-4">
      <ShareProviderList
        groups={groups}
        tools={tools}
        server={server}
        selected={provider}
        audience={audience}
        onSelect={(next) => {
          setProvider(next);
          setIncomplete(false);
          clearError();
        }}
      />

      {isQuick && (
        <ShareQuickOptions
          options={quick}
          version={tools?.cloudflared.version ?? null}
          emailsMissing={incomplete}
          emailsRef={emailsRef}
          onChange={(change) => {
            setQuick((current) => ({ ...current, ...change }));
            setIncomplete(false);
          }}
        />
      )}
      {isDomain && (
        <>
          <ShareDomainOptions
            options={domain}
            known={knownAddresses}
            addressMissing={incomplete}
            addressRef={addressRef}
            onChange={(change) => {
              setDomain((current) => ({ ...current, ...change }));
              setIncomplete(false);
            }}
          />
          <HostHeaderOption
            checked={quick.localHostHeader}
            onChange={(localHostHeader) => setQuick((current) => ({ ...current, localHostHeader }))}
          />
        </>
      )}
      {(provider === "tailscaleServe" || provider === "tailscaleFunnel") && checksHost && (
        <p className="text-xs text-muted-foreground">
          If the dev server refuses the address, add <Mono>.ts.net</Mono> to its allowed hosts.
        </p>
      )}

      <div aria-live="polite" className="space-y-1 empty:hidden">
        {consequence && <p>{consequence.text}</p>}
        {note && <p className="text-xs text-muted-foreground">{note}</p>}
        {busy && (
          <p className="text-xs text-muted-foreground">
            You can stop waiting now. What was already sent may still finish.
          </p>
        )}
      </div>

      {problem && <ShareProblem error={problem} server={server} />}

      <DialogFooter>
        <Button type="button" variant="outline" onClick={onCancel}>
          Cancel
        </Button>
        <Button type="submit" disabled={!ready || busy}>
          {action}
        </Button>
      </DialogFooter>
    </form>
  );
}
