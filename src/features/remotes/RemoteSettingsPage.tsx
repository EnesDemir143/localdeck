import { ArrowDown, ArrowUp, Trash2 } from "lucide-react";
import { useId, useState, type FormEvent } from "react";
import { Link } from "react-router";
import { ConfirmDialog, CopyButton, Mono, PageHeader } from "@/components/shared";
import { ActionButton } from "@/components/shared/action-button";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { SettingRow, SettingsSection } from "@/features/settings/settings-layout";
import { runAction } from "@/lib/actions";
import { useRemoteStore } from "@/stores/remote-store";
import { selectSettings, useRuntimeStore } from "@/stores/runtime-store";
import type { AgentAccess, Remote, RemoteAgentAccess } from "@/types";
import { moveRemote } from "./remote-actions";
import { remoteName } from "./remote-model";
import { useRemote } from "./RemoteLayout";
import { RemoveRemoteDialog } from "./remove-remote-dialog";

function NameRow({ remote }: { remote: Remote }) {
  const id = useId();
  const setAlias = useRemoteStore((state) => state.setRemoteAlias);
  const [text, setText] = useState(remote.alias ?? "");
  const [busy, setBusy] = useState(false);
  const alias = text.trim() || null;
  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (busy || alias === remote.alias) return;
    setBusy(true);
    await runAction("Rename remote", () => setAlias(remote.id, alias), {
      success: alias === null ? `Using the name ${remote.name}` : `Renamed to ${alias}`,
    });
    setBusy(false);
  };
  return (
    <SettingRow
      label="Name"
      htmlFor={id}
      description="Only in LocalDeck. Leave it blank to use the server's own name."
      control={
        <form onSubmit={(event) => void save(event)} className="flex items-center gap-2">
          <Input
            id={id}
            value={text}
            placeholder={remote.name}
            autoComplete="off"
            spellCheck={false}
            className="h-7 w-44"
            onChange={(event) => setText(event.target.value)}
          />
          <Button type="submit" variant="outline" size="sm" disabled={busy || alias === remote.alias}>
            Save
          </Button>
        </form>
      }
    />
  );
}

function OrderRow({ remote }: { remote: Remote }) {
  const remotes = useRemoteStore((state) => state.remotes) ?? [];
  const place = remotes.findIndex(({ id }) => id === remote.id);
  return (
    <SettingRow
      label="Place in the device list"
      description={`${place + 1} of ${remotes.length}`}
      control={
        <>
          <ActionButton
            label="Move up"
            icon={ArrowUp}
            disabled={place === 0}
            disabledReason="It is the first one"
            onClick={() => void moveRemote(remote.id, -1)}
          />
          <ActionButton
            label="Move down"
            icon={ArrowDown}
            disabled={place === remotes.length - 1}
            disabledReason="It is the last one"
            onClick={() => void moveRemote(remote.id, 1)}
          />
        </>
      }
    />
  );
}

const SWITCHES: ReadonlyArray<{
  of: keyof RemoteAgentAccess;
  label: string;
  meaning: (name: string) => string;
}> = [
  {
    of: "readLogs",
    label: "Read logs",
    meaning: () => "Of projects, services and containers. Secrets can appear in the log of any program.",
  },
  { of: "control", label: "Start, stop and restart", meaning: () => "Projects, services and containers. Never by force." },
  { of: "forwardPorts", label: "SSH port forwarding", meaning: (name) => `Opens a port of ${name} on this device only.` },
  {
    of: "privateTunnels",
    label: "Private tunnels",
    meaning: (name) => `Tailscale Serve, and named tunnels that are set up on ${name}.`,
  },
  {
    of: "publicTunnels",
    label: "Public exposure",
    meaning: () => "Tailscale Funnel and quick tunnels. Anyone on the internet can open those.",
  },
];

const LEVEL: Record<AgentAccess, string> = {
  off: "It is Off now, so no agent can connect.",
  read: "It is on Read now, so agents can look at this server but do nothing here.",
  control: "It is on Control now.",
};

/** What agents may do on this server, on top of what Settings allow them everywhere. */
function AgentPermissions({ remote }: { remote: Remote }) {
  const id = useId();
  const level = useRuntimeStore((state) => selectSettings(state)?.agentAccess ?? "off");
  const setAgentAccess = useRemoteStore((state) => state.setAgentAccess);
  const [asking, setAsking] = useState(false);
  const name = remoteName(remote);

  const change = async (of: keyof RemoteAgentAccess, label: string, on: boolean) => {
    await runAction(`Change "${label}"`, () => setAgentAccess(remote.id, { [of]: on }), {
      success: `${label}: ${on ? "on" : "off"}`,
    });
  };
  const turnOnPublic = () => change("publicTunnels", "Public exposure", true);

  return (
    <SettingsSection title="Agent permissions">
      <p className="text-xs leading-relaxed text-muted-foreground">
        What coding agents may do on {name} through MCP. They also need{" "}
        <Link to="/settings" className="text-foreground underline underline-offset-2">
          Settings › Agent access
        </Link>{" "}
        on Control. {LEVEL[level]}
      </p>
      {SWITCHES.map(({ of, label, meaning }) => (
        <SettingRow
          key={of}
          label={label}
          htmlFor={`${id}-${of}`}
          description={<span id={`${id}-${of}-meaning`}>{meaning(name)}</span>}
          control={
            <Switch
              id={`${id}-${of}`}
              aria-describedby={`${id}-${of}-meaning`}
              checked={remote.agentAccess[of]}
              onCheckedChange={(on) => (of === "publicTunnels" && on ? setAsking(true) : void change(of, label, on))}
            />
          }
        />
      ))}
      <ConfirmDialog
        open={asking}
        onOpenChange={setAsking}
        title={`Let agents publish ports of ${name}?`}
        description="Agents can then put a port of this server on the internet, for anyone to open, without asking you again. You can turn this off at any time."
        confirmLabel="Allow"
        onConfirm={turnOnPublic}
      />
    </SettingsSection>
  );
}

/** `/remotes/:remoteId/settings`: what LocalDeck keeps about a server. Works while it can't be reached. */
export function RemoteSettingsPage() {
  const remote = useRemote();
  const [removing, setRemoving] = useState(false);
  const name = remoteName(remote);
  return (
    <div className="flex flex-col gap-6">
      <PageHeader title="Remote settings" count={`for ${name}`} />
      <SettingsSection title="Server">
        <NameRow remote={remote} />
        <SettingRow
          label="Address"
          description="What LocalDeck calls ssh with. To change it, add the server again."
          control={
            <span className="flex min-w-0 items-center gap-1">
              <Mono className="min-w-0 break-all select-text">{remote.target}</Mono>
              <CopyButton value={remote.target} label="Copy address" />
            </span>
          }
        />
        <OrderRow remote={remote} />
        <SettingRow
          label="Remove from LocalDeck"
          description="Nothing changes on the server itself."
          control={
            <Button variant="outline" size="sm" onClick={() => setRemoving(true)}>
              <Trash2 aria-hidden /> Remove…
            </Button>
          }
        />
      </SettingsSection>
      <AgentPermissions remote={remote} />
      <RemoveRemoteDialog remote={removing ? remote : null} onClose={() => setRemoving(false)} />
    </div>
  );
}
