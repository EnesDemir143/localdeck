import { useEffect, useId, useMemo, useRef, useState, type FormEvent } from "react";
import { useNavigate } from "react-router";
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
import { describeError, toErrorPayload } from "@/lib/errors";
import { listRemoteCandidates } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { useRemoteStore } from "@/stores/remote-store";
import type { ErrorPayload, RemoteCandidate } from "@/types";
import { FixCommand } from "./fix-command";
import { remotePath } from "./remote-model";

/** From here on a list is easier to search than to read. */
const LONG_LIST = 8;

const rank = ({ online }: RemoteCandidate): number => (online === true ? 0 : online === null ? 1 : 2);

/** `root@100.64.0.7`, as far as the target doesn't say it already. */
function addressOf({ target, hostName, user }: RemoteCandidate): string | null {
  const address = user === null ? hostName : `${user}@${hostName}`;
  return address === target || hostName === target ? null : address;
}

function CandidateRow({
  candidate,
  busy,
  onChoose,
}: {
  candidate: RemoteCandidate;
  busy: boolean;
  onChoose: (target: string) => void;
}) {
  const { target, online, added } = candidate;
  const address = addressOf(candidate);
  const note = added ? "Added" : online === null ? null : online ? "Online" : "Offline";
  return (
    <li>
      {/* Not `disabled` while connecting: that would take the keyboard focus away. */}
      <button
        type="button"
        disabled={added}
        aria-disabled={added || busy}
        className={cn(
          "flex min-h-8 w-full items-center gap-2 rounded-md px-2 py-1 text-left outline-none focus-visible:ring-1 focus-visible:ring-ring/50",
          added || busy ? "opacity-60" : "hover:bg-accent",
        )}
        onClick={() => onChoose(target)}
      >
        <span className="shrink-0 truncate font-medium">{target}</span>{" "}
        {address && <span className="min-w-0 truncate text-xs text-muted-foreground">{address}</span>}{" "}
        {note && (
          <span className={cn("ml-auto shrink-0 text-xs", note === "Online" ? "text-success" : "text-muted-foreground")}>
            {note}
          </span>
        )}
      </button>
    </li>
  );
}

/** Hosts from the user's SSH config; the field below works without them. */
function Candidates({ busy, onChoose }: { busy: boolean; onChoose: (target: string) => void }) {
  const [candidates, setCandidates] = useState<readonly RemoteCandidate[] | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);
  const [filter, setFilter] = useState("");
  useEffect(() => {
    let closed = false;
    listRemoteCandidates().then(
      (list) => !closed && setCandidates([...list].sort((a, b) => rank(a) - rank(b))),
      (failure: unknown) => !closed && setError(toErrorPayload(failure)),
    );
    return () => {
      closed = true;
    };
  }, []);
  const shown = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    return candidates?.filter(({ target, hostName, user }) =>
      `${target} ${user ?? ""}@${hostName}`.toLowerCase().includes(needle),
    );
  }, [candidates, filter]);

  if (error) {
    return <p className="text-xs text-muted-foreground">Couldn't read the hosts of your SSH config: {error.message}</p>;
  }
  if (!candidates || !shown) {
    return (
      <p role="status" className="text-xs text-muted-foreground">
        Looking for hosts in your SSH config…
      </p>
    );
  }
  if (candidates.length === 0) {
    return <p className="text-xs text-muted-foreground">There are no hosts in your SSH config. Enter a server below.</p>;
  }
  return (
    <div className="grid min-w-0 gap-1.5">
      {candidates.length > LONG_LIST && (
        <Input
          type="search"
          aria-label="Filter hosts"
          placeholder="Filter hosts"
          autoComplete="off"
          spellCheck={false}
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
        />
      )}
      {shown.length === 0 ? (
        <p role="status" className="px-2 py-1.5 text-muted-foreground">
          No matching hosts
        </p>
      ) : (
        <ul aria-label="Hosts in your SSH config" className="max-h-56 overflow-y-auto rounded-xl bg-muted p-1.5">
          {shown.map((candidate) => (
            <CandidateRow key={candidate.target} candidate={candidate} busy={busy} onChoose={onChoose} />
          ))}
        </ul>
      )}
    </div>
  );
}

function AddRemoteForm({ onClose }: { onClose: () => void }) {
  const fieldId = useId();
  const navigate = useNavigate();
  const add = useRemoteStore((state) => state.add);
  const [text, setText] = useState("");
  const [connecting, setConnecting] = useState<string | null>(null);
  const [error, setError] = useState<ErrorPayload | null>(null);
  /** Cancelled: the remote may still be added, but nobody waits for it here. */
  const closed = useRef(false);
  useEffect(() => {
    closed.current = false;
    return () => {
      closed.current = true;
    };
  }, []);

  const typed = text.trim();
  const busy = connecting !== null;
  const connect = async (target: string) => {
    if (busy || target === "") return;
    setConnecting(target);
    setError(null);
    try {
      const remote = await add(target);
      if (closed.current) return;
      onClose();
      void navigate(remotePath(remote.id));
    } catch (failure) {
      setError(toErrorPayload(failure));
      setConnecting(null);
    }
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    void connect(typed);
  };

  return (
    <form onSubmit={submit} className="grid min-w-0 gap-4">
      <Candidates busy={busy} onChoose={(target) => void connect(target)} />
      <div className="grid gap-1.5">
        <Label htmlFor={fieldId}>Server</Label>
        <Input
          id={fieldId}
          value={text}
          readOnly={busy}
          placeholder="user@host"
          autoComplete="off"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
          className="font-mono"
          onChange={(event) => setText(event.target.value)}
        />
      </div>
      {error && (
        <div className="space-y-1.5">
          <div role="alert">
            <p className="font-medium text-destructive">{describeError(error).title}</p>
            <p>{error.message}</p>
          </div>
          <FixCommand error={error} />
        </div>
      )}
      <p role="status" className="text-xs text-muted-foreground empty:hidden">
        {busy && `Connecting to ${connecting}. This can take a few seconds.`}
      </p>
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onClose}>
          Cancel
        </Button>
        <Button
          type="submit"
          disabled={typed === "" && !busy}
          aria-disabled={busy}
          className="aria-disabled:opacity-50"
        >
          {busy ? "Connecting…" : "Connect"}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** What opened the dialog, an item of a menu or of the palette, is gone by now. */
function focusSwitcher(event: Event) {
  event.preventDefault();
  document.querySelector<HTMLElement>("[data-device-switcher]")?.focus();
}

/** Opened from the switcher and the palette. Connects once; a server that can't be read is not added. */
export function AddRemoteDialog() {
  const open = useRemoteStore((state) => state.addOpen);
  const setOpen = useRemoteStore((state) => state.setAddOpen);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent className="max-h-[calc(100vh-2rem)] overflow-y-auto" onCloseAutoFocus={focusSwitcher}>
        <DialogHeader>
          <DialogTitle>Add remote</DialogTitle>
          <DialogDescription>
            A Linux server you reach with ssh. LocalDeck uses your own keys, only reads, and installs nothing there.
          </DialogDescription>
        </DialogHeader>
        <AddRemoteForm onClose={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}
