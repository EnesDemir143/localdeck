import { afterEach, beforeEach, describe, expect, test } from "bun:test";
import { act, screen, waitFor, within } from "@testing-library/react";
import { backend } from "@/test/backend";
import {
  FIXTURE_NOW,
  makeCommand,
  makePort,
  makeProject,
  makeRunningProject,
  makeSnapshot,
  makeTunnel,
  makeTunnels,
} from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import { RUNTIME_UPDATED_EVENT } from "@/lib/tauri";
import { useRuntimeStore } from "@/stores/runtime-store";
import type { PortInfo, Project, Tunnel } from "@/types";
import { TrayPanel } from "./TrayPanel";

const running = (id: number, name: string, overrides: Partial<Project> = {}) =>
  makeRunningProject({ id, name, ...overrides });
const startable = (id: number, name: string, overrides: Partial<Project> = {}) =>
  makeProject({ id, name, primaryCommand: makeCommand(), ...overrides });
const postgres = makePort({ port: 5432, processes: [{ pid: 9, name: "postgres", startedAt: 77 }] });
const ownedBy = (projectId: number, port: number) =>
  makePort({ port, projectId, ownership: "assigned", isHttp: true, url: `http://localhost:${port}` });
const named = (overrides: Partial<Tunnel> = {}) =>
  makeTunnel({
    id: "named:1",
    provider: "cloudflareNamed",
    name: "plane",
    localPort: null,
    routes: [{ url: "https://plane.example.com", service: "http://localhost:8080", localPort: 8080 }],
    ...overrides,
  });

function setVisibility(state: DocumentVisibilityState) {
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
  act(() => void document.dispatchEvent(new Event("visibilitychange")));
}

beforeEach(() => localStorage.clear());
afterEach(() => {
  // Back to the DOM's own getter.
  Reflect.deleteProperty(document, "visibilityState");
});

interface Content {
  projects?: Project[];
  ports?: PortInfo[];
  tunnels?: Tunnel[];
}

const snapshotOf = ({ projects = [], ports = [], tunnels = [] }: Content, updatedAt = FIXTURE_NOW) =>
  makeSnapshot({ projects, ports, tunnels: makeTunnels({ tunnels }), updatedAt });

/** Renders the panel the way it starts: nothing in the store until the backend answers. */
async function open(content: Content) {
  backend.reply("get_snapshot", snapshotOf(content));
  for (const command of [
    "hide_tray_panel",
    "show_main_window",
    "show_main_page",
    "refresh_tunnels",
    "terminate_process",
    "stop_tunnel",
    "run_named_tunnel",
    "quit_app",
  ]) {
    backend.reply(command, null);
  }
  backend.reply("stop_project", { signaled: [1], failed: [] });
  const view = renderWithProviders(<TrayPanel />, { snapshot: null });
  await waitFor(() => expect(useRuntimeStore.getState().status).toBe("ready"));
  return view;
}

const sections = () => screen.queryAllByRole("region").map((region) => region.getAttribute("aria-label"));
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const field = () => screen.getByRole("textbox", { name: "Search projects, ports and tunnels" });
const rowOf = (name: string | RegExp) => within(button(name).closest("li") as HTMLElement);

describe("what the panel lists", () => {
  test("only sections that have rows, and how many rows there are", async () => {
    await open({
      projects: [running(1, "Zeta", { ports: [3000, 4000] }), running(2, "alpha", { runtimeStatus: "partial" })],
      ports: [postgres],
    });
    expect(sections()).toEqual(["Running", "Other ports"]);
    expect(rowOf("alpha").getByText("Partial")).toBeInTheDocument();
    expect(rowOf("Zeta").getByText("3000")).toBeInTheDocument();
    expect(screen.getByText("3")).toBeInTheDocument();
  });

  test("the search goes across projects, ports and tunnels", async () => {
    const { user } = await open({
      projects: [running(1, "Shop"), startable(2, "Postcards")],
      ports: [ownedBy(1, 3000), postgres],
      tunnels: [named({ name: "post-office" }), makeTunnel()],
    });
    await user.type(field(), "post");
    expect(sections()).toEqual(["Other ports", "Tunnels", "Start"]);
    expect(button("post-office")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: ":3000" })).not.toBeInTheDocument();
    await user.type(field(), "zzz");
    expect(screen.getByText("Nothing matches “postzzz”.")).toBeInTheDocument();
  });

  test("a project opens up to its ports, which can be opened but not terminated there", async () => {
    const { user } = await open({ projects: [running(1, "Shop")], ports: [ownedBy(1, 3000)] });
    backend.reply("open_port_url", null);
    expect(screen.queryByRole("button", { name: /^:3000/ })).not.toBeInTheDocument();
    const chevron = button("Ports of Shop");
    await user.click(chevron);
    expect(chevron).toHaveAttribute("aria-expanded", "true");
    expect(button(/^:3000/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Terminate/ })).not.toBeInTheDocument();

    await user.click(button("Open :3000"));
    expect(backend.callsTo("open_port_url")).toEqual([{ portId: "tcp:3000" }]);
    await waitFor(() => expect(backend.callsTo("hide_tray_panel")).toHaveLength(1));

    await user.click(chevron);
    expect(screen.queryByRole("button", { name: /^:3000/ })).not.toBeInTheDocument();
  });
});

describe("views", () => {
  const content = { projects: [running(1, "Shop")], ports: [postgres, ownedBy(1, 3000)] };

  test("the list of all ports is remembered for the next launch", async () => {
    const { user, unmount } = await open(content);
    await user.click(button("Show All Ports"));
    expect(sections()).toEqual(["Ports"]);
    expect(rowOf(/^:3000/).getByText("Shop")).toBeInTheDocument();
    unmount();

    await open(content);
    expect(sections()).toEqual(["Ports"]);
  });

  test("works without storage", async () => {
    const storage = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
    Object.defineProperty(globalThis, "localStorage", {
      configurable: true,
      get: () => {
        throw new Error("denied");
      },
    });
    try {
      const { user } = await open(content);
      await user.click(button("Show All Ports"));
      expect(sections()).toEqual(["Ports"]);
    } finally {
      if (storage) Object.defineProperty(globalThis, "localStorage", storage);
    }
  });
});

describe("project actions", () => {
  test("a row opens the project in the main window; the footer opens it as it was", async () => {
    const { user } = await open({ projects: [running(7, "Alpha")] });
    await user.click(button("Alpha"));
    await user.click(button("Open LocalDeck"));
    expect(backend.callsTo("show_main_window")).toEqual([{ projectId: 7 }, { projectId: null }]);
  });

  test("opening the URL closes the panel, but not when it failed", async () => {
    const { user } = await open({ projects: [running(7, "Alpha")] });
    backend.fail("open_project_url", { code: "PROCESS_NOT_FOUND", message: "The URL is gone" });
    await user.click(button("Open Alpha"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Alpha: The URL is gone");
    expect(backend.callsTo("hide_tray_panel")).toHaveLength(0);

    backend.reply("open_project_url", null);
    await user.click(button("Open Alpha"));
    await waitFor(() => expect(backend.callsTo("hide_tray_panel")).toHaveLength(1));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  test("a row says what is happening to its project until that is done, whatever other rows do", async () => {
    const { user } = await open({ projects: [running(7, "Alpha"), running(8, "Bravo")] });
    const restart = Promise.withResolvers<void>();
    backend.handle("restart_project", () => restart.promise);
    await user.click(button("Restart Alpha"));
    expect(rowOf("Alpha").getByRole("status")).toHaveTextContent("Restarting…");
    expect(screen.queryByRole("button", { name: "Stop Alpha" })).not.toBeInTheDocument();

    await user.click(button("Stop Bravo"));
    expect(await screen.findByRole("button", { name: "Stop Bravo" })).toBeInTheDocument();
    expect(rowOf("Alpha").getByRole("status")).toHaveTextContent("Restarting…");

    restart.resolve();
    expect(await screen.findByRole("button", { name: "Stop Alpha" })).toBeInTheDocument();
  });
});

describe("questions in place", () => {
  test("terminating asks first, can be cancelled, and passes the process that was asked about", async () => {
    const { user } = await open({ ports: [postgres] });
    await user.click(button("Terminate postgres on :5432"));
    expect(screen.getByRole("group", { name: "Terminate postgres on :5432?" })).toBeInTheDocument();
    expect(button("Cancel")).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("group", { name: /^Terminate/ })).not.toBeInTheDocument();
    expect(button(/^:5432/)).toHaveFocus();
    expect(backend.callsTo("terminate_process")).toHaveLength(0);

    await user.click(button("Terminate postgres on :5432"));
    await user.click(button("Terminate"));
    expect(backend.callsTo("terminate_process")).toEqual([{ pid: 9, startedAt: 77 }]);
    expect(backend.callsTo("force_kill_process")).toHaveLength(0);
  });

  test("another process that took the port over has to be asked about again", async () => {
    const { user } = await open({ ports: [postgres] });
    await user.click(button("Terminate postgres on :5432"));
    const successor = { ...postgres, processes: [{ pid: 10, name: "postgres", startedAt: 99 }] };
    act(() => backend.emit(RUNTIME_UPDATED_EVENT, snapshotOf({ ports: [successor] }, FIXTURE_NOW + 1)));
    expect(screen.queryByRole("button", { name: "Terminate" })).not.toBeInTheDocument();
  });

  test("a port with several or hidden owners can't be terminated", async () => {
    await open({
      ports: [
        makePort({
          port: 80,
          ownership: "ambiguous",
          processes: [
            { pid: 1, name: "nginx", startedAt: null },
            { pid: 2, name: "nginx", startedAt: null },
          ],
        }),
        makePort({ port: 88, ownerVisible: false, processes: [] }),
      ],
    });
    expect(button(":88 Owner not visible")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Terminate/ })).not.toBeInTheDocument();
  });

  test("stopping all asks with the number of projects, also those a search hides, and reports each failure", async () => {
    const { user } = await open({
      projects: [running(1, "Alpha"), running(2, "Bravo"), running(3, "Charlie"), running(4, "Mine", { ignored: true })],
    });
    backend.handle("stop_project", (args) =>
      args?.projectId === 1
        ? { signaled: [1], failed: [] }
        : {
            signaled: [],
            failed: [{ pid: 2, error: { code: "PROCESS_PERMISSION_DENIED", message: "Not permitted" } }],
          },
    );
    await user.type(field(), "alpha");
    await user.click(button("Stop All Projects"));
    expect(screen.getByText("Stop 3 projects?")).toBeInTheDocument();
    expect(backend.callsTo("stop_project")).toHaveLength(0);

    await user.click(button("Stop"));
    expect(backend.callsTo("stop_project")).toEqual([{ projectId: 1 }, { projectId: 2 }, { projectId: 3 }]);
    const alert = await screen.findByRole("alert");
    await waitFor(() => expect(alert).toHaveTextContent("Charlie: Not permitted"));
    expect(alert).toHaveTextContent("Bravo: Not permitted");
  });
});

describe("tunnels", () => {
  test("what runs on a remote is not listed as if it were here", async () => {
    await open({ tunnels: [makeTunnel({ id: "share:9", remoteId: 1, name: "on-box" }), named({ name: "here" })] });
    expect(screen.getByText("here")).toBeInTheDocument();
    expect(screen.queryByText("on-box")).not.toBeInTheDocument();
  });

  test("only one started outside LocalDeck asks before it stops", async () => {
    const { user } = await open({ tunnels: [makeTunnel(), named({ managed: false })] });
    await user.click(button("Stop :3000"));
    expect(backend.callsTo("stop_tunnel")).toEqual([{ tunnelId: "share:1" }]);

    await user.click(button("Stop plane"));
    expect(backend.callsTo("stop_tunnel")).toHaveLength(1);
    expect(screen.getByText("Started outside LocalDeck")).toBeInTheDocument();
    await user.click(button("Stop"));
    expect(backend.callsTo("stop_tunnel")).toEqual([{ tunnelId: "share:1" }, { tunnelId: "named:1" }]);
  });

  test("says who can reach it, and offers only an address that answers", async () => {
    await open({
      tunnels: [makeTunnel({ reach: "tailnet" }), named({ status: "connecting" })],
    });
    expect(rowOf(":3000").getByText("Tailnet only")).toBeInTheDocument();
    expect(button("Open :3000")).toBeInTheDocument();
    expect(rowOf("plane").getByText("Connecting…")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open plane" })).not.toBeInTheDocument();
  });

  test("a stopped named one can be run, unless another machine runs it", async () => {
    const idle = { status: "stopped", canStart: true, canStop: false, managed: false } as const;
    const { user } = await open({
      tunnels: [named(idle), named({ ...idle, id: "named:2", name: "office", runsElsewhere: true })],
    });
    expect(rowOf("office").getByText("Running on another machine")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Run office" })).not.toBeInTheDocument();
    await user.click(button("Run plane"));
    expect(backend.callsTo("run_named_tunnel")).toEqual([{ tunnelId: "named:1", evenIfElsewhere: false }]);
  });
});

describe("keys", () => {
  test("arrows walk from the search field through the rows and around, also from a quick action", async () => {
    const { user } = await open({ projects: [running(1, "Alpha"), running(2, "Bravo")] });
    expect(field()).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(button("Alpha")).toHaveFocus();
    await user.tab();
    expect(button("Open Alpha")).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(button("Bravo")).toHaveFocus();
    await user.keyboard("{ArrowUp}{ArrowUp}{ArrowUp}");
    expect(button("Quit LocalDeck")).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(field()).toHaveFocus();
  });

  test("arrows pass over a command that can't run", async () => {
    const { user } = await open({});
    await user.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}");
    expect(button("Stop All Projects")).toBeDisabled();
    expect(button("Open LocalDeck")).toHaveFocus();
  });

  test("Esc cancels a question, then clears the search, then closes", async () => {
    const { user } = await open({ ports: [postgres] });
    await user.type(field(), "post");
    await user.click(button("Terminate postgres on :5432"));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    expect(field()).toHaveValue("post");
    await user.keyboard("{Escape}");
    expect(field()).toHaveValue("");
    expect(backend.callsTo("hide_tray_panel")).toHaveLength(0);
    await user.keyboard("{Escape}");
    expect(backend.callsTo("hide_tray_panel")).toHaveLength(1);
  });

  test("each shortcut works from the search field, once, also when it is held down", async () => {
    const { user } = await open({ projects: [running(1, "Alpha")], ports: [postgres] });
    const before = backend.callsTo("refresh_tunnels").length;
    const snapshots = backend.callsTo("get_snapshot").length;
    await user.keyboard("{Meta>}{r>3/}{/Meta}");
    expect(backend.callsTo("refresh_tunnels").slice(before)).toEqual([{ account: false }]);
    await waitFor(() => expect(backend.callsTo("get_snapshot")).toHaveLength(snapshots + 1));

    await user.keyboard("{Meta>}o,q{/Meta}");
    expect(backend.callsTo("show_main_window")).toEqual([{ projectId: null }]);
    expect(backend.callsTo("show_main_page")).toEqual([{ page: "settings" }]);
    expect(backend.callsTo("quit_app")).toHaveLength(1);

    await user.keyboard("{Meta>}t{/Meta}");
    expect(sections()).toEqual(["Ports"]);

    await user.keyboard("{Meta>}{k>3/}{/Meta}");
    expect(screen.getByText("Stop 1 project?")).toBeInTheDocument();
    expect(backend.callsTo("stop_project")).toHaveLength(0);
    expect(field()).toHaveValue("");
  });
});

describe("live data", () => {
  test("follows updates only while on screen, and catches up and looks at the tunnels when it opens again", async () => {
    await open({ projects: [running(1, "Alpha")] });
    await waitFor(() => expect(backend.listenerCount(RUNTIME_UPDATED_EVENT)).toBe(1));
    expect(backend.callsTo("refresh_tunnels")).toEqual([{ account: false }]);

    setVisibility("hidden");
    await waitFor(() => expect(backend.listenerCount(RUNTIME_UPDATED_EVENT)).toBe(0));

    backend.reply("get_snapshot", snapshotOf({ projects: [running(2, "Bravo")] }, FIXTURE_NOW + 60_000));
    setVisibility("visible");
    expect(await screen.findByRole("button", { name: "Bravo" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Alpha" })).not.toBeInTheDocument();
    expect(backend.listenerCount(RUNTIME_UPDATED_EVENT)).toBe(1);
    expect(backend.callsTo("refresh_tunnels")).toHaveLength(2);
  });

  test("every opening starts clean: search focused and empty, no question, no failure", async () => {
    const { user } = await open({ projects: [running(1, "Alpha")], ports: [postgres] });
    backend.fail("stop_project", { code: "PROCESS_NOT_FOUND", message: "No such process" });
    await user.click(button("Stop Alpha"));
    expect(await screen.findByRole("alert")).toBeInTheDocument();
    await user.type(field(), "post");
    await user.click(button("Terminate postgres on :5432"));

    setVisibility("hidden");
    setVisibility("visible");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    expect(field()).toHaveValue("");
    expect(field()).toHaveFocus();
  });
});
