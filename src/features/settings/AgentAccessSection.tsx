import { useEffect, useState } from "react";
import { CopyButton } from "@/components/shared";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { describeError } from "@/lib/errors";
import { commandLine } from "@/lib/shell-quote";
import { getAgentSetup } from "@/lib/tauri";
import type { AgentAccess, AgentSetup } from "@/types";
import { SettingRow, SettingsSection } from "./settings-layout";

const LEVELS: ReadonlyArray<{ value: AgentAccess; label: string; meaning: string }> = [
  { value: "off", label: "Off", meaning: "No agent can connect." },
  { value: "read", label: "Read", meaning: "Agents can see projects, ports, local logs and saved servers." },
  {
    value: "control",
    label: "Control",
    meaning: "Agents can also start, restart and stop projects, including ones you started elsewhere. On a server, they can read logs or make changes only if you allow it in Remote settings.",
  },
];

/** Something to paste elsewhere, with what it is for. */
function Snippet({ label, text }: { label: string; text: string }) {
  return (
    <div>
      <div className="flex items-center justify-between gap-2">
        <p className="text-xs text-muted-foreground">{label}</p>
        <CopyButton value={text} label={`Copy ${label}`} />
      </div>
      <pre className="font-mono text-xs wrap-anywhere whitespace-pre-wrap select-text">{text}</pre>
    </div>
  );
}

/** How to connect an agent. Asks anew for every `access`, since that opens the socket. */
function Connection({ access }: { access: AgentAccess }) {
  const [setup, setSetup] = useState<AgentSetup | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    getAgentSetup().then(
      (loaded) => {
        if (cancelled) return;
        setSetup(loaded);
        setFailure(loaded.error);
      },
      (error: unknown) => {
        if (!cancelled) setFailure(describeError(error).message);
      },
    );
    return () => {
      cancelled = true;
    };
  }, [access]);

  return (
    <>
      {failure !== null && (
        <p role="alert" className="text-xs wrap-anywhere text-destructive">
          Agents can't connect: {failure}
        </p>
      )}
      {setup && (
        <>
          <Snippet
            label="Command for Claude Code"
            text={commandLine("claude", ["mcp", "add", "localdeck", "--", setup.program, ...setup.args])}
          />
          <Snippet
            label="JSON for other clients"
            text={JSON.stringify(
              { mcpServers: { localdeck: { command: setup.program, args: setup.args } } },
              null,
              2,
            )}
          />
        </>
      )}
    </>
  );
}

/** What coding agents may do through MCP, and how to connect one. */
export function AgentAccessSection({
  access,
  onChange,
}: {
  access: AgentAccess;
  onChange: (access: AgentAccess, label: string) => void;
}) {
  return (
    <SettingsSection title="Agent access">
      <SettingRow
        label="What coding agents may do"
        description={LEVELS.map(({ value, label, meaning }) => (
          <span key={value} className="block">
            <span className="font-medium text-foreground">{label}:</span> {meaning}
          </span>
        ))}
        control={
          <ToggleGroup
            type="single"
            size="sm"
            aria-label="Agent access"
            value={access}
            onValueChange={(value) => {
              const level = LEVELS.find((candidate) => candidate.value === value);
              if (level && level.value !== access) onChange(level.value, level.label);
            }}
          >
            {LEVELS.map(({ value, label }) => (
              <ToggleGroupItem key={value} value={value}>
                {label}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        }
      />
      {access !== "off" && <Connection access={access} />}
    </SettingsSection>
  );
}
