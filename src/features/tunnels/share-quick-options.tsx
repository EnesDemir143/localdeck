import { useId, type RefObject } from "react";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { INVITES_SINCE, supportsInvites } from "./share-options";

export interface QuickOptions {
  inviteOnly: boolean;
  /** As typed. */
  emails: string;
  localHostHeader: boolean;
}

/** Cloudflare can send the local host name instead of the public one; Tailscale can't. */
export function HostHeaderOption({ checked, onChange }: { checked: boolean; onChange: (checked: boolean) => void }) {
  const id = useId();
  return (
    <div className="grid gap-0.5">
      <label className="flex items-baseline gap-2">
        <input
          type="checkbox"
          className="translate-y-0.5 accent-primary"
          checked={checked}
          aria-describedby={id}
          onChange={(event) => onChange(event.target.checked)}
        />
        Use localhost as the host name
      </label>
      <p id={id} className="pl-5.5 text-xs text-muted-foreground">
        Dev servers such as Vite refuse requests for a host name they don't know.
      </p>
    </div>
  );
}

/** What only a Quick Tunnel can do: let in invited people, and send the local host name. */
export function ShareQuickOptions({
  options,
  version,
  emailsMissing,
  emailsRef,
  onChange,
}: {
  options: QuickOptions;
  /** Of the installed cloudflared. */
  version: string | null;
  emailsMissing: boolean;
  emailsRef: RefObject<HTMLTextAreaElement | null>;
  onChange: (change: Partial<QuickOptions>) => void;
}) {
  const id = useId();
  const canInvite = supportsInvites(version);
  return (
    <div className="grid gap-3">
      <div className="grid gap-1.5">
        <label className="flex items-baseline gap-2 has-disabled:opacity-60">
          <input
            type="checkbox"
            className="translate-y-0.5 accent-primary"
            checked={options.inviteOnly}
            // Stays usable when already on, so it can be switched off.
            disabled={!canInvite && !options.inviteOnly}
            aria-describedby={canInvite ? undefined : `${id}-version`}
            onChange={(event) => onChange({ inviteOnly: event.target.checked })}
          />
          Only invited emails
        </label>
        {!canInvite && (
          <p id={`${id}-version`} className="pl-5.5 text-xs text-muted-foreground">
            Needs cloudflared {INVITES_SINCE} or newer. Version {version} is installed.
          </p>
        )}
        {options.inviteOnly && (
          <div className="grid gap-1.5 pl-5.5">
            <Label htmlFor={`${id}-emails`}>Email addresses</Label>
            <Textarea
              ref={emailsRef}
              id={`${id}-emails`}
              value={options.emails}
              placeholder="ada@example.com, grace@example.com"
              autoCapitalize="off"
              autoCorrect="off"
              spellCheck={false}
              aria-invalid={emailsMissing}
              aria-describedby={`${id}-emails-help${emailsMissing ? ` ${id}-emails-problem` : ""}`}
              onChange={(event) => onChange({ emails: event.target.value })}
            />
            {emailsMissing && (
              <p id={`${id}-emails-problem`} role="alert" className="text-xs text-destructive">
                Enter at least one email address.
              </p>
            )}
            <p id={`${id}-emails-help`} className="text-xs text-muted-foreground">
              Separate them with commas or new lines. Visitors confirm a one-time code sent to their address.
            </p>
          </div>
        )}
      </div>

      <HostHeaderOption
        checked={options.localHostHeader}
        onChange={(localHostHeader) => onChange({ localHostHeader })}
      />
    </div>
  );
}
