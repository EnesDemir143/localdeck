import { beforeEach, describe, expect, test } from "bun:test";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { useRemoteStore } from "@/stores/remote-store";
import { useUiStore } from "@/stores/ui-store";
import { backend } from "@/test/backend";
import {
  makeAvailability,
  makeCommand,
  makeContainer,
  makeControls,
  makeRemoteProject,
  makeRemoteSnapshot,
  makeTunnel,
  makeTunnels,
  makeSnapshot,
} from "@/test/fixtures";
import { heading, location, nav, reads, renderApp, rows, server, useRemoteApp } from "@/test/remote-app";
import type { ActionOutcome, Controls, RemoteProject } from "@/types";

useRemoteApp();

const WEB = { kind: "project", id: "/srv/web" };
const PAGE = "/remotes/1/projects/%2Fsrv%2Fweb";
/** Of something that rests. */
const resting = (overrides: Partial<Controls> = {}): Controls => {
  const not = makeAvailability({ available: false, reason: "It isn't running." });
  return makeControls({ start: makeAvailability(), stop: not, restart: not, forceStop: not, ...overrides });
};
const show = (project: Partial<RemoteProject>) =>
  (server.answers[1] = makeRemoteSnapshot({ projects: [makeRemoteProject(project)] }));
const stopped = (overrides: Partial<RemoteProject> = {}): Partial<RemoteProject> => ({
  status: "stopped",
  ports: [],
  url: null,
  processes: [],
  units: [],
  controls: resting(),
  primaryCommand: makeCommand(),
  ...overrides,
});

/** An answer the test gives when it wants to. */
function held<T>() {
  let give!: (value: T) => void;
  let refuse!: (reason: unknown) => void;
  const answer = new Promise<T>((resolve, reject) => {
    give = resolve;
    refuse = reject;
  });
  return { answer, give, refuse };
}

const actions = () => within(screen.getByRole("group", { name: "Project actions" }));
const more = async (user: UserEvent, item: string | RegExp) => {
  await user.click(actions().getByRole("button", { name: "More actions" }));
  await user.click(await screen.findByRole("menuitem", { name: item }));
};

describe("acting on a remote project", () => {
  test("Stop needs no question, shows Stopping… until the server was read again, then what it says", async () => {
    const outcome = held<ActionOutcome>();
    const look = held<unknown>();
    backend.handle("control_remote", () => outcome.answer);
    const user = renderApp(PAGE);
    await heading("web");
    const before = reads().length;
    await user.click(actions().getByRole("button", { name: "Stop" }));
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    expect(backend.callsTo("control_remote")).toEqual([{ remoteId: 1, target: WEB, action: "stop" }]);
    expect(screen.getAllByText("Stopping…")).toHaveLength(2);
    expect(rows()).toContain("web Stopping…");
    expect(actions().getByRole("button", { name: "Restart" })).toBeDisabled();

    server.answers[1] = () => look.answer;
    await act(async () => outcome.give({ result: "done", message: "web has stopped." }));
    expect(await screen.findByText("web has stopped.")).toBeInTheDocument();
    // The facts on screen are still the old ones.
    expect(actions().getByRole("button", { name: "Stop" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: /Stop waiting/ })).not.toBeInTheDocument();
    expect(reads()).toHaveLength(before + 1);

    await act(async () => look.give(makeRemoteSnapshot({ projects: [makeRemoteProject(stopped())] })));
    expect(actions().getByRole("button", { name: "Start" })).toBeEnabled();
    expect(screen.queryByText("Stopping…")).not.toBeInTheDocument();
  });

  test("a look that began before the action ended is not taken for its result", async () => {
    const outcome = held<ActionOutcome>();
    backend.handle("control_remote", () => outcome.answer);
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(actions().getByRole("button", { name: "Stop" }));
    const old = held<unknown>();
    server.answers[1] = () => old.answer;
    act(() => void useRemoteStore.getState().refresh(1));
    await act(async () => outcome.give({ result: "done", message: "web has stopped." }));
    show(stopped());
    await act(async () => old.give(makeRemoteSnapshot()));
    expect(await actions().findByRole("button", { name: "Start" })).toBeEnabled();
  });

  test("an unconfirmed outcome is never said to be done", async () => {
    backend.reply("control_remote", { result: "unconfirmed", message: "The connection was lost." });
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(actions().getByRole("button", { name: "Restart" }));
    const title = await screen.findByText("Not confirmed: Restart web");
    expect(title.closest("[data-sonner-toast]")).toHaveAttribute("data-type", "warning");
    expect(screen.getByText("The connection was lost.")).toBeInTheDocument();
    await waitFor(() => expect(actions().getByRole("button", { name: "Restart" })).toBeEnabled());
  });

  test("a failed look after an action keeps the last facts and says that they are old", async () => {
    backend.reply("control_remote", { result: "done", message: "web has stopped." });
    const user = renderApp(PAGE);
    await heading("web");
    server.answers[1] = () => {
      throw { code: "REMOTE_UNAVAILABLE", message: "Connection timed out" };
    };
    await user.click(actions().getByRole("button", { name: "Stop" }));
    expect(await screen.findByText(/may be out of date: Connection timed out/)).toBeInTheDocument();
    expect(actions().getByRole("button", { name: "Stop" })).toBeEnabled();
    expect(useRemoteStore.getState().pending).toEqual({});
  });

  test("a refused action says why, with the command that helps", async () => {
    backend.fail("control_remote", {
      code: "REMOTE_UNAVAILABLE",
      message: "The server's key has changed",
      context: { fixCommand: "ssh-keygen -R box" },
    });
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(actions().getByRole("button", { name: "Stop" }));
    expect(await screen.findByText("Stop web: The server's key has changed")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Copy command" }));
    expect(await navigator.clipboard.readText()).toBe("ssh-keygen -R box");
  });

  test("waiting can be given up, and then nothing is claimed", async () => {
    const outcome = held<ActionOutcome>();
    backend.handle("control_remote", () => outcome.answer);
    backend.handle("cancel_remote_action", () => {
      outcome.refuse({ code: "CANCELLED", message: "Cancelled" });
      return null;
    });
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(actions().getByRole("button", { name: "Stop" }));
    await user.click(screen.getByRole("button", { name: "Stop waiting for web" }));
    expect(backend.callsTo("cancel_remote_action")).toEqual([{ remoteId: 1, target: WEB }]);
    expect(await screen.findByText("Stopped waiting")).toBeInTheDocument();
    expect(screen.getByText("Stop web: it may still happen.")).toBeInTheDocument();
    await waitFor(() => expect(actions().getByRole("button", { name: "Stop" })).toBeEnabled());
  });

  test("waiting goes on when it can't be given up", async () => {
    backend.handle("control_remote", () => new Promise(() => {}));
    backend.fail("cancel_remote_action", { code: "INTERNAL", message: "No such action" });
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(actions().getByRole("button", { name: "Stop" }));
    await user.click(screen.getByRole("button", { name: "Stop waiting for web" }));
    expect(await screen.findByText(/No such action/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Stop waiting for web" })).toBeEnabled();
  });

  test("Force stop is apart, and asks first with the server's name", async () => {
    backend.reply("control_remote", { result: "done", message: "web was ended." });
    const user = renderApp(PAGE);
    await heading("web");
    expect(actions().queryByRole("button", { name: /force/i })).not.toBeInTheDocument();
    await more(user, "Force stop…");
    const question = within(await screen.findByRole("alertdialog", { name: "Force stop web on box?" }));
    expect(backend.callsTo("control_remote")).toEqual([]);
    await user.click(question.getByRole("button", { name: "Force stop" }));
    expect(backend.callsTo("control_remote")).toEqual([{ remoteId: 1, target: WEB, action: "forceStop" }]);
  });

  test("what can't be done is disabled, says why, and shows the command that changes it", async () => {
    const denied = makeAvailability({
      available: false,
      reason: "Services would end when you log out.",
      fixCommand: "loginctl enable-linger",
    });
    show(stopped({ controls: resting({ start: denied }) }));
    const user = renderApp(PAGE);
    await heading("web");
    const start = actions().getByRole("button", { name: "Start" });
    expect(start).toBeDisabled();
    expect(start).toHaveAccessibleDescription("Services would end when you log out.");
    const limits = within(screen.getByRole("list", { name: "What is limited for this project" }));
    expect(limits.getByRole("listitem")).toHaveTextContent("run on box:loginctl enable-linger");
    await user.click(limits.getByRole("button", { name: "Copy command" }));
    expect(await navigator.clipboard.readText()).toBe("loginctl enable-linger");
  });
});

describe("starting a remote project", () => {
  const profile = { id: "p1", name: "Web + API", commands: [makeCommand()] };

  test("as last time, with a profile, or on another port", async () => {
    backend.reply("start_remote_project", { result: "done", message: "web runs." });
    backend.reply("suggest_remote_free_port", 3001);
    show(stopped({ launchProfiles: [profile] }));
    const user = renderApp(PAGE);
    await heading("web");
    const idle = () => waitFor(() => expect(actions().getByRole("button", { name: "Start" })).toBeEnabled());

    await user.click(actions().getByRole("button", { name: "Start" }));
    await idle();
    await user.click(actions().getByRole("button", { name: "Start options" }));
    await user.click(await screen.findByRole("menuitem", { name: "Web + API" }));
    await idle();
    await user.click(actions().getByRole("button", { name: "Start options" }));
    await user.click(await screen.findByRole("menuitem", { name: "Web + API…" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Start on a free port" }));
    await waitFor(() => expect(dialog.getByRole("textbox", { name: "Port" })).toHaveValue("3001"));
    await user.click(dialog.getByRole("button", { name: "Start" }));

    const common = { remoteId: 1, projectId: "/srv/web" };
    await waitFor(() =>
      expect(backend.callsTo("start_remote_project")).toEqual([
        { ...common, profileId: null, port: null },
        { ...common, profileId: "p1", port: null },
        { ...common, profileId: "p1", port: 3001 },
      ]),
    );
    expect(backend.callsTo("suggest_remote_free_port")).toEqual([{ remoteId: 1, preferred: 3000 }]);
    expect(backend.callsTo("suggest_free_port")).toEqual([]);
  });

  test("the port dialog warns about what listens on the server, not on this machine", async () => {
    backend.reply("suggest_remote_free_port", 3001);
    server.answers[1] = makeRemoteSnapshot({ projects: [makeRemoteProject(stopped())] });
    const user = renderApp(PAGE);
    await heading("web");
    await more(user, "Start on a free port…");
    const field = await screen.findByRole("textbox", { name: "Port" });
    await waitFor(() => expect(field).toHaveValue("3001"));
    await user.clear(field);
    await user.type(field, "3000");
    expect(screen.getByText(/Port 3000 is already in use by node/)).toBeInTheDocument();
  });

  test("a profile can be started where there is no start command", async () => {
    show(
      stopped({
        primaryCommand: null,
        launchProfiles: [profile],
        controls: resting({ start: makeAvailability({ available: false, reason: "Choose a start command first." }) }),
      }),
    );
    const user = renderApp(PAGE);
    await heading("web");
    expect(actions().getByRole("button", { name: "Start" })).toBeDisabled();
    await user.click(actions().getByRole("button", { name: "Start options" }));
    expect(await screen.findByRole("menuitem", { name: "Web + API" })).not.toHaveAttribute("aria-disabled");
  });

  test("its start command and profiles come from its files on the server", async () => {
    backend.reply("list_remote_project_scripts", {
      packageManager: "bun",
      packageManagerDetected: true,
      options: [{ id: "pkg:dev", source: "packageJson", name: "dev", label: "bun run dev", detail: null }],
      primaryOption: null,
      suggestedOption: null,
    });
    backend.reply("set_remote_primary_command", null);
    backend.reply("set_remote_launch_profiles", null);
    show(stopped({ primaryCommand: null }));
    const user = renderApp(PAGE);
    await heading("web");
    expect(backend.callsTo("list_remote_project_scripts")).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Choose…" }));
    await user.click(await screen.findByRole("radio", { name: "bun run dev" }));
    expect(backend.callsTo("set_remote_primary_command")).toEqual([
      { remoteId: 1, projectId: "/srv/web", optionId: "pkg:dev" },
    ]);
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    await user.click(screen.getByRole("button", { name: "New profile" }));
    await user.type(await screen.findByRole("textbox", { name: "Name" }), "Dev");
    await user.click(await screen.findByRole("checkbox", { name: "bun run dev" }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(backend.callsTo("set_remote_launch_profiles")).toEqual([
        { remoteId: 1, projectId: "/srv/web", profiles: [{ name: "Dev", options: ["pkg:dev"] }] },
      ]),
    );
  });
});

describe("what the user decides about a remote project", () => {
  test("a pinned one moves to the top at once, and a new name is kept", async () => {
    backend.reply("set_remote_project_favorite", null);
    backend.reply("set_remote_project_name", null);
    const user = renderApp(PAGE);
    await heading("web");
    server.answers[1] = () => new Promise(() => {});
    await more(user, "Pin");
    expect(backend.callsTo("set_remote_project_favorite")).toEqual([
      { remoteId: 1, projectId: "/srv/web", favorite: true },
    ]);
    expect(await nav().findByRole("region", { name: "Pinned" })).toHaveTextContent("web");

    await more(user, "Project settings…");
    await user.type(await screen.findByRole("textbox", { name: "Display name" }), "Shop{Enter}");
    await heading("Shop");
    expect(backend.callsTo("set_remote_project_name")).toEqual([
      { remoteId: 1, projectId: "/srv/web", name: "Shop" },
    ]);
  });

  test("only a stopped one can be forgotten, after a question, and the page moves on", async () => {
    backend.reply("forget_remote_project", null);
    const other = makeRemoteProject({ id: "/srv/api", name: "api", rootPath: "/srv/api" });
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(actions().getByRole("button", { name: "More actions" }));
    expect(await screen.findByRole("menuitem", { name: /^Forget…/ })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Stop the project first")).toBeVisible();
    await user.keyboard("{Escape}");

    server.answers[1] = makeRemoteSnapshot({ projects: [other, makeRemoteProject(stopped())] });
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    await actions().findByRole("button", { name: "Start" });
    await more(user, "Forget…");
    const question = within(await screen.findByRole("alertdialog", { name: "Forget web?" }));
    expect(question.getByText(/Nothing changes on box/)).toBeInTheDocument();
    server.answers[1] = makeRemoteSnapshot({ projects: [other] });
    await user.click(question.getByRole("button", { name: "Forget" }));
    await heading("api");
    expect(backend.callsTo("forget_remote_project")).toEqual([{ remoteId: 1, projectId: "/srv/web" }]);
  });
});

describe("the parts of a remote project", () => {
  test("a container and a service are controlled by their own ids", async () => {
    backend.reply("control_remote", { result: "done", message: "Done." });
    show({ containers: [makeContainer()] });
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(screen.getByRole("button", { name: "Stop db" }));
    await user.click(screen.getByRole("button", { name: "More actions for web.service" }));
    await user.click(await screen.findByRole("menuitem", { name: "Restart" }));
    expect(backend.callsTo("control_remote")).toEqual([
      { remoteId: 1, target: { kind: "container", id: "podman:3f2a" }, action: "stop" },
      { remoteId: 1, target: { kind: "unit", id: "user:web.service" }, action: "restart" },
    ]);
  });

  test("one waiting part leaves the others usable", async () => {
    backend.handle("control_remote", () => new Promise(() => {}));
    show({ containers: [makeContainer()] });
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(screen.getByRole("button", { name: "Stop db" }));
    const row = within(screen.getByRole("listitem", { name: "db" }));
    expect(row.getByText("Stopping…")).toBeInTheDocument();
    expect(row.getByRole("button", { name: "Stop waiting for db" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Stop web.service" })).toBeEnabled();
    expect(actions().getByRole("button", { name: "Stop" })).toBeEnabled();
  });

  test("a log is read only when it is opened, again on Refresh, and keeps its lines when that fails", async () => {
    backend.reply("read_remote_log", {
      lines: [{ at: null, source: "db", text: "ready to accept connections" }],
      more: true,
    });
    const user = renderApp(PAGE);
    await heading("web");
    expect(backend.callsTo("read_remote_log")).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Show log" }));
    expect(await screen.findByText("ready to accept connections")).toBeInTheDocument();
    expect(screen.getByText(/secrets can still appear here\. Older lines are left out/)).toBeInTheDocument();
    backend.fail("read_remote_log", { code: "REMOTE_UNAVAILABLE", message: "Connection timed out" });
    await user.click(screen.getByRole("button", { name: "Refresh log of web" }));
    expect(await screen.findByText("Couldn't read the log: Connection timed out")).toBeInTheDocument();
    expect(screen.getByText("ready to accept connections")).toBeInTheDocument();
    expect(backend.callsTo("read_remote_log")).toEqual([
      { remoteId: 1, target: WEB },
      { remoteId: 1, target: WEB },
    ]);
  });

  test("a live tunnel of its port is listed; the same port on this machine is another one", async () => {
    backend.reply(
      "get_snapshot",
      makeSnapshot({
        tunnels: makeTunnels({
          tunnels: [
            makeTunnel({ id: "share:1" }),
            makeTunnel({
              id: "share:2",
              remoteId: 1,
              routes: [{ url: "https://far-fox.trycloudflare.com", service: "http://localhost:3000", localPort: 3000 }],
            }),
          ],
        }),
      }),
    );
    server.answers[1] = makeRemoteSnapshot({ addresses: [] });
    renderApp(PAGE);
    await heading("web");
    const addresses = within(screen.getByRole("region", { name: "Addresses" }));
    expect(addresses.getByRole("button", { name: "far-fox.trycloudflare.com" })).toBeInTheDocument();
    expect(addresses.queryByText(/quick-fox/)).not.toBeInTheDocument();
    expect(rows()).toContain("Tunnels 1 working");
  });
});

describe("the sidebar of a remote", () => {
  beforeEach(() => {
    backend.reply("start_remote_project", { result: "done", message: "api runs." });
    server.answers[1] = makeRemoteSnapshot({
      projects: [
        makeRemoteProject({ id: "/srv/docs", name: "docs", favorite: true }),
        makeRemoteProject(),
        makeRemoteProject({ ...stopped(), id: "/srv/api", name: "api" }),
      ],
    });
  });

  test("pinned, running and stopped ones apart; a stopped one starts from its row", async () => {
    const user = renderApp(PAGE);
    await heading("web");
    for (const [group, name] of [["Pinned", "docs"], ["Running", "web"], ["Stopped", "api"]]) {
      expect(nav().getByRole("region", { name: group })).toHaveTextContent(name);
    }
    await user.click(nav().getByRole("button", { name: "Start api" }));
    expect(backend.callsTo("start_remote_project")).toEqual([
      { remoteId: 1, projectId: "/srv/api", profileId: null, port: null },
    ]);
    expect(location()).toBe(PAGE);
  });

  test("a right click offers what can be done with that project there", async () => {
    backend.reply("control_remote", { result: "done", message: "docs was ended." });
    const user = renderApp(PAGE);
    await heading("web");
    fireEvent.contextMenu(nav().getByRole("link", { name: /^docs/ }), { clientX: 40, clientY: 90 });
    const items = screen.getAllByRole("menuitem").map((item) => item.textContent);
    expect(items).toEqual(["Open", "Copy path", "Restart", "Stop", "Force stop…", "Unpin"]);
    await user.click(screen.getByRole("menuitem", { name: "Force stop…" }));
    expect(backend.callsTo("control_remote")).toEqual([]);
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Force stop" }));
    expect(backend.callsTo("control_remote")).toEqual([
      { remoteId: 1, target: { kind: "project", id: "/srv/docs" }, action: "forceStop" },
    ]);
  });
});

describe("the command palette on a remote", () => {
  const open = async () => {
    act(() => useUiStore.getState().setPaletteOpen(true));
    await screen.findByRole("dialog");
  };

  test("starts, stops and restarts there, and offers nothing of this machine", async () => {
    backend.reply("control_remote", { result: "done", message: "web has stopped." });
    backend.reply(
      "get_snapshot",
      makeSnapshot({ tunnels: makeTunnels({ tunnels: [makeTunnel({ id: "share:1" })] }) }),
    );
    const user = renderApp(PAGE);
    await heading("web");
    await open();
    expect(screen.queryByRole("option", { name: /Alpha|Add project|quick-fox|Reveal/ })).not.toBeInTheDocument();
    await user.keyboard("stop web{Enter}");
    expect(backend.callsTo("control_remote")).toEqual([{ remoteId: 1, target: WEB, action: "stop" }]);
    expect(backend.callsTo("stop_project")).toEqual([]);
  });

  test("leaves out what can't be done right now", async () => {
    backend.handle("control_remote", () => new Promise(() => {}));
    const user = renderApp(PAGE);
    await heading("web");
    await user.click(actions().getByRole("button", { name: "Stop" }));
    await open();
    expect(screen.queryByRole("option", { name: /^(Stop|Restart|Start) web/ })).not.toBeInTheDocument();
    expect(screen.getByRole("option", { name: /^Open web/ })).toBeInTheDocument();
  });
});

describe("a remote's tunnels on this machine", () => {
  test("only a port that is open here is counted and offered, with the remote's name", async () => {
    const forward = makeTunnel({
      id: "share:3",
      remoteId: 1,
      provider: "sshForward",
      reach: "thisDevice",
      routes: [{ url: "http://localhost:3001", service: "http://localhost:3000", localPort: 3000 }],
    });
    backend.reply(
      "get_snapshot",
      makeSnapshot({
        tunnels: makeTunnels({ tunnels: [makeTunnel({ id: "share:1", localPort: 5000 }), makeTunnel({ id: "share:2", remoteId: 1 }), forward] }),
      }),
    );
    renderApp("/ports");
    await heading("Ports");
    expect(rows()).toContain("Tunnels 2 running");
    act(() => useUiStore.getState().setPaletteOpen(true));
    await screen.findByRole("dialog");
    const stops = screen.getAllByRole("option", { name: /^Stop tunnel/ }).map((option) => option.textContent);
    expect(stops).toEqual(["Stop tunnel :5000", "Stop tunnel :3000 on box"]);
  });
});
