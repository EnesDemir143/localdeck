import { useState } from "react";
import { Button } from "@/components/ui/button";
import { runAction } from "@/lib/actions";
import { cancelSignIn, signInTool } from "@/lib/tauri";
import type { TunnelTool, TunnelToolId } from "@/types";
import { ACCOUNT_NAME } from "./share-options";

/**
 * Why an account is needed, and the button that opens its login page in the browser. How it goes arrives
 * with the next snapshots.
 */
export function SignIn({
  id,
  toolId,
  tool: { signIn, signInError },
  reason,
}: {
  /** Of the sentence, for controls that need the account. */
  id?: string;
  toolId: TunnelToolId;
  tool: TunnelTool;
  reason: string;
}) {
  const [asking, setAsking] = useState(false);
  const account = ACCOUNT_NAME[toolId];
  const waiting = signIn === "waiting";

  const ask = async () => {
    // A double click must not cancel what it just started.
    if (asking) return;
    setAsking(true);
    if (waiting) await runAction("Cancel signing in", () => cancelSignIn(toolId), { success: false });
    else await runAction(`Sign in to ${account}`, () => signInTool(toolId), { success: false });
    setAsking(false);
  };

  return (
    <div className="space-y-1">
      <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
        <p id={id}>{waiting ? `Waiting for ${account} in your browser…` : reason}</p>
        {/* One button for both, so that the keyboard stays where it is. */}
        <Button
          type="button"
          variant="outline"
          size="xs"
          aria-label={waiting ? `Cancel signing in to ${account}` : `Sign in to ${account}…`}
          onClick={() => void ask()}
        >
          {waiting ? "Cancel" : "Sign in…"}
        </Button>
      </div>
      {!waiting && signInError !== null && <p>Signing in didn't work: {signInError}</p>}
    </div>
  );
}
