import { Keyboard, X } from "lucide-react";
import { useRef, useState, type KeyboardEvent } from "react";
import { Button } from "@/components/ui/button";
import { eventToAccelerator, formatAccelerator, shortcutProblem } from "@/lib/shortcut";
import type { Platform } from "@/types";

/**
 * Click to record a shortcut. While recording, the next key combination that can be one is
 * reported through `onCapture` (as a Tauri accelerator); Esc or leaving the field cancels.
 * The value shown always comes from `value`, so a rejected save reverts it.
 */
export function ShortcutField({
  id,
  value,
  platform,
  invalid,
  describedBy,
  onProblem,
  onCapture,
  onClear,
}: {
  id: string;
  value: string | null;
  platform: Platform;
  invalid: boolean;
  describedBy?: string;
  /** Why the keys just pressed are no shortcut, or `null` once that is settled. */
  onProblem: (problem: string | null) => void;
  onCapture: (accelerator: string) => void;
  onClear: () => void;
}) {
  const [recording, setRecording] = useState(false);
  const field = useRef<HTMLButtonElement>(null);

  const cancel = () => {
    if (!recording) return;
    setRecording(false);
    onProblem(null);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (!recording) return;
    // Nothing typed while recording may reach the page (⌘K would toggle the palette).
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return cancel();
    const accelerator = eventToAccelerator(event.nativeEvent, platform);
    if (accelerator === null) return onProblem(shortcutProblem(event.nativeEvent, platform));
    setRecording(false);
    onCapture(accelerator);
  };

  return (
    <>
      <Button
        ref={field}
        id={id}
        type="button"
        variant="outline"
        size="sm"
        aria-invalid={invalid || undefined}
        aria-describedby={describedBy}
        className="min-w-36 justify-start font-mono"
        onClick={(event) => {
          // WebKit doesn't focus a button that is clicked, and the keys go where the focus is.
          event.currentTarget.focus();
          onProblem(null);
          setRecording(true);
        }}
        onKeyDown={onKeyDown}
        onBlur={cancel}
      >
        <Keyboard aria-hidden />
        {recording ? (
          <span className="font-sans text-muted-foreground">Press a shortcut…</span>
        ) : value ? (
          formatAccelerator(value, platform)
        ) : (
          <span className="font-sans text-muted-foreground">Not set</span>
        )}
      </Button>
      {value && !recording && (
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label="Clear shortcut"
          title="Clear shortcut"
          onClick={() => {
            // This button is about to disappear, and the keyboard would be nowhere.
            field.current?.focus();
            onClear();
          }}
        >
          <X />
        </Button>
      )}
    </>
  );
}
