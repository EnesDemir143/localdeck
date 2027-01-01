import { useState } from "react";
import { Button } from "@/components/ui/button";
import { ITEM } from "./tray-row";

export interface InlineConfirm {
  /** The question that is open; the panel asks one at a time. */
  asking: string | null;
  ask: (id: string) => void;
  close: () => void;
}

/** A second click in place instead of a dialog, which would not fit a menu. */
export function useInlineConfirm(): InlineConfirm {
  const [asking, setAsking] = useState<string | null>(null);
  const close = () => {
    // The focused button is about to go: back to its row, or else to the first item, the search field.
    const row = document.activeElement?.closest("li")?.querySelector<HTMLElement>(ITEM);
    (row ?? document.querySelector<HTMLElement>(ITEM))?.focus();
    setAsking(null);
  };
  return { asking, ask: setAsking, close };
}

/** The answers to a question. Cancel has the focus and the outer edge, so a double click or a held key is safe. */
export function ConfirmButtons({
  question,
  action,
  onConfirm,
  onClose,
}: {
  question: string;
  action: string;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <div role="group" aria-label={question} className="relative z-10 flex shrink-0 gap-1">
      <Button
        type="button"
        variant="outline"
        size="xs"
        onClick={() => {
          onClose();
          onConfirm();
        }}
      >
        {action}
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="xs"
        autoFocus
        // Not only `focus-visible`: a shortcut can have led here, and Enter means this button.
        className="focus:border-ring"
        onClick={onClose}
      >
        Cancel
      </Button>
    </div>
  );
}
