import { useId, type RefObject } from "react";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export interface DomainOptions {
  /** As typed. */
  address: string;
  /** Only people allowed in Cloudflare Access; otherwise anyone with the link. */
  allowedOnly: boolean;
}

const AUDIENCES = [
  { allowedOnly: true, label: "Only people allowed in Cloudflare Access" },
  { allowedOnly: false, label: "Anyone with the link" },
];

/** The address on the user's own domain, and who can open it. */
export function ShareDomainOptions({
  options,
  known,
  addressMissing,
  addressRef,
  onChange,
}: {
  options: DomainOptions;
  /** Addresses LocalDeck has set up before. */
  known: readonly string[];
  addressMissing: boolean;
  addressRef: RefObject<HTMLInputElement | null>;
  onChange: (change: Partial<DomainOptions>) => void;
}) {
  const id = useId();
  return (
    <div className="grid gap-3">
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-address`}>Address</Label>
        <Input
          ref={addressRef}
          id={`${id}-address`}
          list={`${id}-known`}
          value={options.address}
          placeholder="shop.example.com"
          autoCapitalize="off"
          autoCorrect="off"
          autoComplete="off"
          spellCheck={false}
          aria-invalid={addressMissing}
          aria-describedby={addressMissing ? `${id}-problem` : undefined}
          onChange={(event) => onChange({ address: event.target.value })}
        />
        <datalist id={`${id}-known`}>
          {known.map((address) => (
            <option key={address} value={address} />
          ))}
        </datalist>
        {addressMissing && (
          <p id={`${id}-problem`} role="alert" className="text-xs text-destructive">
            Enter an address on a domain that is in your Cloudflare account.
          </p>
        )}
      </div>
      <fieldset className="grid min-w-0 gap-1.5">
        <legend className="mb-1.5 font-medium">Who can open it</legend>
        {AUDIENCES.map(({ allowedOnly, label }) => (
          <label key={label} className="flex items-baseline gap-2">
            <input
              type="radio"
              name={`${id}-audience`}
              className="translate-y-0.5 accent-primary"
              checked={options.allowedOnly === allowedOnly}
              onChange={() => onChange({ allowedOnly })}
            />
            {label}
          </label>
        ))}
      </fieldset>
    </div>
  );
}
