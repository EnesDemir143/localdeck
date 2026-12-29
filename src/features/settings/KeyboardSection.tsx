import { usePlatform } from "@/hooks/use-platform";
import { shortcutLabel } from "@/lib/platform";
import { SettingsSection } from "./settings-layout";

/** What `useShortcuts` and the sidebar react to. */
export function KeyboardSection() {
  const platform = usePlatform();
  const shortcuts = [
    { does: "Find any project, port or action", keys: shortcutLabel(platform, "K") },
    { does: "Search the sidebar, or the ports while they are open", keys: shortcutLabel(platform, "F") },
    { does: "Open one of the first nine projects", keys: `${shortcutLabel(platform, "1")} – ${shortcutLabel(platform, "9")}` },
    { does: "Open the project above or below in the sidebar", keys: "↑ ↓" },
    { does: "Open these settings", keys: shortcutLabel(platform, ",") },
  ];
  return (
    <SettingsSection title="Keyboard">
      <dl className="space-y-2">
        {shortcuts.map(({ does, keys }) => (
          <div key={does} className="flex items-baseline justify-between gap-6">
            <dt>{does}</dt>
            <dd className="shrink-0 text-muted-foreground">
              <kbd className="font-sans">{keys}</kbd>
            </dd>
          </div>
        ))}
      </dl>
    </SettingsSection>
  );
}
