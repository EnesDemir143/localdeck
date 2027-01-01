import { ArrowDown, ArrowUp, ChevronsUpDown, Laptop, Plus, Server, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { usePlatform } from "@/hooks/use-platform";
import { useRemoteStore } from "@/stores/remote-store";
import type { Remote } from "@/types";
import { moveRemote } from "./remote-actions";
import { ambiguousTarget, remoteName, remotePath, thisDevice } from "./remote-model";
import { RemoveRemoteDialog } from "./remove-remote-dialog";

const THIS = "this";

/** Which machine the sidebar is about, and the way to the others. */
export function DeviceSwitcher({ deviceId }: { deviceId: number | null }) {
  const remotes = useRemoteStore((state) => state.remotes);
  const listError = useRemoteStore((state) => state.listError);
  const load = useRemoteStore((state) => state.load);
  const setAddOpen = useRemoteStore((state) => state.setAddOpen);
  const [removing, setRemoving] = useState<Remote | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  // The menu item that opened the question is gone when it closes: the focus goes back to the button.
  useEffect(() => (removing ? () => button.current?.focus() : undefined), [removing]);
  const navigate = useNavigate();
  const here = thisDevice(usePlatform());
  const place = remotes?.findIndex(({ id }) => id === deviceId) ?? -1;
  const current = remotes?.[place];
  const Icon = deviceId === null ? Laptop : Server;

  return (
    <>
      <DropdownMenu
        onOpenChange={(open) => {
          if (open && remotes === null) void load();
        }}
      >
        <DropdownMenuTrigger asChild>
          <Button
            ref={button}
            type="button"
            variant="ghost"
            data-device-switcher
            className="h-7.5 w-full justify-start gap-2 px-2"
            title={current ? `Switch device (${current.target})` : "Switch device"}
          >
            <Icon aria-hidden className="mx-0.5 text-muted-foreground" />
            <span className="min-w-0 flex-1 truncate text-left">
              {deviceId === null ? here : (current ? remoteName(current) : "Remote")}
            </span>
            <ChevronsUpDown aria-hidden className="size-3.5! text-muted-foreground" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent>
          <DropdownMenuRadioGroup
            value={deviceId === null ? THIS : String(deviceId)}
            onValueChange={(value) => void navigate(value === THIS ? "/" : remotePath(Number(value)))}
          >
            <DropdownMenuRadioItem value={THIS}>{here}</DropdownMenuRadioItem>
            {remotes?.map((remote) => {
              const target = ambiguousTarget(remote, remotes);
              return (
                <DropdownMenuRadioItem key={remote.id} value={String(remote.id)}>
                  <span className="min-w-0">
                    <span className="block truncate">{remoteName(remote)}</span>
                    {target && <> </>}
                    {target && <span className="block truncate text-xs text-muted-foreground">{target}</span>}
                  </span>
                </DropdownMenuRadioItem>
              );
            })}
          </DropdownMenuRadioGroup>
          {remotes === null && listError && (
            <DropdownMenuItem disabled>Couldn't load your remotes</DropdownMenuItem>
          )}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={() => setAddOpen(true)}>
            <Plus aria-hidden />
            Add remote…
          </DropdownMenuItem>
          {current && remotes && remotes.length > 1 && (
            <>
              {(
                [
                  { by: -1, label: "Move up", Icon: ArrowUp, last: place === 0 },
                  { by: 1, label: "Move down", Icon: ArrowDown, last: place === remotes.length - 1 },
                ] as const
              ).map(({ by, label, Icon: Arrow, last }) => (
                <DropdownMenuItem
                  key={by}
                  disabled={last}
                  onSelect={(event) => {
                    // Stays open: the list above shows where it went, and it may have to go on.
                    event.preventDefault();
                    void moveRemote(current.id, by);
                  }}
                >
                  <Arrow aria-hidden />
                  <span className="min-w-0 truncate">
                    {label}
                    <span className="sr-only"> {remoteName(current)}</span>
                  </span>
                </DropdownMenuItem>
              ))}
            </>
          )}
          {current && (
            <DropdownMenuItem onSelect={() => setRemoving(current)}>
              <Trash2 aria-hidden />
              <span className="min-w-0 truncate">Remove {remoteName(current)}…</span>
            </DropdownMenuItem>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      <RemoveRemoteDialog remote={removing} onClose={() => setRemoving(null)} />
    </>
  );
}
