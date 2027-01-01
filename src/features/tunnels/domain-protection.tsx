import { Circle, CircleCheck, ExternalLink, ShieldAlert, ShieldCheck } from "lucide-react";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { CopyButton } from "@/components/shared/copy-button";
import { Button } from "@/components/ui/button";
import { DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { useNow } from "@/features/project-detail/use-now";
import { runAction } from "@/lib/actions";
import { formatRelative } from "@/lib/format";
import { openAccessSettings } from "@/lib/tauri";
import type { DomainCheck } from "@/types";
import { reportStoppedWaiting } from "./share-failure";
import { ShareProblem, useAttempt } from "./share-problem";
import { useDomainCheck } from "./use-domain-check";

function Step({ title, done, children }: { title: string; done: boolean; children?: ReactNode }) {
  const Icon = done ? CircleCheck : Circle;
  return (
    <li className="flex items-start gap-2 px-2 py-1.5">
      <Icon aria-hidden className={done ? "mt-0.5 size-4 shrink-0 text-success" : "mt-0.5 size-4 shrink-0 text-muted-foreground"} />
      <div className="min-w-0 flex-1 space-y-1">
        <p className="flex items-baseline justify-between gap-x-3">
          <span className="font-medium">{title}</span>
          <span className="shrink-0 text-xs text-muted-foreground">{done ? "Done" : "To do"}</span>
        </p>
        {children}
      </div>
    </li>
  );
}

/** Apart from the sentence above it, so that screen readers don't hear the time change. */
function CheckedAt({ at }: { at: number }) {
  const now = useNow(10_000);
  return <p className="pl-6 text-xs text-muted-foreground">Checked {formatRelative(at, now)}</p>;
}

/** The second step for an own domain: an address is reserved, and waits until Cloudflare Access protects it. */
export function DomainProtection({
  firstCheck,
  busy,
  onBusyChange,
  onBack,
  onShare,
  signal,
}: {
  firstCheck: DomainCheck;
  busy: boolean;
  onBusyChange: (busy: boolean) => void;
  onBack: () => void;
  /** Aborted when waiting stops; the task decides what may still finish. */
  signal: AbortSignal;
  /** Rejects with what to show here. */
  onShare: (signal: AbortSignal) => Promise<void>;
}) {
  const { hostName } = firstCheck;
  const { isProtected, reason, checkedAt, asked, checkNow } = useDomainCheck(firstCheck);
  const { error, attempt, stopWaiting } = useAttempt(onBusyChange, signal);
  const title = useRef<HTMLHeadingElement>(null);
  const statusId = useId();
  // The button that led here is gone, and the title says what this is about.
  useEffect(() => {
    title.current?.focus();
  }, []);

  return (
    <div className="grid min-w-0 gap-4">
      <DialogHeader>
        <DialogTitle ref={title} tabIndex={-1} className="pr-8 leading-snug wrap-anywhere outline-none">
          Protect {hostName}
        </DialogTitle>
        <DialogDescription>
          Nothing is shared yet. LocalDeck connects this server only after Cloudflare asks visitors to sign in.
        </DialogDescription>
      </DialogHeader>

      <ol aria-label="Steps" className="space-y-0.5 rounded-xl bg-muted p-1.5">
        <Step title="Signed in to Cloudflare" done />
        <Step title="Address reserved" done />
        <Step title="Choose who gets in" done={isProtected}>
          <p className="text-xs text-muted-foreground">Add this address to Access and allow their emails.</p>
          <p className="flex items-center gap-1">
            <span className="min-w-0 wrap-anywhere select-text">{hostName}</span>
            <CopyButton value={hostName} label="Copy address" />
          </p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => void runAction("Open Cloudflare", openAccessSettings, { success: false })}
          >
            <ExternalLink aria-hidden />
            Open Cloudflare
          </Button>
        </Step>
        <Step title="Check the protection" done={isProtected}>
          <p className="text-xs text-muted-foreground">
            LocalDeck opens the address without signing in and expects Cloudflare's sign-in page.
          </p>
        </Step>
      </ol>

      <div className="space-y-0.5">
        <div id={statusId} role="status" className="flex items-start gap-2">
          {isProtected ? (
            <ShieldCheck aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
          ) : (
            <ShieldAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
          )}
          <div className="min-w-0">
            <p className="font-medium">{isProtected ? "Protected by Cloudflare Access" : "Not protected yet"}</p>
            {reason !== null && <p className="text-xs wrap-anywhere text-muted-foreground">{reason}</p>}
          </div>
        </div>
        <CheckedAt at={checkedAt} />
      </div>

      {error && <ShareProblem error={error} />}
      {busy && (
        <p className="text-xs text-muted-foreground">
          You can stop waiting now. What was already sent may still finish.
        </p>
      )}

      <DialogFooter>
        <Button
          type="button"
          variant="outline"
          onClick={() => {
            if (busy) {
              stopWaiting();
              reportStoppedWaiting(`Sharing ${hostName}`);
            }
            onBack();
          }}
        >
          Back
        </Button>
        <Button type="button" variant="outline" disabled={busy} onClick={checkNow}>
          {asked ? "Checking…" : "Check again"}
        </Button>
        <Button
          type="button"
          disabled={!isProtected || busy}
          aria-describedby={isProtected ? undefined : statusId}
          onClick={() => void attempt(onShare)}
        >
          {busy ? "Starting…" : "Share with allowed people"}
        </Button>
      </DialogFooter>
    </div>
  );
}
