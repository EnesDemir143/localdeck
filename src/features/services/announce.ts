import { toast } from "sonner";
import { copyToClipboard, runAction } from "@/lib/actions";
import { describeError, toErrorPayload } from "@/lib/errors";
import type { ActionOutcome } from "@/types";

const DONE_MS = 2500;
/** Long enough to read a reason. */
const PROBLEM_MS = 10_000;

/**
 * Runs an action on a service and says how it went. Only what the machine has shown counts as done.
 * Never rejects.
 */
export async function announceOutcome(label: string, act: () => Promise<ActionOutcome>): Promise<void> {
  try {
    const { result, message } = await act();
    if (result === "done") toast.success(message, { duration: DONE_MS });
    else if (result === "unconfirmed") {
      toast.warning(`Not confirmed: ${label}`, { description: message, duration: PROBLEM_MS });
    } else toast.error(`Failed: ${label}`, { description: message, duration: PROBLEM_MS });
  } catch (failure) {
    const error = toErrorPayload(failure);
    if (error.code === "CANCELLED") {
      toast.warning("Stopped waiting", { description: `${label}: it may still happen.`, duration: PROBLEM_MS });
      return;
    }
    const { title, message } = describeError(error);
    const command = error.context?.fixCommand;
    toast.error(title, {
      description: `${label}: ${message}`,
      duration: PROBLEM_MS,
      action: command && {
        label: "Copy command",
        onClick: () => void runAction("Copy command", () => copyToClipboard(command), { success: "Command copied" }),
      },
    });
  }
}
