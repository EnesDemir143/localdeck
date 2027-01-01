import { PanelLeft } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Outlet, useLocation, useMatch, useNavigate } from "react-router";
import { CommandPalette } from "@/features/command-palette/CommandPalette";
import { AddRemoteDialog } from "@/features/remotes/add-remote-dialog";
import { DeviceWatcher } from "@/features/remotes/use-device";
import { ErrorState } from "@/components/shared/error-state";
import { LimitedAccessBanner } from "@/components/shared/limited-access-banner";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { useRuntimeStore } from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";
import { useRetryBootstrap } from "./bootstrap";
import { Sidebar } from "./sidebar";
import { useShortcuts } from "./use-shortcuts";

/** A window the global shortcut had to create first has `?palette` in its address. */
function usePaletteRequest() {
  const { pathname, search } = useLocation();
  const navigate = useNavigate();
  const setPaletteOpen = useUiStore((state) => state.setPaletteOpen);
  useEffect(() => {
    if (!new URLSearchParams(search).has("palette")) return;
    setPaletteOpen(true);
    void navigate(pathname, { replace: true });
  }, [pathname, search, navigate, setPaletteOpen]);
}

/** Every page scrolls inside the same `<main>`: start each one at the top, not at the previous page's offset. */
function useScrollReset() {
  const { pathname } = useLocation();
  const scroller = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = 0;
  }, [pathname]);
  return scroller;
}

function LoadingSkeleton() {
  return (
    <div role="status" aria-label="Loading projects" className="space-y-5">
      <Skeleton className="h-7 w-64" />
      <div className="space-y-3">
        {Array.from({ length: 4 }, (_, index) => (
          <Skeleton key={index} className="h-11 w-full" />
        ))}
      </div>
    </div>
  );
}

/** Below the minimum window width, show one pane at a time. Navigation closes the list. */
function SidebarToggle() {
  const [open, setOpen] = useState(false);
  return (
    <Button
      className="peer m-1 self-start min-[720px]:hidden"
      variant="ghost"
      size="sm"
      aria-expanded={open}
      onClick={() => setOpen(!open)}
    >
      <PanelLeft aria-hidden /> {open ? "Back to page" : "Navigation"}
    </Button>
  );
}

/** App frame: the glass sidebar, and the routed page (or the loading / fatal-error state) beside it. */
export function Shell() {
  useShortcuts();
  usePaletteRequest();
  const scroller = useScrollReset();
  const status = useRuntimeStore((state) => state.status);
  const error = useRuntimeStore((state) => state.error);
  const retry = useRetryBootstrap();
  const onRemote = useMatch("/remotes/*") !== null;
  const { key } = useLocation();

  return (
    <div className="flex h-full min-h-0 max-[720px]:flex-col">
      <SidebarToggle key={key} />
      <Sidebar />
      <div className="flex min-h-0 min-w-0 flex-1 flex-col bg-content max-[720px]:peer-aria-expanded:hidden">
        {/* Only a handle to move the window by; pages scroll below it. */}
        <div data-tauri-drag-region className="h-6 shrink-0 max-[720px]:hidden" />
        <main ref={scroller} className="min-h-0 flex-1 overflow-y-auto">
          <div className="mx-auto flex w-full max-w-4xl flex-col gap-4 px-7 pb-10 max-[720px]:px-3">
            {status === "loading" && <LoadingSkeleton />}
            {status === "error" && error && <ErrorState error={error} onRetry={retry} retryLabel="Retry" />}
            {status === "ready" && (
              <>
                {/* It is about this machine. */}
                {!onRemote && <LimitedAccessBanner />}
                <Outlet />
              </>
            )}
          </div>
        </main>
      </div>
      <CommandPalette />
      <AddRemoteDialog />
      <DeviceWatcher />
    </div>
  );
}
