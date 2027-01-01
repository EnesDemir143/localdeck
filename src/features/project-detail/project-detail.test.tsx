import { beforeAll, describe, expect, test } from "bun:test";
import { act, screen, waitFor, within } from "@testing-library/react";
import { Profiler } from "react";
import { Route, Routes } from "react-router";
import { backend } from "@/test/backend";
import {
  makeActivity,
  makeAttention,
  makeCommand,
  makeComponent,
  makePort,
  makeProcess,
  makeProject,
  makeRunningProject,
  makeSnapshot,
  makeTunnel,
  makeTunnels,
} from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import { selectPortsForProject, useRuntimeStore } from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";
import type { PortInfo, Project } from "@/types";
import { PortsSection } from "./ports-section";
import { ProjectDetailPage } from "./ProjectDetailPage";

// Radix Select / DropdownMenu poke at pointer-capture and scrolling APIs happy-dom lacks.
beforeAll(() => {
  const proto = Element.prototype as unknown as Record<string, unknown>;
  proto.hasPointerCapture ??= () => false;
  proto.setPointerCapture ??= () => {};
  proto.releasePointerCapture ??= () => {};
  proto.scrollIntoView ??= () => {};
});

async function setup(
  project: Project,
  ports: PortInfo[] = [],
  route = `/projects/${project.id}`,
  toaster = false,
) {
  backend.reply("list_editors", []);
  const view = renderWithProviders(
    <Routes>
      <Route path="/" element={<p>Projects home</p>} />
      <Route path="/activity" element={<p>Activity page</p>} />
      <Route path="projects/:projectId" element={<ProjectDetailPage />} />
    </Routes>,
    { route, snapshot: makeSnapshot({ projects: [project], ports }), toaster },
  );
  // Let the editor list resolve inside act() so nothing updates outside of it later.
  await act(async () => {});
  return view;
}

const web = makeComponent({ id: "web", key: "web", name: "Frontend", kind: "web", ports: [3000], rootPid: 100 });
const api = makeComponent({
  id: "api",
  key: "api",
  name: "API",
  kind: "api",
  detectedKind: "api",
  technology: "Express",
  rootPid: 200,
  ports: [4000],
  origin: "localDeckManaged",
  command: "node server.js",
});

const rootProc = makeProcess({ pid: 100, name: "bun", componentId: "web", depth: 0, args: ["bun", "run", "dev"] });
const childProc = makeProcess({ pid: 101, parentPid: 100, name: "vite", componentId: "web", depth: 1, args: ["node", "vite"] });
const apiProc = makeProcess({ pid: 200, name: "node", componentId: "api", depth: 0, args: ["node", "server.js"] });

function runningProject(overrides: Partial<Project> = {}): Project {
  return makeRunningProject({
    id: 1,
    name: "LocalDeck",
    components: [web, api],
    processes: [rootProc, childProc, apiProc],
    ports: [3000, 4000],
    ...overrides,
  });
}

const httpPort = makePort({
  id: "tcp:3000",
  port: 3000,
  ownership: "assigned",
  projectId: 1,
  componentId: "web",
  http: "confirmed",
  isHttp: true,
  url: "http://localhost:3000",
});
const tcpPort = makePort({
  id: "tcp:4000",
  port: 4000,
  ownership: "shared",
  projectId: 1,
  componentId: null,
  processes: [{ pid: 200, name: "node", startedAt: 1 }],
});

describe("rendering", () => {
  test("shows header, components and owned ports", async () => {
    await setup(runningProject(), [httpPort, tcpPort]);

    expect(screen.getByRole("heading", { level: 1, name: "LocalDeck" })).toBeInTheDocument();
    expect(within(screen.getByRole("banner")).getByText("Running")).toBeInTheDocument();
    expect(screen.getByText(/Git root/)).toBeInTheDocument();

    const components = within(screen.getByRole("region", { name: "Components" }));
    expect(components.getByText("Frontend")).toBeInTheDocument();
    expect(components.getByText("Express")).toBeInTheDocument();
    expect(components.getByText("External")).toBeInTheDocument();
    expect(components.getByText("Managed by LocalDeck")).toBeInTheDocument();
    expect(components.getByText("node server.js")).toBeInTheDocument();

    const [http, tcp] = within(screen.getByRole("region", { name: "Ports" })).getAllByRole("listitem");
    expect(http).toHaveTextContent("localhost:3000");
    expect(http).toHaveTextContent("node · Frontend");
    expect(tcp).toHaveTextContent(":4000");
    expect(tcp).toHaveTextContent("node · Several components");
    expect(tcp).toHaveTextContent("TCP");
  });

  test("never shows numeric confidence and lists recent activity newest first", async () => {
    await setup(
      runningProject({
        recentActivity: [
          makeActivity({ id: 2, message: "Port 3000 opened", createdAt: 2_000_000_000_000 }),
          makeActivity({ id: 1, message: "LocalDeck started", createdAt: 1_999_999_000_000 }),
        ],
      }),
    );
    expect(screen.queryByText(/confidence/i)).not.toBeInTheDocument();
    const items = within(screen.getByRole("region", { name: "Recent activity" })).getAllByRole("listitem");
    expect(items.map((item) => item.textContent)).toEqual([
      expect.stringContaining("Port 3000 opened"),
      expect.stringContaining("LocalDeck started"),
    ]);
  });

  test("an empty activity list says so", async () => {
    await setup(runningProject());
    expect(screen.getByText("No activity yet")).toBeInTheDocument();
  });

  test("only the latest events are listed; the rest is on the activity page, for this project", async () => {
    const recentActivity = Array.from({ length: 6 }, (_, index) => makeActivity({ id: index, message: `Event ${index}` }));
    const { user } = await setup(runningProject({ recentActivity }));
    const section = within(screen.getByRole("region", { name: "Recent activity" }));
    expect(section.getAllByRole("listitem")).toHaveLength(5);
    await user.click(section.getByRole("button", { name: "Show all" }));
    expect(screen.getByText("Activity page")).toBeInTheDocument();
    expect(useUiStore.getState().activityProjectId).toBe(1);
  });

  test("a port opens its HTTP endpoint; a non-HTTP port offers nothing to open", async () => {
    backend.reply("open_port_url", undefined);
    const { user } = await setup(runningProject(), [httpPort, tcpPort]);
    const ports = within(screen.getByRole("region", { name: "Ports" }));
    expect(ports.queryByRole("button", { name: /4000/ })).not.toBeInTheDocument();
    await user.click(ports.getByRole("button", { name: "localhost:3000" }));
    await user.click(ports.getByRole("button", { name: "Open http://localhost:3000" }));
    expect(backend.callsTo("open_port_url")).toEqual([{ portId: "tcp:3000" }, { portId: "tcp:3000" }]);
  });

  test("an HTTP port can be shared, and its shares are listed under it", async () => {
    await setup(runningProject(), [httpPort, tcpPort]);
    const ports = within(screen.getByRole("region", { name: "Ports" }));
    expect(ports.getAllByRole("button", { name: /^Share…/ })).toHaveLength(1);
    act(() =>
      useRuntimeStore.getState().setSnapshot(
        makeSnapshot({
          projects: [runningProject()],
          ports: [httpPort, tcpPort],
          tunnels: makeTunnels({ tunnels: [makeTunnel()] }),
        }),
      ),
    );
    const row = ports.getAllByRole("listitem")[0];
    expect(within(row).getByRole("button", { name: "quick-fox.trycloudflare.com" })).toBeInTheDocument();
  });

  test("a snapshot that changes nothing renders nothing again", async () => {
    const snapshot = makeSnapshot({
      projects: [runningProject()],
      ports: [httpPort, tcpPort],
      tunnels: makeTunnels({ tunnels: [makeTunnel()] }),
    });
    const components = [web, api];
    let renders = 0;
    function Ports() {
      return <PortsSection ports={useRuntimeStore(selectPortsForProject(1))} components={components} />;
    }
    renderWithProviders(
      <Profiler id="ports" onRender={() => renders++}>
        <Ports />
      </Profiler>,
      { snapshot },
    );
    const before = renders;
    act(() => useRuntimeStore.getState().setSnapshot({ ...structuredClone(snapshot), updatedAt: snapshot.updatedAt + 2000 }));
    expect(renders).toBe(before);
  });

  test("not-found state for an unknown or malformed project id", async () => {
    const { unmount } = await setup(runningProject(), [], "/projects/99");
    expect(screen.getByRole("heading", { name: "Project not found" })).toBeInTheDocument();
    unmount();
    await setup(runningProject(), [], "/projects/abc");
    expect(screen.getByRole("heading", { name: "Project not found" })).toBeInTheDocument();
  });
});

describe("component type", () => {
  test("changing the type calls set_component_kind with the component key", async () => {
    backend.reply("set_component_kind", undefined);
    const { user } = await setup(runningProject());
    await user.click(screen.getByRole("combobox", { name: "Change type of API" }));
    await user.click(await screen.findByRole("option", { name: "Worker" }));
    await waitFor(() =>
      expect(backend.callsTo("set_component_kind")).toEqual([{ projectId: 1, componentKey: "api", kind: "worker" }]),
    );
  });

  test("a corrected component is marked and can go back to auto-detection", async () => {
    backend.reply("set_component_kind", undefined);
    const corrected = makeComponent({ ...api, kind: "worker", detectedKind: "api", kindOverridden: true });
    const { user } = await setup(runningProject({ components: [web, corrected] }));
    expect(screen.getByText("corrected")).toBeInTheDocument();
    await user.click(screen.getByRole("combobox", { name: "Change type of API" }));
    await user.click(await screen.findByRole("option", { name: "Auto (detected: API)" }));
    await waitFor(() =>
      expect(backend.callsTo("set_component_kind")).toEqual([{ projectId: 1, componentKey: "api", kind: null }]),
    );
  });

  test("offers all twelve kinds plus auto", async () => {
    const { user } = await setup(runningProject());
    await user.click(screen.getByRole("combobox", { name: "Change type of Frontend" }));
    expect(await screen.findAllByRole("option")).toHaveLength(13);
  });

  test("expanding a component shows only its own process tree", async () => {
    const { user } = await setup(runningProject());
    await user.click(screen.getByRole("button", { name: "Show processes of Frontend" }));
    const tree = within(screen.getByRole("list", { name: "Processes of Frontend" }));
    expect(tree.getByText("bun")).toBeInTheDocument();
    expect(tree.getByText("vite")).toBeInTheDocument();
    expect(tree.queryByText("node")).not.toBeInTheDocument();
  });
});

describe("stopped project", () => {
  const stopped = makeProject({ id: 1, name: "LocalDeck", primaryCommand: makeCommand() });

  test("offers Start, and nothing about ports, components or processes", async () => {
    backend.reply("start_project", undefined);
    const { user } = await setup(stopped);
    for (const name of ["Ports", "Components"]) {
      expect(screen.queryByRole("region", { name })).not.toBeInTheDocument();
    }
    expect(screen.queryByText(/^Processes/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Restart" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Stop" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Start" }));
    expect(backend.callsTo("start_project")).toEqual([{ projectId: 1, profileId: null, port: null }]);
  });

  test("Start is disabled with the reason when no command is configured", async () => {
    await setup(makeProject({ id: 1 }));
    const start = screen.getByRole("button", { name: "Start" });
    expect(start).toBeDisabled();
    expect(start).toHaveAccessibleDescription("No start command configured");
  });
});

describe("header actions", () => {
  test("running project offers Open, Restart and Stop but not Force Stop", async () => {
    backend.reply("stop_project", { signaled: [100], failed: [] });
    const { user } = await setup(runningProject());
    expect(screen.getByRole("button", { name: "Open" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Restart" })).toBeEnabled();
    expect(screen.queryByRole("button", { name: "Force Stop" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Start" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(backend.callsTo("stop_project")).toEqual([{ projectId: 1 }]));
  });

  test("Restart without a start command is disabled and says why", async () => {
    await setup(runningProject({ primaryCommand: null }));
    const restart = screen.getByRole("button", { name: "Restart" });
    expect(restart).toBeDisabled();
    expect(restart).toHaveAccessibleDescription("No start command configured");
  });

  test("Force Stop appears only while a stop is pending and needs confirmation", async () => {
    backend.reply("force_stop_project", { signaled: [100], failed: [] });
    const { user } = await setup(runningProject({ stopPending: true }));
    expect(screen.getByText("Stopping…")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Stop" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Force Stop" }));
    const dialog = screen.getByRole("alertdialog");
    expect(within(dialog).getByText("Force stop LocalDeck?")).toBeInTheDocument();
    expect(backend.callsTo("force_stop_project")).toHaveLength(0);

    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(backend.callsTo("force_stop_project")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Force Stop" }));
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Force Stop" }));
    await waitFor(() => expect(backend.callsTo("force_stop_project")).toEqual([{ projectId: 1 }]));
  });

  test("overflow menu lists the remaining actions, and Forget needs confirmation", async () => {
    backend.reply("forget_project", undefined);
    const { user } = await setup(makeProject({ id: 1, name: "LocalDeck" }));
    await user.click(screen.getByRole("button", { name: "More actions" }));
    expect(screen.getByRole("menuitem", { name: "Open Terminal" })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: "Project settings…" })).toBeInTheDocument();
    await user.click(screen.getByRole("menuitem", { name: "Forget" }));
    expect(backend.callsTo("forget_project")).toHaveLength(0);
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Forget" }));
    await waitFor(() => expect(backend.callsTo("forget_project")).toEqual([{ projectId: 1 }]));
  });
});

describe("a project that disappears while it is on screen", () => {
  test("leads back to the start page", async () => {
    await setup(runningProject());
    expect(screen.getByRole("heading", { level: 1, name: "LocalDeck" })).toBeInTheDocument();
    act(() => {
      useRuntimeStore.getState().setSnapshot(makeSnapshot({ projects: [], updatedAt: 2_000_000_000_000 }));
    });
    expect(screen.getByText("Projects home")).toBeInTheDocument();
  });
});

describe("a project without a start command", () => {
  test("offers the one LocalDeck suggests, a click away", async () => {
    const dev = { id: "pkg:dev", source: "packageJson", name: "dev", label: "bun run dev", detail: "vite" };
    backend.reply("list_project_scripts", { options: [dev], suggestedOption: "pkg:dev" });
    backend.reply("set_primary_command", undefined);
    const { user } = await setup(runningProject({ primaryCommand: null }));
    await user.click(screen.getByRole("button", { name: "Use bun run dev" }));
    expect(backend.callsTo("set_primary_command")).toEqual([{ projectId: 1, option: "pkg:dev" }]);
  });

  test("with one already there is nothing to suggest, so nothing is asked", async () => {
    await setup(runningProject());
    expect(backend.callsTo("list_project_scripts")).toHaveLength(0);
  });
});

describe("attention", () => {
  test("dismissible items can be dismissed; others have no button", async () => {
    backend.reply("dismiss_attention", undefined);
    const { user } = await setup(
      runningProject({
        attention: [
          makeAttention({ id: "port-conflict:3000", message: "Port 3000 is also used elsewhere" }),
          makeAttention({
            id: "failed:1",
            kind: "actionFailed",
            message: "Start failed",
            dismissible: true,
          }),
        ],
      }),
    );
    expect(screen.getByText("Port 3000 is also used elsewhere")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Dismiss" })).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(backend.callsTo("dismiss_attention")).toEqual([{ projectId: 1, attentionId: "failed:1" }]);
  });
});

describe("process diagnostics", () => {
  test("collapsed by default and expands on demand", async () => {
    const { user } = await setup(runningProject());
    const trigger = screen.getByRole("button", { name: "Processes (3)" });
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("table", { name: "" })).not.toBeInTheDocument();
    expect(screen.queryByRole("columnheader", { name: "PPID" })).not.toBeInTheDocument();

    await user.click(trigger);
    expect(screen.getByRole("columnheader", { name: "PPID" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Actions for vite (PID 101)" })).toBeInTheDocument();
  });

  test("Terminate is immediate and passes the start time", async () => {
    backend.reply("terminate_process", undefined);
    const { user } = await setup(runningProject());
    await user.click(screen.getByRole("button", { name: "Processes (3)" }));
    await user.click(screen.getByRole("button", { name: "Actions for vite (PID 101)" }));
    await user.click(screen.getByRole("menuitem", { name: "Terminate" }));
    await waitFor(() =>
      expect(backend.callsTo("terminate_process")).toEqual([{ pid: 101, startedAt: childProc.startedAt }]),
    );
  });

  test("Force Kill needs an explicit confirmation and explains the risk", async () => {
    backend.reply("force_kill_process", undefined);
    const { user } = await setup(runningProject());
    await user.click(screen.getByRole("button", { name: "Processes (3)" }));
    await user.click(screen.getByRole("button", { name: "Actions for vite (PID 101)" }));
    await user.click(screen.getByRole("menuitem", { name: "Force Kill…" }));

    const dialog = screen.getByRole("alertdialog");
    expect(within(dialog).getByText("Force kill vite (PID 101)?")).toBeInTheDocument();
    expect(within(dialog).getByText(/cannot catch or ignore it/)).toBeInTheDocument();
    expect(backend.callsTo("force_kill_process")).toHaveLength(0);

    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(backend.callsTo("force_kill_process")).toHaveLength(0);
    expect(backend.callsTo("terminate_process")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Actions for vite (PID 101)" }));
    await user.click(screen.getByRole("menuitem", { name: "Force Kill…" }));
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Force Kill" }));
    await waitFor(() =>
      expect(backend.callsTo("force_kill_process")).toEqual([{ pid: 101, startedAt: childProc.startedAt }]),
    );
  });

  test("Open working directory is disabled when the OS reported no cwd", async () => {
    const { user } = await setup(runningProject({ processes: [{ ...rootProc, cwd: null }, childProc, apiProc] }));
    await user.click(screen.getByRole("button", { name: "Processes (3)" }));
    await user.click(screen.getByRole("button", { name: "Actions for bun (PID 100)" }));
    expect(screen.getByRole("menuitem", { name: /Open working directory/ })).toHaveAttribute("aria-disabled", "true");
  });

  test("limited-access processes get an explanatory hint", async () => {
    const { user } = await setup(
      runningProject({ processes: [{ ...rootProc, accessLevel: "partial" }, childProc, apiProc] }),
    );
    await user.click(screen.getByRole("button", { name: "Processes (3)" }));
    expect(screen.getByText("Partial")).toBeInTheDocument();
    expect(screen.getByText(/limited access/)).toBeInTheDocument();
  });
});

describe("failures", () => {
  test("a structured backend error from an action shows a meaningful toast", async () => {
    backend.fail("terminate_process", {
      code: "PROCESS_PERMISSION_DENIED",
      message: "Operation not permitted for PID 101",
    });
    const { user } = await setup(runningProject(), [], "/projects/1", true);
    await user.click(screen.getByRole("button", { name: "Processes (3)" }));
    await user.click(screen.getByRole("button", { name: "Actions for vite (PID 101)" }));
    await user.click(screen.getByRole("menuitem", { name: "Terminate" }));
    expect(await screen.findByText("Permission denied")).toBeInTheDocument();
    expect(screen.getByText(/Operation not permitted for PID 101/)).toBeInTheDocument();
  });
});
