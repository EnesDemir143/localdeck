import { useCallback, useState } from "react";
import { describeError } from "@/lib/errors";
import { hideTrayPanel } from "@/lib/tauri";

export interface TrayJob {
  /** What it is done to, such as `project:7`; its row shows `label` meanwhile. */
  key: string;
  /** Names it in a failure. */
  name: string;
  label: string;
  run: () => Promise<unknown>;
}

export interface TrayActions {
  /** What is being done right now, by `TrayJob.key`. */
  busy: ReadonlyMap<string, string>;
  /** What went wrong since the last action started. */
  failures: readonly string[];
  clearFailures: () => void;
  /** Runs the jobs at the same time; `true` when all succeeded. Never rejects. */
  start: (...jobs: TrayJob[]) => Promise<boolean>;
  /** For jobs that open something elsewhere: the panel closes once that worked. */
  open: (job: TrayJob) => Promise<void>;
}

export function useTrayActions(): TrayActions {
  const [busy, setBusy] = useState<ReadonlyMap<string, string>>(new Map());
  const [failures, setFailures] = useState<readonly string[]>([]);

  const clearFailures = useCallback(() => setFailures([]), []);

  const start = async (...jobs: TrayJob[]) => {
    setFailures([]);
    setBusy((current) => new Map([...current, ...jobs.map(({ key, label }) => [key, label] as const)]));
    const succeeded = await Promise.all(
      jobs.map(async ({ key, name, run }) => {
        try {
          await run();
          return true;
        } catch (error) {
          setFailures((current) => [...current, `${name}: ${describeError(error).message}`]);
          return false;
        } finally {
          setBusy((current) => new Map([...current].filter(([other]) => other !== key)));
        }
      }),
    );
    return succeeded.every(Boolean);
  };

  const open = async (job: TrayJob) => {
    if (await start(job)) await hideTrayPanel();
  };

  return { busy, failures, clearFailures, start, open };
}
