import { Share2 } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";

/** Puts the keyboard on the chosen way to share. False when none is chosen. */
export function focusChosen(container: HTMLElement | null): boolean {
  const chosen = container?.querySelector<HTMLElement>("input[type=radio]:checked");
  chosen?.focus();
  return chosen != null;
}

export interface ShareDialogControls {
  busy: boolean;
  onBusyChange: (busy: boolean) => void;
  close: () => void;
}

/** The `Share…` button of a port and the dialog behind it, which is also the confirmation. */
export function ShareDialogFrame({
  port,
  children,
}: {
  port: number;
  children: (controls: ShareDialogControls) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  return (
    // Stays open while a share starts, so a failure has a place to show.
    <Dialog open={open} onOpenChange={(next) => !busy && setOpen(next)}>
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
        {children({ busy, onBusyChange: setBusy, close: () => setOpen(false) })}
      </DialogContent>
    </Dialog>
  );
}
