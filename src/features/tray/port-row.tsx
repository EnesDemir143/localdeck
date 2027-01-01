import { CircleStop, ExternalLink } from "lucide-react";
// Not from the index: it would bring the main window's dialogs and menus into this small page.
import { CopyButton } from "@/components/shared/copy-button";
import { formatEndpoint, type PortRow as Port } from "@/features/ports/port-model";
import { formatPort } from "@/lib/format";
import { openPortUrl, showMainPage, showMainWindow, terminateProcess } from "@/lib/tauri";
import { ConfirmButtons, type InlineConfirm } from "./inline-confirm";
import { ownerLabel, portAddress, soleOwner } from "./tray-model";
import { QuickAction, TrayRow } from "./tray-row";
import type { TrayActions } from "./use-tray-actions";

/**
 * One listening port: number, process and `note`. With `confirm` it can also be terminated, as long
 * as it is certain which process that is. Opens its project, or else the Ports page.
 */
export function PortRow({
  row: { port, project },
  note,
  actions,
  confirm,
  className,
}: {
  row: Port;
  note?: string;
  actions: TrayActions;
  confirm?: InlineConfirm;
  className?: string;
}) {
  const label = formatPort(port.port);
  const key = `port:${port.id}`;
  const owner = soleOwner(port);
  const ownerName = ownerLabel(port);
  const target = confirm && owner ? { confirm, owner } : null;
  // The question is about this process: another one on the same port has to be asked about again.
  const question = `terminate:${port.id}:${owner?.pid}:${owner?.startedAt}`;

  return (
    <TrayRow
      className={className}
      title={[
        port.addresses.map((address) => formatEndpoint(address, port.port)).join(", "),
        ...port.processes.map((process) => `${process.name ?? "unnamed process"} (pid ${process.pid})`),
      ].join("\n")}
      busy={actions.busy.get(key)}
      note={note && <span className="truncate text-xs text-muted-foreground">{note}</span>}
      question={
        target?.confirm.asking === question && (
          <ConfirmButtons
            question={`Terminate ${ownerName} on ${label}?`}
            action="Terminate"
            onClose={target.confirm.close}
            onConfirm={() =>
              void actions.start({
                key,
                name: label,
                label: "Terminating…",
                run: () => terminateProcess(target.owner.pid, target.owner.startedAt),
              })
            }
          />
        )
      }
      actions={
        <>
          {port.url !== null && (
            <QuickAction
              label={`Open ${label}`}
              icon={ExternalLink}
              onClick={() =>
                void actions.open({ key, name: label, label: "Opening…", run: () => openPortUrl(port.id) })
              }
            />
          )}
          <CopyButton value={portAddress(port)} label={`Copy address of ${label}`} className="text-foreground" />
          {target && (
            <QuickAction
              label={`Terminate ${ownerName} on ${label}`}
              icon={CircleStop}
              onClick={() => target.confirm.ask(question)}
            />
          )}
        </>
      }
      onOpen={() => void (project ? showMainWindow(project.id) : showMainPage("ports"))}
    >
      <span className="inline-block min-w-13 tabular-nums">{label}</span>{" "}
      <span className="font-normal text-muted-foreground">{ownerName}</span>
    </TrayRow>
  );
}
