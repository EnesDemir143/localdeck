/**
 * The only door to the Rust backend: typed wrappers over Tauri `invoke`/`listen`.
 * Command names are the snake_case forms of the function names. Every rejection
 * is normalised into an `ErrorPayload` (see `./errors`).
 */
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { isErrorPayload, toErrorPayload } from "./errors";
import type {
  ActionOutcome,
  ActivityEvent,
  AgentSetup,
  AppSnapshot,
  ComponentKind,
  ControlAction,
  ControlTarget,
  DomainCheck,
  DomainShareRequest,
  EditorInfo,
  ErrorPayload,
  ImportReport,
  LaunchProfileInput,
  LocalServices,
  ProjectOverrides,
  ProjectScripts,
  Remote,
  RemoteActivityEvent,
  RemoteAgentAccess,
  RemoteCandidate,
  RemoteShareRequest,
  RemoteSnapshot,
  ServiceLog,
  Settings,
  ShareRequest,
  StopReport,
  TerminalInfo,
  TunnelLogLine,
  TunnelToolId,
  UpdateStatus,
} from "@/types";

export { describeError, isErrorPayload, toErrorPayload } from "./errors";
export type { UnlistenFn };

export const RUNTIME_UPDATED_EVENT = "runtime://updated";
export const OPEN_PROJECT_EVENT = "ui://open-project";
/** Emitted by the global shortcut: show the window and open the command palette. */
export const OPEN_PALETTE_EVENT = "ui://open-palette";
/** Emitted when a tray quick action fails (payload: `ErrorPayload`). */
export const ACTION_FAILED_EVENT = "ui://action-failed";
/** Emitted when the tray panel opens a page that isn't a project (payload: its route). */
export const OPEN_PAGE_EVENT = "ui://open-page";
/** Emitted whenever something about a new version changes (payload: `UpdateStatus`). */
export const UPDATE_EVENT = "update://changed";

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toErrorPayload(error);
  }
}

/* ── State ─────────────────────────────────────────────────────────────── */

export const getSnapshot = (): Promise<AppSnapshot> => call("get_snapshot");

export const getSettings = (): Promise<Settings> => call("get_settings");

/** Full replace; the backend validates and syncs autostart. */
export const updateSettings = (settings: Settings): Promise<Settings> =>
  call("update_settings", { settings });

/** What connects a coding agent, and whether one can connect now. */
export const getAgentSetup = (): Promise<AgentSetup> => call("get_agent_setup");

export const listEditors = (): Promise<EditorInfo[]> => call("list_editors");

export const listTerminals = (): Promise<TerminalInfo[]> => call("list_terminals");

/* ── Project metadata ──────────────────────────────────────────────────── */

/** Replaces displayName/primaryUrl/preferredEditor; `null`/`""` clears a field. */
export const setProjectOverride = (
  projectId: number,
  overrides: ProjectOverrides,
): Promise<void> => call("set_project_override", { projectId, overrides });

/** `null` resets the component to its detected kind. */
export const setComponentKind = (
  projectId: number,
  componentKey: string,
  kind: ComponentKind | null,
): Promise<void> => call("set_component_kind", { projectId, componentKey, kind });

export const setProjectFavorite = (projectId: number, favorite: boolean): Promise<void> =>
  call("set_project_favorite", { projectId, favorite });

export const ignoreProject = (projectId: number, ignored: boolean): Promise<void> =>
  call("ignore_project", { projectId, ignored });

/** Stopped projects only. */
export const forgetProject = (projectId: number): Promise<void> =>
  call("forget_project", { projectId });

/** Returns the removed count (never touches ignored or favorite projects). */
export const forgetStoppedProjects = (): Promise<number> => call("forget_stopped_projects");

/** Re-runs stack detection. */
export const refreshProject = (projectId: number): Promise<void> =>
  call("refresh_project", { projectId });

export const listProjectScripts = (projectId: number): Promise<ProjectScripts> =>
  call("list_project_scripts", { projectId });

/** The project's own icon as a `data:` URL, or `null` when it has none. */
export const getProjectIcon = (projectId: number): Promise<string | null> =>
  call("get_project_icon", { projectId });

/** Pick a start option (`ProjectScripts.options[].id`, e.g. `pkg:dev`) as the primary command; `null` clears it. */
export const setPrimaryCommand = (projectId: number, option: string | null): Promise<void> =>
  call("set_primary_command", { projectId, option });

/** Replace the project's launch profiles. Commands are re-derived from option ids in Rust. */
export const setLaunchProfiles = (
  projectId: number,
  profiles: LaunchProfileInput[],
): Promise<void> => call("set_launch_profiles", { projectId, profiles });

/** Native folder picker (opened by Rust). Resolves to the project id, or `null` if cancelled. */
export const pickAndAddProject = (): Promise<number | null> => call("pick_and_add_project");

/** Next free loopback TCP port at or after `preferred` (bind-checked, bounded). */
export const suggestFreePort = (preferred: number): Promise<number> =>
  call("suggest_free_port", { preferred });

/* ── Activity and file transfer ────────────────────────────────────────── */

/** Newest first; `projectId` null = all projects; `limit` null = everything retained (≤500). */
export const listActivity = (
  projectId: number | null = null,
  limit: number | null = null,
): Promise<ActivityEvent[]> => call("list_activity", { projectId, limit });

export const clearActivity = (): Promise<void> => call("clear_activity");

/** Native save dialog (Rust). Resolves to the written path, or `null` if cancelled. */
export const exportOverrides = (): Promise<string | null> => call("export_overrides");

/** Native open dialog (Rust). Resolves to the report, or `null` if cancelled. */
export const importOverrides = (): Promise<ImportReport | null> => call("import_overrides");

/* ── Lifecycle ─────────────────────────────────────────────────────────── */

/**
 * `profileId`: a launch profile to start (`null`/omitted = the primary command).
 * `port`: also pass `PORT=<n>` (and `--port <n>` for known dev servers) to the commands.
 */
export const startProject = (
  projectId: number,
  profileId: string | null = null,
  port: number | null = null,
): Promise<void> => call("start_project", { projectId, profileId, port });

export const restartProject = (
  projectId: number,
  profileId: string | null = null,
  port: number | null = null,
): Promise<void> => call("restart_project", { projectId, profileId, port });

/** Graceful only (SIGTERM). */
export const stopProject = (projectId: number): Promise<StopReport> =>
  call("stop_project", { projectId });

/** Explicit SIGKILL. Always confirm with the user first. */
export const forceStopProject = (projectId: number): Promise<StopReport> =>
  call("force_stop_project", { projectId });

/** Pass `ProcessInfo.startedAt` for stale-PID protection. */
export const terminateProcess = (pid: number, startedAt: number | null): Promise<void> =>
  call("terminate_process", { pid, startedAt });

/** Pass `ProcessInfo.startedAt` for stale-PID protection. */
export const forceKillProcess = (pid: number, startedAt: number | null): Promise<void> =>
  call("force_kill_process", { pid, startedAt });

/* ── Open / reveal ─────────────────────────────────────────────────────── */

export const openProjectUrl = (projectId: number): Promise<void> =>
  call("open_project_url", { projectId });

export const openPortUrl = (portId: string): Promise<void> =>
  call("open_port_url", { portId });

export const openProjectFolder = (projectId: number): Promise<void> =>
  call("open_project_folder", { projectId });

export const openProjectEditor = (projectId: number): Promise<void> =>
  call("open_project_editor", { projectId });

export const openProjectTerminal = (projectId: number): Promise<void> =>
  call("open_project_terminal", { projectId });

export const openProcessCwd = (pid: number): Promise<void> =>
  call("open_process_cwd", { pid });

export const dismissAttention = (projectId: number, attentionId: string): Promise<void> =>
  call("dismiss_attention", { projectId, attentionId });

/* ── Tunnels ───────────────────────────────────────────────────────────── */

/** Shares a listening HTTP port. Resolves to the new tunnel's id, before it is connected. */
export const sharePort = (request: ShareRequest): Promise<string> => call("share_port", { request });

/** `evenIfElsewhere`: also when another machine already runs this tunnel. */
export const runNamedTunnel = (tunnelId: string, evenIfElsewhere = false): Promise<void> =>
  call("run_named_tunnel", { tunnelId, evenIfElsewhere });

/** Stops a tunnel; a failed one is taken off the list. */
export const stopTunnel = (tunnelId: string): Promise<void> => call("stop_tunnel", { tunnelId });

/** Looks at the tools again. `account` also asks Cloudflare for the user's named tunnels. */
export const refreshTunnels = (account: boolean): Promise<void> => call("refresh_tunnels", { account });

export const getTunnelLog = (tunnelId: string): Promise<TunnelLogLine[]> =>
  call("get_tunnel_log", { tunnelId });

/** Opens `Tunnel.routes[route]` in the browser. */
export const openTunnelUrl = (tunnelId: string, route = 0): Promise<void> =>
  call("open_tunnel_url", { tunnelId, route });

/** Opens the Tailscale page where the tailnet can allow Serve or Funnel. */
export const openTunnelSetup = (tunnelId: string): Promise<void> => call("open_tunnel_setup", { tunnelId });

/** `Tunnel.routes[route]` as a QR code: an SVG `data:` URL. */
export const getTunnelQr = (tunnelId: string, route = 0): Promise<string> =>
  call("get_tunnel_qr", { tunnelId, route });

/* ── Remotes ───────────────────────────────────────────────────────────── */

export const listRemotes = (): Promise<Remote[]> => call("list_remotes");

/** Hosts from the user's SSH config, with what Tailscale says about them. */
export const listRemoteCandidates = (): Promise<RemoteCandidate[]> => call("list_remote_candidates");

/** Connects once (seconds). Rejects with `REMOTE_UNAVAILABLE`, maybe with `context.fixCommand`. */
export const addRemote = (target: string): Promise<Remote> => call("add_remote", { target });

export const removeRemote = (remoteId: number): Promise<void> => call("remove_remote", { remoteId });

/** Connects and reads the server anew (seconds). */
export const refreshRemote = (remoteId: number): Promise<RemoteSnapshot> => call("refresh_remote", { remoteId });

/** Opens `RemoteSnapshot.addresses[].id` of the last snapshot in the browser. */
export const openRemoteAddress = (remoteId: number, addressId: string): Promise<void> =>
  call("open_remote_address", { remoteId, addressId });

export const setRemoteAlias = (remoteId: number, alias: string | null): Promise<Remote> =>
  call("set_remote_alias", { remoteId, alias });

/** Resolves to the list in the new order. */
export const orderRemotes = (remoteIds: readonly number[]): Promise<Remote[]> =>
  call("order_remotes", { remoteIds });

/** For agents only; what the user does here is never limited. */
export const setRemoteAgentAccess = (remoteId: number, access: RemoteAgentAccess): Promise<Remote> =>
  call("set_remote_agent_access", { remoteId, access });

/** `null` goes back to the detected name. */
export const setRemoteProjectName = (remoteId: number, projectId: string, name: string | null): Promise<void> =>
  call("set_remote_project_name", { remoteId, projectId, name });

export const setRemoteProjectFavorite = (remoteId: number, projectId: string, favorite: boolean): Promise<void> =>
  call("set_remote_project_favorite", { remoteId, projectId, favorite });

/** Takes a stopped project off the list; the server stays as it is. */
export const forgetRemoteProject = (remoteId: number, projectId: string): Promise<void> =>
  call("forget_remote_project", { remoteId, projectId });

/** Reads the project's files on the server for the commands they offer. */
export const listRemoteProjectScripts = (remoteId: number, projectId: string): Promise<ProjectScripts> =>
  call("list_remote_project_scripts", { remoteId, projectId });

export const setRemotePrimaryCommand = (
  remoteId: number,
  projectId: string,
  optionId: string | null,
): Promise<void> => call("set_remote_primary_command", { remoteId, projectId, optionId });

export const setRemoteLaunchProfiles = (
  remoteId: number,
  projectId: string,
  profiles: LaunchProfileInput[],
): Promise<void> => call("set_remote_launch_profiles", { remoteId, projectId, profiles });

/** Waits until the server shows that it runs, or says that this couldn't be confirmed. */
export const startRemoteProject = (
  remoteId: number,
  projectId: string,
  options: { profileId?: string | null; port?: number | null; restart?: boolean } = {},
): Promise<ActionOutcome> =>
  call("start_remote_project", {
    remoteId,
    projectId,
    profileId: options.profileId ?? null,
    port: options.port ?? null,
    ...(options.restart ? { restart: true } : {}),
  });

export const controlRemote = (
  remoteId: number,
  target: ControlTarget,
  action: ControlAction,
): Promise<ActionOutcome> => call("control_remote", { remoteId, target, action });

/** Stops waiting. What was asked for may still happen. */
export const cancelRemoteAction = (remoteId: number, target: ControlTarget): Promise<void> =>
  call("cancel_remote_action", { remoteId, target });

export const readRemoteLog = (remoteId: number, target: ControlTarget): Promise<ServiceLog> =>
  call("read_remote_log", { remoteId, target });

export const suggestRemoteFreePort = (remoteId: number, preferred: number): Promise<number> =>
  call("suggest_remote_free_port", { remoteId, preferred });

/** Newest first. */
export const listRemoteActivity = (remoteId: number): Promise<RemoteActivityEvent[]> =>
  call("list_remote_activity", { remoteId });

export const clearRemoteActivity = (remoteId: number): Promise<void> =>
  call("clear_remote_activity", { remoteId });

/** Resolves to the tunnel's id, or the address's for Serve and Funnel. */
export const shareRemotePort = (remoteId: number, request: RemoteShareRequest): Promise<string> =>
  call("share_remote_port", { remoteId, request });

/** Runs a named tunnel that is set up on the server. */
export const runRemoteTunnel = (remoteId: number, tunnelId: string): Promise<void> =>
  call("run_remote_tunnel", { remoteId, tunnelId });

/** Takes the id of a tunnel, or of an address that LocalDeck published there. */
export const stopRemoteTunnel = (remoteId: number, tunnelId: string): Promise<void> =>
  call("stop_remote_tunnel", { remoteId, tunnelId });

/** An SVG `data:` URL. */
export const getRemoteAddressQr = (remoteId: number, addressId: string): Promise<string> =>
  call("get_remote_address_qr", { remoteId, addressId });

/* ── Units and containers of this machine (Linux) ──────────────────────── */

export const getLocalServices = (): Promise<LocalServices> => call("get_local_services");

export const controlLocalService = (target: ControlTarget, action: ControlAction): Promise<ActionOutcome> =>
  call("control_local_service", { target, action });

export const cancelLocalServiceAction = (target: ControlTarget): Promise<void> =>
  call("cancel_local_service_action", { target });

export const readLocalServiceLog = (target: ControlTarget): Promise<ServiceLog> =>
  call("read_local_service_log", { target });

/* ── Signing in, and the user's own domain ─────────────────────────────── */

/** Opens the tool's login page; `TunnelTool.signIn` says how it goes. */
export const signInTool = (tool: TunnelToolId): Promise<void> => call("sign_in_tool", { tool });

export const cancelSignIn = (tool: TunnelToolId): Promise<void> => call("cancel_sign_in", { tool });

/** Reserves the address in the user's Cloudflare account. Nothing is connected to it yet. */
export const prepareDomain = (hostName: string): Promise<DomainCheck> => call("prepare_domain", { hostName });

/** Opens the address without signing in, and says whether Cloudflare Access answers. */
export const checkDomain = (hostName: string): Promise<DomainCheck> => call("check_domain", { hostName });

export const openAccessSettings = (): Promise<void> => call("open_access_settings");

/** Resolves to the tunnel's id. Refused while the address isn't protected, unless asked for. */
export const shareOnDomain = (request: DomainShareRequest): Promise<string> =>
  call("share_on_domain", { request });

/* ── Updates ───────────────────────────────────────────────────────────── */

export const getUpdateStatus = (): Promise<UpdateStatus> => call("get_update_status");

/** Asks GitHub now, whatever the interval. Being offline is a `failed` status, not an error. */
export const checkForUpdates = (): Promise<UpdateStatus> => call("check_for_updates");

/** Downloads and verifies the version the user accepted. Progress arrives as events. */
export const downloadUpdate = (version: string): Promise<void> => call("download_update", { version });

/** Installs what was downloaded and restarts LocalDeck. Doesn't return when it works. */
export const restartToUpdate = (): Promise<void> => call("restart_to_update");

export const skipUpdate = (version: string): Promise<UpdateStatus> => call("skip_update", { version });

/** Opens the release on GitHub, for installations that can't replace themselves. */
export const openUpdateRelease = (): Promise<void> => call("open_update_release");

/* ── Windows (tray panel) ──────────────────────────────────────────────── */

/** Brings the main window to the front, on `projectId`'s page when given. */
export const showMainWindow = (projectId: number | null = null): Promise<void> =>
  call("show_main_window", { projectId });

/** Brings the main window to the front on a page that isn't a project. */
export const showMainPage = (page: "ports" | "tunnels" | "settings"): Promise<void> =>
  call("show_main_page", { page });

export const hideTrayPanel = (): Promise<void> => call("hide_tray_panel");

/** Makes the tray panel `height` CSS pixels tall. */
export const resizeTrayPanel = (height: number): Promise<void> => call("resize_tray_panel", { height });

/** The main window's page came into sight, or went out of it: covered, on another desktop… */
export const pageVisibilityChanged = (visible: boolean): Promise<void> =>
  call("page_visibility_changed", { visible });

export const quitApp = (): Promise<void> => call("quit_app");

/* ── Events (Rust → React) ─────────────────────────────────────────────── */

async function subscribe<T>(
  event: string,
  accept: (payload: unknown) => payload is T,
  callback: (payload: T) => void,
): Promise<UnlistenFn> {
  try {
    return await listen<unknown>(event, ({ payload }) => {
      if (accept(payload)) callback(payload);
    });
  } catch (error) {
    throw toErrorPayload(error);
  }
}

const isSnapshot = (payload: unknown): payload is AppSnapshot =>
  typeof payload === "object" &&
  payload !== null &&
  Array.isArray((payload as { projects?: unknown }).projects) &&
  Array.isArray((payload as { ports?: unknown }).ports);

const isProjectId = (payload: unknown): payload is number =>
  typeof payload === "number" && Number.isInteger(payload);

/** Full snapshot roughly every 2 s. Resolves to the unlisten function. */
export const listenRuntimeUpdates = (
  callback: (snapshot: AppSnapshot) => void,
): Promise<UnlistenFn> => subscribe(RUNTIME_UPDATED_EVENT, isSnapshot, callback);

/** Emitted when a tray project entry is clicked. Resolves to the unlisten function. */
export const listenOpenProject = (callback: (projectId: number) => void): Promise<UnlistenFn> =>
  subscribe(OPEN_PROJECT_EVENT, isProjectId, callback);

const isRoute = (payload: unknown): payload is string => typeof payload === "string" && payload.startsWith("/");

/** The tray panel asked for a page. Resolves to the unlisten function. */
export const listenOpenPage = (callback: (route: string) => void): Promise<UnlistenFn> =>
  subscribe(OPEN_PAGE_EVENT, isRoute, callback);

const isUpdateStatus = (payload: unknown): payload is UpdateStatus =>
  typeof payload === "object" && payload !== null && "phase" in payload && "currentVersion" in payload;

/** Something about a new version changed. Resolves to the unlisten function. */
export const listenUpdateStatus = (callback: (status: UpdateStatus) => void): Promise<UnlistenFn> =>
  subscribe(UPDATE_EVENT, isUpdateStatus, callback);

const isErrorEvent = (payload: unknown): payload is ErrorPayload => isErrorPayload(payload);

/** Global shortcut pressed: the window is already visible; open the palette. */
export const listenOpenPalette = (callback: () => void): Promise<UnlistenFn> =>
  subscribe(OPEN_PALETTE_EVENT, (_payload: unknown): _payload is unknown => true, () => callback());

/** A tray quick action failed in Rust. Resolves to the unlisten function. */
export const listenActionFailed = (callback: (error: ErrorPayload) => void): Promise<UnlistenFn> =>
  subscribe(ACTION_FAILED_EVENT, isErrorEvent, callback);
