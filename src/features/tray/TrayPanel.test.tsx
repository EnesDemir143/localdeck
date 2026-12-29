import { afterEach, describe, expect, test } from "bun:test";
import { act, screen, waitFor, within } from "@testing-library/react";
import { backend } from "@/test/backend";
import { FIXTURE_NOW, makeCommand, makeProject, makeRunningProject, makeSnapshot } from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import { RUNTIME_UPDATED_EVENT } from "@/lib/tauri";
import type { Project } from "@/types";
import { TrayPanel } from "./TrayPanel";

const running = (id: number, name: string, overrides: Partial<Project> = {}) =>
  makeRunningProject({ id, name, ...overrides });
const startable = (id: number, name: string, overrides: Partial<Project> = {}) =>
  makeProject({ id, name, primaryCommand: makeCommand(), ...overrides });

function setVisibility(state: DocumentVisibilityState) {
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
  act(() => void document.dispatchEvent(new Event("visibilitychange")));
}

afterEach(() => {
  // Back to the DOM's own getter.
  Reflect.deleteProperty(document, "visibilityState");
});

/** Renders the panel the way it starts: nothing in the store until the backend answers. */
async function open(projects: Project[]) {
  backend.reply("get_snapshot", makeSnapshot({ projects }));
  backend.reply("hide_tray_panel", null);
  backend.reply("show_main_window", null);
  const view = renderWithProviders(<TrayPanel />, { snapshot: null });
  await waitFor(() => expect(section("Running")).toBeInTheDocument());
  if (projects.length > 0) await screen.findAllByRole("listitem");
  return view;
}

const section = (name: string) => screen.getByRole("region", { name });
const names = (region: string) =>
  within(section(region))
    .getAllByRole("listitem")
    .map((row) => within(row).getAllByRole("button")[0].textContent);

describe("what the panel lists", () => {
  test("running projects by name with their ports; ignored ones stay out", async () => {
    await open([
      running(1, "Zeta", { ports: [3000, 4000, 5000] }),
      running(2, "alpha", { runtimeStatus: "partial", ports: [] }),
      running(3, "Hidden", { ignored: true }),
      makeProject({ id: 4, name: "Stopped" }),
    ]);
    expect(names("Running")).toEqual(["alpha", "Zeta"]);
    const [alpha, zeta] = within(section("Running")).getAllByRole("listitem");
    expect(alpha).toHaveTextContent("Partial");
    expect(zeta).toHaveTextContent("3000");
    expect(zeta).not.toHaveTextContent("4000");
    expect(screen.queryByRole("region", { name: "Start" })).not.toBeInTheDocument();
  });

  test("stopped projects with a start command can be started, favourites first", async () => {
    await open([
      ...["Echo", "Delta", "Charlie", "Bravo"].map((name, index) => startable(index + 1, name)),
      startable(9, "Zulu", { favorite: true }),
      startable(10, "Ignored", { ignored: true }),
      makeProject({ id: 11, name: "No command" }),
    ]);
    expect(screen.getByText("Nothing is running.")).toBeInTheDocument();
    expect(names("Start")).toEqual(["Zulu", "Bravo", "Charlie", "Delta"]);
  });
});

describe("actions", () => {
  test("a row opens the project in the main window; the footer opens it as it was", async () => {
    const { user } = await open([running(7, "Alpha")]);
    await user.click(screen.getByRole("button", { name: "Alpha" }));
    await user.click(screen.getByRole("button", { name: "Open LocalDeck" }));
    expect(backend.callsTo("show_main_window")).toEqual([{ projectId: 7 }, { projectId: null }]);
  });

  test("opening the URL closes the panel, but not when it failed", async () => {
    const { user } = await open([running(7, "Alpha")]);
    backend.fail("open_project_url", { code: "PROCESS_NOT_FOUND", message: "The URL is gone" });
    await user.click(screen.getByRole("button", { name: "Open Alpha" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Alpha: The URL is gone");
    expect(backend.callsTo("hide_tray_panel")).toHaveLength(0);

    backend.reply("open_project_url", null);
    await user.click(screen.getByRole("button", { name: "Open Alpha" }));
    await waitFor(() => expect(backend.callsTo("hide_tray_panel")).toHaveLength(1));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  test("a stop that couldn't signal every process says so", async () => {
    const { user } = await open([running(7, "Alpha")]);
    backend.reply("stop_project", {
      signaled: [1],
      failed: [{ pid: 2, error: { code: "PROCESS_PERMISSION_DENIED", message: "Not permitted to signal PID 2" } }],
    });
    await user.click(screen.getByRole("button", { name: "Stop Alpha" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Alpha: Not permitted to signal PID 2");
  });

  test("a row says what is happening to its project until that is done, whatever other rows do", async () => {
    const { user } = await open([running(7, "Alpha"), running(8, "Bravo")]);
    const restart = Promise.withResolvers<void>();
    backend.handle("restart_project", () => restart.promise);
    backend.reply("stop_project", { signaled: [1], failed: [] });
    await user.click(screen.getByRole("button", { name: "Restart Alpha" }));
    expect(screen.getByRole("status")).toHaveTextContent("Restarting…");
    expect(screen.queryByRole("button", { name: "Stop Alpha" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Stop Bravo" }));
    expect(await screen.findByRole("button", { name: "Stop Bravo" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Restarting…");

    restart.resolve();
    expect(await screen.findByRole("button", { name: "Stop Alpha" })).toBeInTheDocument();
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });
});

describe("menu keys", () => {
  test("arrows walk the rows and wrap around, also from a quick action; Esc closes", async () => {
    const { user } = await open([running(1, "Alpha"), running(2, "Bravo")]);
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("button", { name: "Alpha" })).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Open Alpha" })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("button", { name: "Bravo" })).toHaveFocus();
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(screen.getByRole("button", { name: "Quit LocalDeck" })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("button", { name: "Alpha" })).toHaveFocus();

    await user.keyboard("{Escape}");
    expect(backend.callsTo("hide_tray_panel")).toHaveLength(1);
  });
});

describe("live data", () => {
  test("follows updates only while on screen and catches up when it opens again", async () => {
    await open([running(1, "Alpha")]);
    await waitFor(() => expect(backend.listenerCount(RUNTIME_UPDATED_EVENT)).toBe(1));

    setVisibility("hidden");
    await waitFor(() => expect(backend.listenerCount(RUNTIME_UPDATED_EVENT)).toBe(0));

    backend.reply(
      "get_snapshot",
      makeSnapshot({ projects: [running(2, "Bravo")], updatedAt: FIXTURE_NOW + 60_000 }),
    );
    setVisibility("visible");
    expect(await screen.findByRole("button", { name: "Bravo" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Alpha" })).not.toBeInTheDocument();
    expect(backend.listenerCount(RUNTIME_UPDATED_EVENT)).toBe(1);
  });

  test("every opening starts clean: nothing focused, no failure from last time", async () => {
    const { user } = await open([running(1, "Alpha")]);
    backend.fail("stop_project", { code: "PROCESS_NOT_FOUND", message: "No such process" });
    await user.click(screen.getByRole("button", { name: "Stop Alpha" }));
    expect(await screen.findByRole("alert")).toBeInTheDocument();
    await user.keyboard("{ArrowDown}");
    expect(document.body).not.toHaveFocus();

    setVisibility("hidden");
    setVisibility("visible");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(document.body).toHaveFocus();
  });
});
