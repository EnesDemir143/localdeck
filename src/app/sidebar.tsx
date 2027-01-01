import {
  Boxes,
  History,
  Plug,
  Search,
  Settings,
  ShieldAlert,
  SlidersHorizontal,
  Waypoints,
  X,
  type LucideIcon,
} from "lucide-react";
import { Fragment, type ComponentType, type KeyboardEvent } from "react";
import { Link, useLocation } from "react-router";
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from "@/components/ui/input-group";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { DeviceSwitcher } from "@/features/remotes/device-switcher";
import { remotePath } from "@/features/remotes/remote-model";
import { useDeviceId } from "@/features/remotes/use-device";
import { isListedHere, isLive } from "@/features/tunnels/tunnel-model";
import { useTunnelsOf } from "@/features/tunnels/use-tunnels";
import { UpdateChip } from "@/features/updates/update-chip";
import { usePlatform } from "@/hooks/use-platform";
import { shortcutLabel } from "@/lib/platform";
import { getLimitedAccessReasons } from "@/lib/scanner";
import { cn } from "@/lib/utils";
import { selectRemoteAddresses, useRemoteStore } from "@/stores/remote-store";
import { selectTunnels, useRuntimeStore } from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";
import { ITEM, ON_ACCENT } from "./sidebar-item";
import { SidebarProjects } from "./sidebar-projects";
import { SidebarRemote } from "./sidebar-remote";

/** Nothing when there are none. */
function Count({ count, of }: { count: number; of: string }) {
  if (count === 0) return null;
  return (
    <span className={cn("ml-auto text-xs text-muted-foreground tabular-nums", ON_ACCENT)}>
      {count}
      <span className="sr-only"> {of}</span>
    </span>
  );
}

/** How many of the tunnels on this machine's page are up right now. */
const LiveTunnels = () => (
  <Count
    count={useRuntimeStore((state) => selectTunnels(state).filter((t) => isListedHere(t) && isLive(t)).length)}
    of="running"
  />
);

/** The remote's tunnels that are up, and the published addresses that are known to lead somewhere. */
function WorkingAddresses() {
  const remoteId = useDeviceId();
  const live = useTunnelsOf(remoteId).filter(isLive).length;
  const published = useRemoteStore((state) =>
    remoteId === null ? 0 : selectRemoteAddresses(remoteId)(state).filter(({ listening }) => listening).length,
  );
  return <Count count={live + published} of="working" />;
}

interface Place {
  to: string;
  label: string;
  icon: LucideIcon;
  Note?: ComponentType;
}

/** Only Linux has systemd. */
const LOCAL_SERVICES: Place = { to: "/services", label: "Services", icon: Boxes };

const PLACES: readonly Place[] = [
  { to: "/ports", label: "Ports", icon: Plug },
  { to: "/tunnels", label: "Tunnels", icon: Waypoints, Note: LiveTunnels },
  { to: "/activity", label: "Activity", icon: History },
  { to: "/settings", label: "Settings", icon: Settings },
];

/** The remote's own pages, and LocalDeck's settings. */
const remotePlaces = (remoteId: number): readonly Place[] => [
  { to: remotePath(remoteId, "/services"), label: "Services", icon: Boxes },
  { to: remotePath(remoteId, "/ports"), label: "Ports", icon: Plug },
  { to: remotePath(remoteId, "/tunnels"), label: "Tunnels", icon: Waypoints, Note: WorkingAddresses },
  { to: remotePath(remoteId, "/activity"), label: "Activity", icon: History },
  { to: remotePath(remoteId, "/settings"), label: "Remote settings", icon: SlidersHorizontal },
  { to: "/settings", label: "Settings", icon: Settings },
];

/**
 * ↑/↓ open the row above or below, as in a macOS sidebar. From the search field ↓ opens the first
 * match, and so does Enter; ↑ on the first row leads back to the field.
 */
function walk(event: KeyboardEvent<HTMLElement>): void {
  const field = event.currentTarget.querySelector("input");
  const rows = [...event.currentTarget.querySelectorAll("a")];
  const at = rows.findIndex((row) => row === event.target);
  const inField = event.target === field;
  if (at === -1 && !inField) return;

  let next: number;
  if (event.key === "ArrowDown" || (event.key === "Enter" && inField && field?.value !== "")) next = at + 1;
  else if (event.key === "ArrowUp" && !inField) next = at - 1;
  else return;
  event.preventDefault();
  if (next === -1) field?.focus();
  rows[next]?.focus();
  rows[next]?.click();
}

/** Narrows the list by name, path, port or stack; Escape clears it. ⌘K searches everything. */
function SidebarSearch() {
  const platform = usePlatform();
  const query = useUiStore((state) => state.searchQuery);
  const setQuery = useUiStore((state) => state.setSearchQuery);
  const setPaletteOpen = useUiStore((state) => state.setPaletteOpen);
  return (
    <InputGroup className="h-7.5">
      <InputGroupAddon>
        <Search aria-hidden className="size-3.5" />
      </InputGroupAddon>
      <InputGroupInput
        type="text"
        value={query}
        placeholder="Search"
        aria-label="Search projects"
        autoComplete="off"
        spellCheck={false}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape" && query !== "") {
            event.preventDefault();
            setQuery("");
          }
        }}
      />
      <InputGroupAddon align="inline-end">
        {query === "" ? (
          <InputGroupButton
            aria-label="Search projects, ports and actions"
            title="Search projects, ports and actions"
            onClick={() => setPaletteOpen(true)}
          >
            <kbd className="font-sans text-xs font-normal">{shortcutLabel(platform, "K")}</kbd>
          </InputGroupButton>
        ) : (
          <InputGroupButton size="icon-xs" aria-label="Clear search" title="Clear search" onClick={() => setQuery("")}>
            <X />
          </InputGroupButton>
        )}
      </InputGroupAddon>
    </InputGroup>
  );
}

/** Only there while the OS keeps something from LocalDeck; Settings explains what. */
function LimitedAccess() {
  const scanner = useRuntimeStore((state) => state.snapshot?.scanner);
  const reasons = scanner ? getLimitedAccessReasons(scanner) : [];
  if (reasons.length === 0) return null;
  return (
    <li>
      <Tooltip>
        <TooltipTrigger asChild>
          <Link to="/settings" draggable={false} className={cn(ITEM, "text-warning")}>
            <ShieldAlert aria-hidden className="mx-0.5 size-4 shrink-0" />
            Limited access
          </Link>
        </TooltipTrigger>
        <TooltipContent side="right" className="flex-col items-start gap-0.5">
          {reasons.map((reason) => (
            <span key={reason.id}>
              <span className="font-medium">{reason.title}.</span> {reason.detail}
            </span>
          ))}
        </TooltipContent>
      </Tooltip>
    </li>
  );
}

/**
 * The device, every project at hand on it, and the few places that are not a project. The window's glass shows here.
 * The empty strip on top moves the window and, on macOS, holds its traffic lights
 * (`trafficLightPosition` in `tauri.macos.conf.json`).
 */
export function Sidebar() {
  const { pathname } = useLocation();
  const deviceId = useDeviceId();
  const ready = useRuntimeStore((state) => state.status === "ready");
  const local = usePlatform() === "linux" ? [LOCAL_SERVICES, ...PLACES] : PLACES;
  return (
    <nav
      aria-label="Primary"
      className="flex w-60 shrink-0 flex-col border-r select-none max-[720px]:hidden max-[720px]:min-h-0 max-[720px]:w-full max-[720px]:flex-1 max-[720px]:peer-aria-expanded:flex"
      onKeyDown={walk}
      // WebKit doesn't focus a link that is clicked, and the arrow keys go on from the focused row.
      onClick={(event) => (event.target as Element).closest("a")?.focus({ focusVisible: false })}
    >
      <div data-tauri-drag-region className="h-3 shrink-0 in-data-[platform=macos]:h-12" />
      <div className="space-y-1.5 px-2.5 pb-3">
        <DeviceSwitcher deviceId={deviceId} />
        <SidebarSearch />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-2.5">
        {deviceId !== null ? <SidebarRemote key={deviceId} remoteId={deviceId} /> : ready && <SidebarProjects />}
      </div>
      <ul className="space-y-px border-t px-2.5 py-2">
        {deviceId === null && <LimitedAccess />}
        {(deviceId === null ? local : remotePlaces(deviceId)).map(({ to, label, icon: Icon, Note }) => (
          <Fragment key={to}>
            {to === "/settings" && <UpdateChip className={ITEM} />}
            <li>
              <Link to={to} draggable={false} aria-current={pathname === to ? "page" : undefined} className={ITEM}>
                <Icon aria-hidden className={cn("mx-0.5 size-4 shrink-0 text-muted-foreground", ON_ACCENT)} />
                {label}
                {Note && " "}
                {Note && <Note />}
              </Link>
            </li>
          </Fragment>
        ))}
      </ul>
    </nav>
  );
}
