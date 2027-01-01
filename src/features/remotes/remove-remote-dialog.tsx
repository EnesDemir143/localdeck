import { useRef } from "react";
import { ConfirmDialog } from "@/components/shared";
import { runAction } from "@/lib/actions";
import { useRemoteStore } from "@/stores/remote-store";
import type { Remote } from "@/types";
import { remoteName } from "./remote-model";

/** Asks before LocalDeck forgets a server. Open while there is a `remote`. */
export function RemoveRemoteDialog({ remote, onClose }: { remote: Remote | null; onClose: () => void }) {
  const remove = useRemoteStore((state) => state.remove);
  // Keeps the question as it is while the dialog fades out.
  const last = useRef(remote);
  if (remote) last.current = remote;
  const name = last.current ? remoteName(last.current) : "remote";
  return (
    <ConfirmDialog
      open={remote !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={`Remove ${name}?`}
      description="LocalDeck forgets this server, and what you set for it and its projects. Nothing changes on the server itself, and you can add it again."
      confirmLabel="Remove"
      onConfirm={async () => {
        if (!remote) return;
        await runAction(`Remove ${name}`, () => remove(remote.id), { success: `${name} removed from LocalDeck` });
      }}
    />
  );
}
