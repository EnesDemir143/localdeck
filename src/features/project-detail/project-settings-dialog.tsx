import { RefreshCw } from "lucide-react";
import { useId, useMemo, useState, type FormEvent } from "react";
import { toast } from "sonner";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { describeError, toErrorPayload } from "@/lib/errors";
import { refreshProject, setProjectOverride } from "@/lib/tauri";
import type { ErrorPayload, Project } from "@/types";
import { PrimaryCommandSection } from "./primary-command-section";
import { localCommands } from "./project-commands";
import { useEditors } from "./use-editors";
import { useTerminals } from "./use-terminals";

const DEFAULT_EDITOR = "default";
const DEFAULT_TERMINAL = "default";

const HOST_PORT = /^[\w.-]+(?::\d{1,5})?(?:[/?#]\S*)?$|^\[[0-9a-fA-F:.]+\](?::\d{1,5})?(?:[/?#]\S*)?$/;

/**
 * Loose client-side check of the URL override; the backend is authoritative.
 * Returns a message, or `null` when the value is empty or plausible.
 */
export function looseUrlProblem(value: string): string | null {
  const url = value.trim();
  if (url === "") return null;
  if (/\s/.test(url)) return "A URL can't contain spaces.";
  const separator = url.indexOf("://");
  if (separator >= 0) {
    const scheme = url.slice(0, separator).toLowerCase();
    if (scheme !== "http" && scheme !== "https") return "Use an http:// or https:// URL.";
    return url.length > separator + 3 ? null : "Add a host after the scheme.";
  }
  return HOST_PORT.test(url) ? null : "Enter a URL like http://localhost:3000.";
}

export function InlineError({ error }: { error: ErrorPayload }) {
  const { title, message } = describeError(error);
  return (
    <Alert variant="destructive">
      <AlertTitle>{title}</AlertTitle>
      <AlertDescription>{message}</AlertDescription>
    </Alert>
  );
}

function SettingsForm({
  project,
  onOpenChange,
}: {
  project: Project;
  onOpenChange: (open: boolean) => void;
}) {
  const ids = { name: useId(), url: useId(), editor: useId(), terminal: useId(), restart: useId() };
  const [displayName, setDisplayName] = useState(project.overrides.displayName ?? "");
  const [primaryUrl, setPrimaryUrl] = useState(project.overrides.primaryUrl ?? "");
  const [editor, setEditor] = useState(project.overrides.preferredEditor ?? DEFAULT_EDITOR);
  const [terminal, setTerminal] = useState(project.overrides.preferredTerminal ?? DEFAULT_TERMINAL);
  const [autoRestart, setAutoRestart] = useState(project.overrides.autoRestart);
  const [urlProblem, setUrlProblem] = useState<string | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);
  const [busy, setBusy] = useState<"save" | "refresh" | null>(null);
  const editors = useEditors();
  const terminals = useTerminals();
  const commands = useMemo(() => localCommands(project.id), [project.id]);

  const save = async (event: FormEvent) => {
    event.preventDefault();
    const problem = looseUrlProblem(primaryUrl);
    setUrlProblem(problem);
    if (problem) return;
    setBusy("save");
    setError(null);
    try {
      await setProjectOverride(project.id, {
        displayName: displayName.trim() || null,
        primaryUrl: primaryUrl.trim() || null,
        preferredEditor: editor === DEFAULT_EDITOR ? null : editor,
        preferredTerminal: terminal === DEFAULT_TERMINAL ? null : terminal,
        autoRestart,
      });
      toast.success("Project settings saved");
      onOpenChange(false);
    } catch (failure) {
      setError(toErrorPayload(failure));
    } finally {
      setBusy(null);
    }
  };

  const refresh = async () => {
    setBusy("refresh");
    setError(null);
    try {
      await refreshProject(project.id);
      toast.success(`Refreshed ${project.name}`);
    } catch (failure) {
      setError(toErrorPayload(failure));
    } finally {
      setBusy(null);
    }
  };

  const known = editors.editors?.some((candidate) => candidate.id === editor) ?? false;
  const terminalKnown = terminals.terminals?.some((candidate) => candidate.id === terminal) ?? false;

  return (
    <form onSubmit={(event) => void save(event)} className="grid grid-cols-1 gap-3">
      <div className="grid gap-1.5">
        <Label htmlFor={ids.name}>Display name</Label>
        <Input
          id={ids.name}
          value={displayName}
          placeholder={project.detectedName}
          onChange={(event) => setDisplayName(event.target.value)}
        />
        <p className="text-xs text-muted-foreground">Leave blank to use the detected name.</p>
      </div>

      <div className="grid gap-1.5">
        <Label htmlFor={ids.url}>Primary URL override</Label>
        <Input
          id={ids.url}
          value={primaryUrl}
          placeholder="http://localhost:3000"
          className="font-mono"
          aria-invalid={urlProblem !== null}
          aria-describedby={urlProblem ? `${ids.url}-problem` : undefined}
          onChange={(event) => {
            setPrimaryUrl(event.target.value);
            setUrlProblem(null);
          }}
        />
        {urlProblem ? (
          <p id={`${ids.url}-problem`} className="text-xs text-destructive">
            {urlProblem}
          </p>
        ) : (
          <p className="text-xs text-muted-foreground">Leave blank to let LocalDeck pick the URL.</p>
        )}
      </div>

      <div className="grid gap-1.5">
        <Label htmlFor={ids.editor}>Preferred editor</Label>
        <Select value={editor} onValueChange={setEditor} disabled={editors.loading && editors.editors === null}>
          <SelectTrigger id={ids.editor} className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent position="popper">
            <SelectItem value={DEFAULT_EDITOR}>Use global default</SelectItem>
            {editors.editors?.map((candidate) => (
              <SelectItem key={candidate.id} value={candidate.id}>
                {candidate.name}
                {!candidate.available && <span className="text-muted-foreground"> · not installed</span>}
              </SelectItem>
            ))}
            {editors.editors && editor !== DEFAULT_EDITOR && !known && (
              <SelectItem value={editor}>{editor} · unknown</SelectItem>
            )}
          </SelectContent>
        </Select>
        {editors.error && (
          <p className="text-xs text-destructive">
            Couldn't list editors: {editors.error.message}{" "}
            <button type="button" className="underline" onClick={editors.reload}>
              Retry
            </button>
          </p>
        )}
      </div>

      <div className="grid gap-1.5">
        <Label htmlFor={ids.terminal}>Terminal</Label>
        <Select
          value={terminal}
          onValueChange={setTerminal}
          disabled={terminals.loading && terminals.terminals === null}
        >
          <SelectTrigger id={ids.terminal} className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent position="popper">
            <SelectItem value={DEFAULT_TERMINAL}>Use global default</SelectItem>
            {terminals.terminals?.map((candidate) => (
              <SelectItem key={candidate.id} value={candidate.id}>
                {candidate.name}
                {!candidate.available && <span className="text-muted-foreground"> · not installed</span>}
              </SelectItem>
            ))}
            {terminals.terminals && terminal !== DEFAULT_TERMINAL && !terminalKnown && (
              <SelectItem value={terminal}>{terminal} · unknown</SelectItem>
            )}
          </SelectContent>
        </Select>
        {terminals.error && (
          <p className="text-xs text-destructive">
            Couldn't list terminals: {terminals.error.message}{" "}
            <button type="button" className="underline" onClick={terminals.reload}>
              Retry
            </button>
          </p>
        )}
      </div>

      <div className="flex items-start justify-between gap-3">
        <div className="grid gap-0.5">
          <Label htmlFor={ids.restart}>Auto-restart</Label>
          <p id={`${ids.restart}-help`} className="text-xs text-muted-foreground">
            Restarts commands started from LocalDeck if they crash: up to 5 attempts with increasing delay.
          </p>
        </div>
        <Switch
          id={ids.restart}
          checked={autoRestart}
          onCheckedChange={setAutoRestart}
          aria-describedby={`${ids.restart}-help`}
        />
      </div>

      <PrimaryCommandSection project={project} commands={commands} onError={setError} />

      {error && <InlineError error={error} />}

      <DialogFooter className="sm:justify-between">
        <Button type="button" variant="ghost" disabled={busy !== null} onClick={() => void refresh()}>
          <RefreshCw aria-hidden className={busy === "refresh" ? "animate-spin" : undefined} />
          Refresh detection
        </Button>
        <div className="flex flex-col-reverse gap-2 sm:flex-row">
          <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button type="submit" disabled={busy !== null}>
            {busy === "save" ? "Saving…" : "Save"}
          </Button>
        </div>
      </DialogFooter>
    </form>
  );
}

/** Per-project overrides (name, URL, editor, terminal, auto-restart) and the start command. */
export function ProjectSettingsDialog({
  project,
  open,
  onOpenChange,
}: {
  project: Project;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[calc(100vh-2rem)] grid-cols-1 overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Project settings</DialogTitle>
          <DialogDescription>
            Overrides for <span className="font-medium wrap-anywhere text-foreground">{project.name}</span>. Saved on this
            machine only.
          </DialogDescription>
        </DialogHeader>
        {open && <SettingsForm project={project} onOpenChange={onOpenChange} />}
      </DialogContent>
    </Dialog>
  );
}
