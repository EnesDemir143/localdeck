import { Search, X } from "lucide-react";
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group";

/** The search field, where the keyboard starts, and how many rows are listed. */
export function TrayHeader({
  query,
  onQueryChange,
  count,
}: {
  query: string;
  onQueryChange: (query: string) => void;
  count: number;
}) {
  return (
    <header className="flex items-center gap-2 border-b p-2">
      <InputGroup className="h-7.5">
        <InputGroupAddon>
          <Search aria-hidden className="size-3.5" />
        </InputGroupAddon>
        <InputGroupInput
          type="text"
          data-tray-item
          autoFocus
          value={query}
          placeholder="Search"
          aria-label="Search projects, ports and tunnels"
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => onQueryChange(event.target.value)}
        />
        {query !== "" && (
          <InputGroupAddon align="inline-end">
            <InputGroupButton
              size="icon-xs"
              aria-label="Clear search"
              title="Clear search"
              onClick={() => onQueryChange("")}
            >
              <X />
            </InputGroupButton>
          </InputGroupAddon>
        )}
      </InputGroup>
      <span
        role="status"
        className="min-w-6 shrink-0 rounded-full bg-secondary px-1.5 py-0.5 text-center text-xs text-muted-foreground tabular-nums"
      >
        {count}
        <span className="sr-only"> listed</span>
      </span>
    </header>
  );
}
