import { expect, test } from "bun:test";
import { act, screen, waitFor, within } from "@testing-library/react";
import { useRuntimeStore } from "@/stores/runtime-store";
import { useUpdateStore } from "@/stores/update-store";
import { backend } from "@/test/backend";
import { makeSettings, makeUpdateStatus } from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import type { UpdateStatus } from "@/types";
import { version } from "../../../package.json";
import { SettingsPage } from "./SettingsPage";

async function setup(status: Partial<UpdateStatus> | null) {
  backend.reply("list_editors", []);
  backend.reply("list_terminals", []);
  if (status) useUpdateStore.getState().setStatus(makeUpdateStatus(status));
  const view = renderWithProviders(<SettingsPage />, { toaster: true });
  await waitFor(() => expect(backend.callsTo("list_terminals")).toHaveLength(1));
  return view;
}

const about = () => screen.getByRole("region", { name: "About" });
const button = (name: string) => within(about()).getByRole("button", { name });
const toasts = () => document.querySelectorAll("[data-sonner-toast]");

test("without a word from the backend it still shows the version and can check", async () => {
  await setup(null);
  expect(about()).toHaveTextContent(`LocalDeck v${version}`);
  expect(about()).toHaveTextContent("Not checked for updates yet.");
  expect(button("Check for updates")).toBeEnabled();
});

test("a check is pending until GitHub answered, then says so in words", async () => {
  let answer: (status: UpdateStatus) => void = () => undefined;
  backend.handle("check_for_updates", () => new Promise<UpdateStatus>((resolve) => (answer = resolve)));
  const { user } = await setup({ phase: "idle", version: null, lastCheckedAt: null, currentVersion: "0.4.1" });
  expect(about()).toHaveTextContent("LocalDeck v0.4.1");
  await user.click(button("Check for updates"));
  expect(button("Checking…")).toBeDisabled();

  await act(async () => answer(makeUpdateStatus({ phase: "upToDate", version: null, lastCheckedAt: Date.now() })));
  expect(about()).toHaveTextContent("LocalDeck is up to date. Last checked just now.");
  expect(button("Check for updates")).toBeEnabled();
});

test("offline is a quiet sentence: no toast, no dialog, and the last answer keeps its age", async () => {
  backend.reply(
    "check_for_updates",
    makeUpdateStatus({
      phase: "failed",
      version: null,
      error: "GitHub couldn't be reached.",
      lastCheckedAt: Date.now() - 3 * 3_600_000,
    }),
  );
  const { user } = await setup({ phase: "upToDate", version: null });
  await user.click(button("Check for updates"));
  await waitFor(() =>
    expect(about()).toHaveTextContent("Couldn't check for updates. GitHub couldn't be reached. Last checked 3h ago."),
  );
  expect(toasts()).toHaveLength(0);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  expect(button("Check for updates")).toBeEnabled();
});

test("a check without an answer says so, also while a newer version is known already", async () => {
  const known = makeUpdateStatus({ lastCheckedAt: Date.now() - 3 * 3_600_000 });
  backend.reply("check_for_updates", known);
  const { user } = await setup(known);
  expect(about()).not.toHaveTextContent("Couldn't check");
  await user.click(button("Check for updates"));
  await waitFor(() => expect(about()).toHaveTextContent("Couldn't check for updates. Last checked 3h ago."));
  expect(button("Update")).toBeEnabled();

  backend.reply("check_for_updates", { ...known, lastCheckedAt: Date.now() });
  await user.click(button("Check for updates"));
  await waitFor(() => expect(about()).toHaveTextContent("Last checked just now."));
  expect(about()).not.toHaveTextContent("Couldn't check");
});

test("a skipped version can still be installed from here", async () => {
  backend.reply("download_update", null);
  const { user } = await setup({ skipped: true });
  expect(about()).toHaveTextContent("You skipped this version.");
  expect(within(about()).queryByRole("button", { name: "Skip this version" })).not.toBeInTheDocument();
  await user.click(button("Update"));
  expect(backend.callsTo("download_update")).toEqual([{ version: "0.5.0" }]);
});

test("once a version was accepted there is nothing left to check for", async () => {
  await setup({ phase: "ready" });
  expect(within(about()).queryByRole("button", { name: /^Check/ })).not.toBeInTheDocument();
  expect(button("Restart to update")).toBeInTheDocument();
});

test("the daily check can be switched off, and the other settings stay as they are", async () => {
  backend.handle("update_settings", (args) => args?.settings);
  const { user } = await setup(null);
  const toggle = screen.getByRole("switch", { name: "Check for updates automatically" });
  expect(toggle).toBeChecked();
  await user.click(toggle);
  await waitFor(() => expect(useRuntimeStore.getState().settings?.checkForUpdates).toBe(false));
  expect(backend.callsTo("update_settings")).toEqual([{ settings: makeSettings({ checkForUpdates: false }) }]);
  expect(toggle).not.toBeChecked();
});
