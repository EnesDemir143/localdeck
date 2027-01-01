import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useNow } from "@/features/project-detail/use-now";
import { UpdateDetails } from "@/features/updates/update-details";
import { describeCheck, hasUpdate, isUnderWay } from "@/features/updates/update-model";
import { runAction } from "@/lib/actions";
import { formatRelative } from "@/lib/format";
import { checkForUpdates } from "@/lib/tauri";
import { useUpdateStore } from "@/stores/update-store";
import { version as packageVersion } from "../../../package.json";
import { SettingRow, SettingsSection } from "./settings-layout";

/** The version, whether there is a newer one, and what LocalDeck sends over the network. */
export function AboutSection({
  automatic,
  onAutomaticChange,
}: {
  automatic: boolean;
  onAutomaticChange: (automatic: boolean) => void;
}) {
  const status = useUpdateStore((state) => state.status);
  const setStatus = useUpdateStore((state) => state.setStatus);
  const now = useNow(30_000);
  const [asking, setAsking] = useState(false);
  /** The time of the last answer when a check by hand got none. */
  const [unansweredSince, setUnansweredSince] = useState<number | null>(null);

  const newer = status !== null && hasUpdate(status) ? status : null;
  const checking = asking || status?.phase === "checking";
  const lastCheckedAt = status?.lastCheckedAt ?? null;
  // With a newer version known already, the backend keeps offering that instead of saying `failed`.
  const unanswered = newer !== null && lastCheckedAt !== null && lastCheckedAt === unansweredSince;

  /** Being offline is an answer too: it is told here, in words. */
  const check = async () => {
    setAsking(true);
    setUnansweredSince(null);
    const answer = await runAction("Check for updates", checkForUpdates, { success: false });
    if (answer) {
      setStatus(answer);
      if (answer.phase === "available" && answer.lastCheckedAt === lastCheckedAt) setUnansweredSince(lastCheckedAt);
    }
    setAsking(false);
  };

  return (
    <SettingsSection title="About">
      <SettingRow
        label={`LocalDeck v${status?.currentVersion ?? packageVersion}`}
        description={
          <>
            <span role="status">
              {newer ? unanswered && !checking && "Couldn't check for updates." : describeCheck(status)}
            </span>{" "}
            {lastCheckedAt === null ? "Not checked for updates yet." : `Last checked ${formatRelative(lastCheckedAt, now)}.`}
          </>
        }
        control={
          // Once the user accepted a version there is nothing left to look for.
          !(status && isUnderWay(status.phase)) && (
            <Button variant="outline" size="sm" disabled={checking} onClick={() => void check()}>
              {checking ? "Checking…" : "Check for updates"}
            </Button>
          )
        }
      />
      {newer && <UpdateDetails status={newer} />}
      <SettingRow
        label="Check for updates automatically"
        htmlFor="setting-check-for-updates"
        description="Asks GitHub once a day. Nothing is installed until you agree."
        control={<Switch id="setting-check-for-updates" checked={automatic} onCheckedChange={onAutomaticChange} />}
      />
      <p className="text-xs leading-relaxed text-muted-foreground">
        No account, no telemetry. LocalDeck probes localhost ports to tell which ones speak HTTP, and reaches other
        computers only when you share a port, use a remote or update. It asks GitHub for new versions by itself only
        while automatic checks are on.
      </p>
    </SettingsSection>
  );
}
