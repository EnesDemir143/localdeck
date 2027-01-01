import { Share2 } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { reportStoppedWaiting } from "./share-failure";

/** Puts the keyboard on the chosen way to share. False when none is chosen. */
export function focusChosen(container: HTMLElement | null): boolean {
  const chosen = container?.querySelector<HTMLElement>("input[type=radio]:checked");
  chosen?.focus();
  return chosen != null;
}

export interface ShareDialogControls {
  busy: boolean;
  onBusyChange: (busy: boolean) => void;
  /** Closes the dialog after the share was accepted. */
  close: () => void;
  /** Closes the dialog and stops waiting for a share under way. */
  cancel: () => void;
  /** Aborted when waiting stops; what was already sent may still finish. */
  signal: AbortSignal;
}

/** The `Share…` button of a port and the dialog behind it, which is also the confirmation. */
export function ShareDialogFrame({
  port,
  children,
}: {
  port: number;
  children: (controls: ShareDialogControls) => ReactNode;
}) {
  const [session, setSession] = useState<AbortController | null>(null);
  const [busy, setBusy] = useState(false);

  const close = () => {
    if (!session || session.signal.aborted) return;
    session.abort();
    setBusy(false);
    setSession(null);
  };
  const cancel = () => {
    if (busy && !session?.signal.aborted) reportStoppedWaiting(`Sharing :${port}`);
    close();
  };

  return (
    <Dialog open={session !== null} onOpenChange={(next) => (next ? setSession(new AbortController()) : cancel())}>
      <DialogTrigger asChild>
        <Button type="button" variant="outline" size="sm" aria-label={`Share… :${port}`}>
          <Share2 aria-hidden />
          Share…
        </Button>
      </DialogTrigger>
      <DialogContent
        className="max-h-[calc(100vh-2rem)] overflow-y-auto"
        // Starts on the chosen provider; without one, on the first control as usual.
        onOpenAutoFocus={(event) => focusChosen(event.currentTarget as HTMLElement) && event.preventDefault()}
      >
        {session && children({
          busy,
          onBusyChange: (next) => {
            if (!session.signal.aborted) setBusy(next);
          },
          close,
          cancel,
          signal: session.signal,
        })}
      </DialogContent>
    </Dialog>
  );
}
