import type { ReactNode } from "react";

/** Title of a page that is not a project, how much it lists, and its controls underneath. */
export function PageHeader({
  title,
  count,
  filters,
  actions,
}: {
  title: string;
  /** What the list below holds, in words: "10 ports", "3 of 7 events". */
  count?: string;
  filters?: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <header className="space-y-3">
      <div className="flex items-baseline gap-2.5">
        <h1 className="text-xl font-bold tracking-tight">{title}</h1>
        {count && <span className="text-muted-foreground tabular-nums">{count}</span>}
      </div>
      {(filters || actions) && (
        <div className="flex min-h-7 flex-wrap items-center gap-x-4 gap-y-2">
          {filters}
          {actions && <div className="flex flex-1 basis-60 items-center justify-end gap-2">{actions}</div>}
        </div>
      )}
    </header>
  );
}
