import { useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { useNavigate } from "react-router";
import { DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { toErrorPayload } from "@/lib/errors";
import { prepareDomain, refreshTunnels, shareOnDomain, sharePort } from "@/lib/tauri";
import { selectProjectById, selectTunnelOverview, selectTunnels, useRuntimeStore } from "@/stores/runtime-store";
import type { DomainCheck, ErrorPayload, PortInfo, TunnelProvider } from "@/types";
import { DomainProtection } from "./domain-protection";
import { focusChosen, ShareDialogFrame, type ShareDialogControls } from "./share-dialog-frame";
import { reportShareFailure } from "./share-failure";
import { ShareForm, type ShareChoice } from "./share-form";
import { checksHostNames, lastShare, LOCAL_GROUPS, preselect } from "./share-options";
import { ownAddresses } from "./tunnel-model";

function PortShare({ port, busy, onBusyChange, close }: { port: PortInfo } & ShareDialogControls) {
  const navigate = useNavigate();
  const overview = useRuntimeStore(selectTunnelOverview);
  const tunnels = useRuntimeStore(selectTunnels);
  const project = useRuntimeStore(selectProjectById(port.projectId));
  const [loadError, setLoadError] = useState<ErrorPayload | null>(null);
  /** An address that is reserved, but not protected yet. */
  const [reserved, setReserved] = useState<{ check: DomainCheck; localHostHeader: boolean } | null>(null);
  const form = useRef<HTMLDivElement>(null);

  useEffect(() => {
    refreshTunnels(false).catch((failure: unknown) => setLoadError(toErrorPayload(failure)));
  }, []);

  const started = (provider: TunnelProvider, tunnelId: string) => {
    lastShare.provider = provider;
    reportShareFailure(tunnelId, `Couldn't share :${port.port}`, () => void navigate("/tunnels"));
    close();
  };

  const shareDomain = async (hostName: string, isProtected: boolean, localHostHeader: boolean) =>
    started(
      "cloudflareNamed",
      await shareOnDomain({ portId: port.id, hostName, protected: isProtected, localHostHeader }),
    );

  const share = async ({ provider, allowedEmails, localHostHeader, domain }: ShareChoice) => {
    if (domain === null) {
      started(provider, await sharePort({ portId: port.id, provider, allowedEmails, localHostHeader }));
      return;
    }
    const check = await prepareDomain(domain.address);
    if (domain.protected && !check.protected) setReserved({ check, localHostHeader });
    else await shareDomain(check.hostName, domain.protected, localHostHeader);
  };

  return (
    <>
      {/* Only hidden, so that Back finds everything as it was. */}
      <div ref={form} hidden={reserved !== null} className="grid min-w-0 gap-4 [[hidden]]:hidden">
        {reserved === null && (
          <DialogHeader>
            <DialogTitle>Share :{port.port}</DialogTitle>
            <DialogDescription>
              Gives this server an address that works on other devices, until you stop it or quit LocalDeck.
            </DialogDescription>
          </DialogHeader>
        )}
        <ShareForm
          groups={LOCAL_GROUPS}
          tools={overview}
          suggested={preselect(overview)}
          checksHost={project !== undefined && checksHostNames(project.stack)}
          knownAddresses={useMemo(() => ownAddresses(tunnels), [tunnels])}
          loadError={loadError}
          busy={busy}
          onBusyChange={onBusyChange}
          onCancel={close}
          onShare={share}
        />
      </div>
      {reserved && (
        <DomainProtection
          firstCheck={reserved.check}
          busy={busy}
          onBusyChange={onBusyChange}
          onBack={() => {
            flushSync(() => setReserved(null));
            focusChosen(form.current);
          }}
          onShare={() => shareDomain(reserved.check.hostName, true, reserved.localHostHeader)}
        />
      )}
    </>
  );
}

/** Share an HTTP port of this machine. */
export function ShareDialog({ port }: { port: PortInfo }) {
  return (
    <ShareDialogFrame port={port.port}>{(controls) => <PortShare port={port} {...controls} />}</ShareDialogFrame>
  );
}
