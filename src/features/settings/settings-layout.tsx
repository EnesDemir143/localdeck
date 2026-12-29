import { useId, type ReactNode } from "react";
import { SectionHeader } from "@/components/shared";
import { Label } from "@/components/ui/label";

/** A titled group; every direct child is one row. */
export function SettingsSection({ title, children }: { title: string; children: ReactNode }) {
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className="space-y-2">
      <SectionHeader id={headingId} title={title} />
      <div className="panel *:px-3.5 *:py-3">{children}</div>
    </section>
  );
}

/** Label + helper text on the left, control on the right; wraps when space is tight. */
export function SettingRow({
  label,
  description,
  htmlFor,
  control,
}: {
  label: string;
  description?: ReactNode;
  /** `id` of the control, so the label names it and clicking the label focuses it. */
  htmlFor?: string;
  control: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
      <div className="min-w-0 flex-1 basis-60">
        <Label htmlFor={htmlFor} className="leading-snug">
          {label}
        </Label>
        {description && (
          <p className="mt-0.5 text-xs leading-snug text-muted-foreground">{description}</p>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-2">{control}</div>
    </div>
  );
}
