import { Monitor, Moon, Sun, Trash2, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { ConfirmDialog, PageHeader } from "@/components/shared";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { runAction } from "@/lib/actions";
import { formatAccelerator } from "@/lib/shortcut";
import { usePlatform } from "@/hooks/use-platform";
import { describeError, toErrorPayload } from "@/lib/errors";
import { forgetStoppedProjects, listEditors, updateSettings } from "@/lib/tauri";
import { selectProjects, selectSettings, useRuntimeStore } from "@/stores/runtime-store";
import type { EditorInfo, ErrorPayload, Settings, Theme } from "@/types";
import { version } from "../../../package.json";
import { AgentAccessSection } from "./AgentAccessSection";
import { BackupSection } from "./BackupSection";
import { IgnoredProjectsSection } from "./IgnoredProjectsSection";
import { KeyboardSection } from "./KeyboardSection";
import { SettingRow, SettingsSection } from "./settings-layout";
import { ShortcutField } from "./ShortcutField";
import { SystemAccessSection } from "./SystemAccessSection";
import { TerminalRow } from "./TerminalRow";

const THEMES: ReadonlyArray<{ value: Theme; label: string; icon: LucideIcon }> = [
  { value: "system", label: "System", icon: Monitor },
  { value: "light", label: "Light", icon: Sun },
  { value: "dark", label: "Dark", icon: Moon },
];

const isTheme = (value: string): value is Theme => THEMES.some((theme) => theme.value === value);

const RETENTION_DAYS = [7, 30, 90, 365] as const;
const FOREVER = "forever";
const NOTIFIES = "Crashes, port conflicts, vanished components and failed auto-restarts.";
/** macOS doesn't tell an app without a developer signature what the answer was. */
const MACOS_ASKS = "macOS asks for permission first; the answer can be changed in System Settings › Notifications.";
const AUTO_EDITOR = "auto";

const retentionLabel = (days: number): string => (days === 365 ? "1 year" : `${days} days`);

type EditorsState =
  | { status: "loading" }
  | { status: "ready"; editors: readonly EditorInfo[] }
  | { status: "error"; message: string };

function useEditors(): EditorsState {
  const [state, setState] = useState<EditorsState>({ status: "loading" });
  useEffect(() => {
    let cancelled = false;
    listEditors().then(
      (editors) => {
        if (!cancelled) setState({ status: "ready", editors });
      },
      (error: unknown) => {
        if (!cancelled) setState({ status: "error", message: describeError(error).message });
      },
    );
    return () => {
      cancelled = true;
    };
  }, []);
  return state;
}

function EditorRow({
  settings,
  onChange,
}: {
  settings: Settings;
  onChange: (editorId: string | null) => void;
}) {
  const state = useEditors();
  const editors = state.status === "ready" ? state.editors : [];
  const current = settings.preferredEditor;
  const noneInstalled = state.status === "ready" && !editors.some((editor) => editor.available);
  // The saved choice must stay selectable even if the catalogue hasn't loaded or dropped it.
  const currentKnown = current === null || editors.some((editor) => editor.id === current);

  let note: string;
  if (state.status === "error") note = `Couldn't list editors: ${state.message}`;
  else if (noneInstalled) {
    note = "No supported editor was found on this machine. “Open in Editor” will report an error until one is installed.";
  } else {
    note = "A project can override this.";
  }

  return (
    <SettingRow
      label="Preferred editor"
      htmlFor="setting-editor"
      description={note}
      control={
        <Select
          value={current ?? AUTO_EDITOR}
          onValueChange={(value) => onChange(value === AUTO_EDITOR ? null : value)}
        >
          <SelectTrigger id="setting-editor" size="sm" className="w-44">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={AUTO_EDITOR}>Auto-detect</SelectItem>
            {!currentKnown && current !== null && <SelectItem value={current}>{current}</SelectItem>}
            {editors.map((editor) => (
              <SelectItem
                key={editor.id}
                value={editor.id}
                disabled={!editor.available && editor.id !== current}
              >
                {editor.name}
                {!editor.available && <span className="text-muted-foreground">(not installed)</span>}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      }
    />
  );
}

/** Every control saves immediately through `update_settings`; the backend's reply is the truth. */
export function SettingsPage() {
  const settings = useRuntimeStore(selectSettings);
  const setSettings = useRuntimeStore((state) => state.setSettings);
  const stoppedCount = useRuntimeStore(
    (state) =>
      selectProjects(state).filter(
        (project) => project.runtimeStatus === "stopped" && !project.ignored && !project.favorite,
      ).length,
  );
  const platform = usePlatform();
  const [confirmForget, setConfirmForget] = useState(false);
  const [shortcutError, setShortcutError] = useState<string | null>(null);

  /**
   * Full-object replace, one at a time: each has to build on what the one before left. The controls
   * are driven by the store, so on failure they simply stay on the last value the backend accepted
   * (and the toast says why).
   */
  const lastSave = useRef<Promise<unknown>>(Promise.resolve());
  const save = useCallback(
    (patch: Partial<Settings>, label: string, success: string): Promise<ErrorPayload | null> => {
      const saving = lastSave.current.then(async () => {
        const current = useRuntimeStore.getState().settings;
        if (!current) return null;
        let failure: ErrorPayload | null = null;
        const saved = await runAction(
          label,
          async () => {
            try {
              return await updateSettings({ ...current, ...patch });
            } catch (error) {
              failure = toErrorPayload(error);
              throw error;
            }
          },
          { success },
        );
        if (saved) setSettings(saved);
        return failure;
      });
      lastSave.current = saving;
      return saving;
    },
    [setSettings],
  );

  const saveShortcut = async (accelerator: string | null) => {
    setShortcutError(null);
    const failure = await save(
      { globalShortcut: accelerator },
      "Change global shortcut",
      accelerator === null ? "Global shortcut cleared" : `Global shortcut: ${formatAccelerator(accelerator, platform)}`,
    );
    // Rejected shortcuts (already taken, not registrable) are explained next to the control.
    if (failure?.code === "INVALID_INPUT") setShortcutError(failure.message);
  };

  if (!settings) {
    return (
      <div role="status" aria-label="Loading settings" className="space-y-2">
        <Skeleton className="h-5 w-32" />
        <Skeleton className="h-24 w-full" />
      </div>
    );
  }

  const retentionValue = settings.forgetAfterDays === null ? FOREVER : String(settings.forgetAfterDays);
  const customRetention =
    settings.forgetAfterDays !== null &&
    !(RETENTION_DAYS as readonly number[]).includes(settings.forgetAfterDays);

  const forgetStopped = async () => {
    const removed = await runAction("Forget stopped projects", forgetStoppedProjects, {
      success: false,
    });
    if (removed === undefined) return;
    toast.success(
      removed === 0
        ? "No stopped projects to forget"
        : `Forgot ${removed} stopped project${removed === 1 ? "" : "s"}`,
      { duration: 2500 },
    );
  };

  return (
    <div className="flex flex-col gap-6">
      <PageHeader title="Settings" />

      <SettingsSection title="General">
        <SettingRow
          label="Theme"
          control={
            <ToggleGroup
              type="single"
              size="sm"
              aria-label="Theme"
              value={settings.theme}
              onValueChange={(value) => {
                if (isTheme(value) && value !== settings.theme) {
                  void save(
                    { theme: value },
                    "Change theme",
                    `Theme: ${THEMES.find((theme) => theme.value === value)?.label}`,
                  );
                }
              }}
            >
              {THEMES.map(({ value, label, icon: Icon }) => (
                <ToggleGroupItem key={value} value={value}>
                  <Icon aria-hidden /> {label}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          }
        />
        <SettingRow
          label="Launch at login"
          htmlFor="setting-launch-at-login"
          description="Starts in the background when you sign in."
          control={
            <Switch
              id="setting-launch-at-login"
              checked={settings.launchAtLogin}
              onCheckedChange={(checked) =>
                void save(
                  { launchAtLogin: checked },
                  "Change launch at login",
                  checked ? "LocalDeck will launch at login" : "LocalDeck won't launch at login",
                )
              }
            />
          }
        />
        <SettingRow
          label="Global shortcut"
          htmlFor="setting-global-shortcut"
          description={
            shortcutError ? (
              <span id="setting-global-shortcut-error" role="alert" className="text-destructive">
                {shortcutError}
              </span>
            ) : (
              "Opens the command palette from anywhere."
            )
          }
          control={
            <ShortcutField
              id="setting-global-shortcut"
              value={settings.globalShortcut}
              platform={platform}
              invalid={shortcutError !== null}
              describedBy={shortcutError ? "setting-global-shortcut-error" : undefined}
              onProblem={setShortcutError}
              onCapture={(accelerator) => void saveShortcut(accelerator)}
              onClear={() => void saveShortcut(null)}
            />
          }
        />
        <SettingRow
          label="Desktop notifications"
          htmlFor="setting-notifications"
          description={platform === "macos" ? `${NOTIFIES} ${MACOS_ASKS}` : NOTIFIES}
          control={
            <Switch
              id="setting-notifications"
              checked={settings.notificationsEnabled}
              onCheckedChange={(checked) =>
                void save(
                  { notificationsEnabled: checked },
                  "Change notifications",
                  checked ? "Notifications on" : "Notifications off",
                )
              }
            />
          }
        />
        <EditorRow
          settings={settings}
          onChange={(editorId) =>
            void save(
              { preferredEditor: editorId },
              "Change preferred editor",
              editorId === null ? "Editor: auto-detect" : "Preferred editor saved",
            )
          }
        />
        <TerminalRow
          settings={settings}
          onChange={(terminalId) =>
            void save(
              { preferredTerminal: terminalId },
              "Change preferred terminal",
              terminalId === null ? "Terminal: system default" : "Preferred terminal saved",
            )
          }
        />
      </SettingsSection>

      <AgentAccessSection
        access={settings.agentAccess}
        onChange={(agentAccess, label) =>
          void save({ agentAccess }, "Change agent access", `Agent access: ${label}`)
        }
      />

      <SettingsSection title="Remembered projects">
        <SettingRow
          label="Forget stopped projects after"
          htmlFor="setting-retention"
          description="Ignored and pinned projects are always kept."
          control={
            <Select
              value={retentionValue}
              onValueChange={(value) =>
                void save(
                  { forgetAfterDays: value === FOREVER ? null : Number(value) },
                  "Change retention",
                  value === FOREVER ? "Keeping projects forever" : `Forgetting after ${retentionLabel(Number(value))}`,
                )
              }
            >
              <SelectTrigger id="setting-retention" size="sm" className="w-36">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={FOREVER}>Keep forever</SelectItem>
                {customRetention && settings.forgetAfterDays !== null && (
                  <SelectItem value={String(settings.forgetAfterDays)}>
                    {retentionLabel(settings.forgetAfterDays)}
                  </SelectItem>
                )}
                {RETENTION_DAYS.map((days) => (
                  <SelectItem key={days} value={String(days)}>
                    {retentionLabel(days)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          }
        />
        <SettingRow
          label="Forget stopped projects now"
          description={
            stoppedCount === 0
              ? "No stopped projects to forget."
              : `${stoppedCount} stopped ${stoppedCount === 1 ? "project" : "projects"}, not counting ignored or pinned ones.`
          }
          control={
            <Button
              variant="outline"
              size="sm"
              disabled={stoppedCount === 0}
              onClick={() => setConfirmForget(true)}
            >
              <Trash2 /> Forget stopped projects
            </Button>
          }
        />
      </SettingsSection>

      <IgnoredProjectsSection />
      <BackupSection />
      <SystemAccessSection />
      <KeyboardSection />

      <SettingsSection title="About">
        <div className="space-y-1">
          <p className="font-medium">LocalDeck v{version}</p>
          <p className="text-xs leading-relaxed text-muted-foreground">
            No account, no telemetry. LocalDeck probes localhost ports to tell which ones speak HTTP,
            and reaches other computers only when you share a port or use a remote.
          </p>
        </div>
      </SettingsSection>

      <ConfirmDialog
        open={confirmForget}
        onOpenChange={setConfirmForget}
        title={`Forget ${stoppedCount} stopped project${stoppedCount === 1 ? "" : "s"}?`}
        description="LocalDeck removes these projects and their saved overrides. A project can reappear if LocalDeck detects it running again. Ignored and pinned projects are not affected."
        confirmLabel="Forget projects"
        destructive
        onConfirm={forgetStopped}
      />
    </div>
  );
}
