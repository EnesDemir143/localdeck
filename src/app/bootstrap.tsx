import { createContext, useContext, useEffect, type ReactNode } from "react";
import { useNavigate } from "react-router";
import { usePlatform } from "@/hooks/use-platform";
import { pageVisibilityChanged } from "@/lib/tauri";
import { useRuntimeBootstrap } from "./use-runtime-bootstrap";

const RetryContext = createContext<(() => void) | null>(null);

/**
 * Loads runtime state from the backend, keeps it subscribed, goes to the project or page the tray
 * asks for (`ui://open-project`, `ui://open-page`) and mirrors the platform onto
 * `<html data-platform>` for platform-specific chrome. Must live inside the Router.
 */
export function RuntimeBootstrap({ children }: { children: ReactNode }) {
  const navigate = useNavigate();
  const { retry } = useRuntimeBootstrap((route) => void navigate(route));

  const platform = usePlatform();
  useEffect(() => {
    document.documentElement.dataset.platform = platform;
  }, [platform]);

  // While nobody can see the page the backend scans slowly and sends nothing.
  useEffect(() => {
    const report = () => {
      // Not worth a message: at worst the page keeps being updated.
      pageVisibilityChanged(document.visibilityState === "visible").catch(() => undefined);
    };
    document.addEventListener("visibilitychange", report);
    return () => document.removeEventListener("visibilitychange", report);
  }, []);

  return <RetryContext value={retry}>{children}</RetryContext>;
}

/** Re-run the startup sequence after a fatal load error. */
export function useRetryBootstrap(): () => void {
  const retry = useContext(RetryContext);
  if (!retry) throw new Error("useRetryBootstrap must be used inside <RuntimeBootstrap>");
  return retry;
}
