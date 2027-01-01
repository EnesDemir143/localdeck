import { Search, X } from "lucide-react";
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group";

/** The search field of a page. ⌘F goes here. */
export function SearchField({
  label,
  placeholder,
  value,
  onChange,
}: {
  label: string;
  placeholder: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <InputGroup className="h-7 max-w-72">
      <InputGroupAddon>
        <Search aria-hidden className="size-3.5" />
      </InputGroupAddon>
      <InputGroupInput
        type="search"
        className="[&::-webkit-search-cancel-button]:hidden"
        aria-label={label}
        placeholder={placeholder}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
      {value !== "" && (
        <InputGroupAddon align="inline-end">
          <button
            type="button"
            aria-label="Clear search"
            className="rounded p-0.5 text-muted-foreground hover:text-foreground"
            onClick={() => onChange("")}
          >
            <X className="size-3.5" />
          </button>
        </InputGroupAddon>
      )}
    </InputGroup>
  );
}
