import { describe, expect, test } from "bun:test";
import { act, screen, waitFor, within } from "@testing-library/react";
import { Sidebar } from "@/app/sidebar";
import { useUpdateStore } from "@/stores/update-store";
import { backend } from "@/test/backend";
import { makeUpdateStatus } from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import type { UpdateStatus } from "@/types";

const MB = 1024 * 1024;

const setStatus = (overrides: Partial<UpdateStatus> = {}) =>
  act(() => useUpdateStore.getState().setStatus(makeUpdateStatus(overrides)));

function setup(overrides: Partial<UpdateStatus> = {}, route = "/ports") {
  useUpdateStore.getState().setStatus(makeUpdateStatus(overrides));
  return renderWithProviders(<Sidebar />, { route, toaster: true });
}

const nav = () => within(screen.getByRole("navigation", { name: "Primary" }));
const chip = () => nav().getByRole("button", { name: /^(Update|Checking|Downloading|Verifying)/ });
const card = () => within(screen.getByRole("dialog", { name: "Update" }));

async function openCard(overrides: Partial<UpdateStatus> = {}) {
  const view = setup(overrides);
  await view.user.click(chip());
  return view;
}

describe("the chip", () => {
  test("is there for a newer version only, and not for a skipped one", () => {
    setup();
    expect(chip()).toHaveTextContent("Update available 0.5.0");
    setStatus({ skipped: true });
    expect(nav().queryByRole("button", { name: /^Update/ })).not.toBeInTheDocument();
    setStatus({ phase: "upToDate", version: null });
    expect(nav().queryByRole("button", { name: /^Update/ })).not.toBeInTheDocument();
  });

  test("stands right above Settings, also on a remote", () => {
    for (const route of ["/ports", "/remotes/1/ports"]) {
      const { unmount } = setup({}, route);
      const row = chip().closest("li");
      expect(row?.nextElementSibling).toHaveTextContent("Settings");
      unmount();
    }
  });

  test("leaves the arrow keys to the rows that are pages", async () => {
    const { user } = setup({}, "/activity");
    act(() => nav().getByRole("link", { name: "Activity" }).focus());
    await user.keyboard("{ArrowDown}");
    expect(nav().getByRole("link", { name: "Settings" })).toHaveFocus();
    await user.keyboard("{ArrowUp}");
    expect(nav().getByRole("link", { name: "Activity" })).toHaveFocus();
    await user.tab();
    expect(chip()).toHaveFocus();
  });

  test("opens with Enter without starting anything; Escape closes and gives the focus back", async () => {
    const { user } = setup();
    act(() => chip().focus());
    await user.keyboard("{Enter}");
    expect(screen.getByRole("dialog", { name: "Update" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(backend.callsTo("download_update")).toHaveLength(0);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(chip()).toHaveFocus());
  });
});

describe("the card", () => {
  test("shows the notes as text, line breaks kept and markup not run", async () => {
    const notes = "First\n  - second <b>bold</b>";
    await openCard({ notes });
    const shown = card().getByRole("region", { name: "Release notes" });
    expect(shown.textContent).toBe(notes);
    expect(shown.querySelector("b")).toBeNull();
    expect(shown).toHaveClass("whitespace-pre-wrap");
  });

  test("Update accepts the version on screen; the download is then followed in words", async () => {
    backend.reply("download_update", null);
    const { user } = await openCard();
    await user.click(card().getByRole("button", { name: "Update" }));
    expect(backend.callsTo("download_update")).toEqual([{ version: "0.5.0" }]);

    setStatus({ phase: "downloading", downloadedBytes: 12 * MB, totalBytes: 30 * MB });
    const bar = card().getByRole("progressbar");
    expect(bar).toHaveAttribute("aria-valuenow", "40");
    expect(bar).toHaveAttribute("aria-valuetext", "12 of 30 MB");
    expect(card().getByText(/12 of 30 MB/)).toHaveTextContent("Downloading… 12 of 30 MB");
    expect(card().queryByRole("button")).not.toBeInTheDocument();

    setStatus({ phase: "downloading", downloadedBytes: 12 * MB, totalBytes: null });
    expect(card().getByRole("progressbar")).not.toHaveAttribute("aria-valuenow");

    setStatus({ phase: "verifying" });
    expect(card().getByRole("status")).toHaveTextContent("Verifying…");
    expect(card().queryByRole("button")).not.toBeInTheDocument();
  });

  test("a check over a known version says Checking… and holds back Update and Skip", async () => {
    await openCard({ phase: "checking" });
    expect(chip()).toHaveTextContent("Checking…");
    expect(card().getByRole("status")).toHaveTextContent("Checking…");
    expect(card().queryByRole("button", { name: "Update" })).not.toBeInTheDocument();
    expect(card().queryByRole("button", { name: "Skip this version" })).not.toBeInTheDocument();
  });

  test("the restart is confirmed first, and Cancel leads back to its button", async () => {
    backend.reply("restart_to_update", null);
    const { user } = await openCard({ phase: "ready" });
    await user.click(card().getByRole("button", { name: "Restart to update" }));
    const dialog = screen.getByRole("alertdialog");
    for (const part of [/tunnels and SSH connections/i, /MCP need to reconnect/, /projects keep running/]) {
      expect(dialog).toHaveTextContent(part);
    }
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(backend.callsTo("restart_to_update")).toHaveLength(0);
    await waitFor(() => expect(card().getByRole("button", { name: "Restart to update" })).toHaveFocus());

    await user.click(card().getByRole("button", { name: "Restart to update" }));
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Restart" }));
    expect(backend.callsTo("restart_to_update")).toHaveLength(1);
  });

  test("a failure gives its reason and can be tried again", async () => {
    backend.reply("download_update", null);
    const { user } = await openCard({ phase: "failed", error: "The signature doesn't match." });
    expect(chip()).toHaveTextContent("Update failed");
    expect(card().getByRole("alert")).toHaveTextContent("The signature doesn't match.");
    await user.click(card().getByRole("button", { name: "Try again" }));
    expect(backend.callsTo("download_update")).toEqual([{ version: "0.5.0" }]);
  });

  test("a download that can't start is a toast, and the button works again", async () => {
    backend.fail("download_update", { code: "UNSUPPORTED_OPERATION", message: "Another version is out." });
    const { user } = await openCard();
    await user.click(card().getByRole("button", { name: "Update" }));
    expect(await screen.findByText(/Another version is out/)).toBeInTheDocument();
    expect(card().getByRole("button", { name: "Update" })).toBeEnabled();
  });

  test("skipping takes the chip away and moves the focus to Settings", async () => {
    backend.reply("skip_update", makeUpdateStatus({ skipped: true }));
    const { user } = await openCard();
    await user.click(card().getByRole("button", { name: "Skip this version" }));
    expect(backend.callsTo("skip_update")).toEqual([{ version: "0.5.0" }]);
    await waitFor(() => expect(nav().queryByRole("button", { name: /^Update/ })).not.toBeInTheDocument());
    await waitFor(() => expect(nav().getByRole("link", { name: "Settings" })).toHaveFocus());
  });

  test("an installation that can't replace itself only leads to the release page", async () => {
    backend.reply("open_update_release", null);
    const { user } = await openCard({ install: "manual" });
    expect(card().getByText(/with the package from the release page/)).toBeInTheDocument();
    expect(card().queryByRole("button", { name: "Update" })).not.toBeInTheDocument();
    await user.click(card().getByRole("button", { name: "Open release page" }));
    expect(backend.callsTo("open_update_release")).toHaveLength(1);
    expect(backend.callsTo("download_update")).toHaveLength(0);
    expect(card().getByRole("status")).toHaveTextContent("Available. You have 0.4.0.");
  });
});
