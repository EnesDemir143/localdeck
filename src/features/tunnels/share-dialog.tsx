import { Share2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import type { PortInfo } from "@/types";
import { ShareForm } from "./share-form";

/** Starts on the chosen provider; without one, on the first control as usual. */
function focusChosenProvider(event: Event) {
  const chosen = (event.currentTarget as HTMLElement).querySelector<HTMLElement>("input[type=radio]:checked");
  if (!chosen) return;
  event.preventDefault();
  chosen.focus();
}

/** The `Share…` button of an HTTP port and the dialog behind it, which is also the confirmation. */
export function ShareDialog({ port }: { port: PortInfo }) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  return (
    // Stays open while a share starts, so a failure has a place to show.
    <Dialog open={open} onOpenChange={(next) => !busy && setOpen(next)}>
      <DialogTrigger asChild>
        <Button type="button" variant="outline" size="sm" aria-label={`Share… :${port.port}`}>
          <Share2 aria-hidden />
          Share…
        </Button>
      </DialogTrigger>
      <DialogContent
        className="max-h-[calc(100vh-2rem)] overflow-y-auto"
        onOpenAutoFocus={focusChosenProvider}
      >
        <DialogHeader>
          <DialogTitle>Share :{port.port}</DialogTitle>
          <DialogDescription>
            Gives this server an address that works on other devices, until you stop it or quit LocalDeck.
          </DialogDescription>
        </DialogHeader>
        <ShareForm port={port} busy={busy} onBusyChange={setBusy} onClose={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}
