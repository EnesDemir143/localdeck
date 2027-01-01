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
import { reportShareFailure, reportStoppedFailure } from "./share-failure";
import { ShareForm, type ShareChoice } from "./share-form";
import { checksHostNames, lastShare, LOCAL_GROUPS, preselect } from "./share-options";
import { ownAddresses } from "./tunnel-model";

function PortShare({ port, busy, onBusyChange, close, cancel, signal }: { port: PortInfo } & ShareDialogControls) {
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

  const title = `Couldn't share :${port.port}`;
  const showTunnels = () => void navigate("/tunnels");
  const refreshResult = () => {
    void refreshTunnels(false).catch(() => undefined);
  };
  const reportStopped = (failure: unknown) => {
    refreshResult();
    reportStoppedFailure(failure, `Share :${port.port}`);
  };

  const started = (provider: TunnelProvider, tunnelId: string) => {
    lastShare.provider = provider;
    reportShareFailure(tunnelId, title, showTunnels);
    close();
  };

  const settled = (provider: TunnelProvider, tunnelId: string, waitSignal: AbortSignal) => {
    if (!waitSignal.aborted) return started(provider, tunnelId);
    lastShare.provider = provider;
    reportShareFailure(tunnelId, title, showTunnels);
    refreshResult();
  };

  const shareDomain = async (
    hostName: string,
    isProtected: boolean,
    localHostHeader: boolean,
    waitSignal: AbortSignal,
  ) => {
    try {
      const tunnelId = await shareOnDomain({ portId: port.id, hostName, protected: isProtected, localHostHeader });
      settled("cloudflareNamed", tunnelId, waitSignal);
    } catch (failure) {
      if (!waitSignal.aborted) throw failure;
      reportStopped(failure);
    }
  };

  const share = async (
    { provider, allowedEmails, localHostHeader, domain }: ShareChoice,
    waitSignal: AbortSignal,
  ) => {
    if (domain === null) {
      try {
        const tunnelId = await sharePort({ portId: port.id, provider, allowedEmails, localHostHeader });
        settled(provider, tunnelId, waitSignal);
      } catch (failure) {
        if (!waitSignal.aborted) throw failure;
        reportStopped(failure);
      }
      return;
    }
    let check: DomainCheck;
    try {
      check = await prepareDomain(domain.address);
    } catch (failure) {
      if (!waitSignal.aborted) throw failure;
      reportStopped(failure);
      return;
    }
    if (waitSignal.aborted) {
      refreshResult();
      return;
    }
    if (domain.protected && !check.protected) setReserved({ check, localHostHeader });
    else await shareDomain(check.hostName, domain.protected, localHostHeader, waitSignal);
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
          onCancel={cancel}
          signal={signal}
          onShare={share}
        />
      </div>
      {reserved && (
        <DomainProtection
          firstCheck={reserved.check}
          busy={busy}
          onBusyChange={onBusyChange}
          signal={signal}
          onBack={() => {
            flushSync(() => setReserved(null));
            focusChosen(form.current);
          }}
          onShare={(waitSignal) => shareDomain(reserved.check.hostName, true, reserved.localHostHeader, waitSignal)}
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
