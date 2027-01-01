import { useCallback, useEffect, useState } from "react";
import { describeError } from "@/lib/errors";
import { checkDomain } from "@/lib/tauri";
import type { DomainCheck } from "@/types";

const REPEAT_MS = 5000;

interface DomainCheckState {
  isProtected: boolean;
  /** Why it isn't, in one sentence. */
  reason: string | null;
  /** When the last answer, or failure, came in. */
  checkedAt: number;
}

const stateOf = ({ protected: isProtected, message }: DomainCheck): DomainCheckState => ({
  isProtected,
  reason: isProtected ? null : message,
  checkedAt: Date.now(),
});

/**
 * Repeats a check until Cloudflare Access protects the address: 5 s after the last one ended, and only
 * while the user looks at it. Most of the time is spent in the browser, making the rule.
 */
export function useDomainCheck(first: DomainCheck) {
  const { hostName } = first;
  const [last, setLast] = useState(() => stateOf(first));
  const [checking, setChecking] = useState(false);
  /** The user asked for the check that is under way. The others stay quiet. */
  const [asked, setAsked] = useState(false);

  const check = useCallback(async () => {
    setChecking(true);
    const next = await checkDomain(hostName).then(stateOf, (failure: unknown) => ({
      // Not known is not protected.
      isProtected: false,
      reason: `Couldn't check: ${describeError(failure).message}`,
      checkedAt: Date.now(),
    }));
    setLast(next);
    setChecking(false);
    setAsked(false);
  }, [hostName]);

  const { isProtected, checkedAt } = last;
  useEffect(() => {
    if (isProtected || checking) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const schedule = () => {
      clearTimeout(timer);
      if (document.visibilityState === "hidden" || !document.hasFocus()) return;
      timer = setTimeout(() => void check(), Math.max(0, checkedAt + REPEAT_MS - Date.now()));
    };
    schedule();
    window.addEventListener("focus", schedule);
    window.addEventListener("blur", schedule);
    document.addEventListener("visibilitychange", schedule);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("focus", schedule);
      window.removeEventListener("blur", schedule);
      document.removeEventListener("visibilitychange", schedule);
    };
  }, [isProtected, checking, checkedAt, check]);

  const checkNow = () => {
    setAsked(true);
    if (!checking) void check();
  };
  return { ...last, asked, checkNow };
}
