import { CopyButton, Mono } from "@/components/shared";
import type { Limit } from "./service-model";

/** What the account may not do, with the command that changes it where there is one. Shown, never run. */
export function Limits({ label, limits, where }: { label: string; limits: readonly Limit[]; where: string }) {
  if (limits.length === 0) return null;
  return (
    <ul aria-label={label} className="space-y-1.5 text-xs text-muted-foreground">
      {limits.map(({ title, reason, fixCommand }) => (
        <li key={`${title}:${fixCommand}:${reason}`}>
          <p>
            {title !== null && <span className="font-medium text-foreground">{title}: </span>}
            {reason}
            {fixCommand !== null && ` To change this, run on ${where}:`}
          </p>
          {fixCommand !== null && (
            <p className="flex items-center gap-1">
              <Mono className="min-w-0 break-all text-foreground select-text">{fixCommand}</Mono>
              <CopyButton value={fixCommand} label="Copy command" />
            </p>
          )}
        </li>
      ))}
    </ul>
  );
}
