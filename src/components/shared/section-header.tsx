import type { ReactNode } from "react";

/** Small heading above a list or table, with optional count and trailing actions. */
export function SectionHeader({
  id,
  title,
  count,
  actions,
}: {
  /** `id` of the heading, for `aria-labelledby`. */
  id?: string;
  title: string;
  count?: number;
  actions?: ReactNode;
}) {
  return (
    <div data-slot="section-header" className="flex items-center justify-between gap-3">
      <h2 id={id} className="flex min-w-0 items-baseline gap-1.5 text-sm font-semibold">
        {title}
        {count !== undefined && <span className="font-normal text-muted-foreground tabular-nums">{count}</span>}
      </h2>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </div>
  );
}
