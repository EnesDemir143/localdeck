import { afterEach, beforeAll, beforeEach, describe, expect, jest, test } from "bun:test";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, useLocation } from "react-router";
import { toast } from "sonner";
import { Providers } from "@/app/providers";
import { AppRoutes } from "@/app/router";
import { useRemoteStore } from "@/stores/remote-store";
import { useUiStore } from "@/stores/ui-store";
import { backend } from "@/test/backend";
import {
  FIXTURE_NOW,
  makeRemote,
  makeRemoteAddress,
  makeRemoteCandidate,
  makeRemoteContainer,
  makeRemotePort,
  makeRemoteProject,
  makeRemoteSnapshot,
  makeRunningProject,
  makeScanner,
  makeSettings,
  makeSnapshot,
} from "@/test/fixtures";
import type { ErrorPayload, Remote, RemoteSnapshot } from "@/types";

// Radix menus poke at pointer capture, which happy-dom lacks.
beforeAll(() => {
  const proto = Element.prototype as unknown as Record<string, unknown>;
  proto.hasPointerCapture ??= () => false;
  proto.setPointerCapture ??= () => {};
  proto.releasePointerCapture ??= () => {};
});

const box = makeRemote();
const nas = makeRemote({ id: 2, target: "root@nas", name: "nas" });
const NAS = makeRemoteSnapshot({
  remoteId: 2,
  hostName: "nas",
  projects: [makeRemoteProject({ id: "/srv/photos", name: "photos", rootPath: "/srv/photos", ports: [2283], url: null })],
  ports: [makeRemotePort({ port: 2283, projectId: "/srv/photos" })],
  addresses: [],
});
const OFFLINE: ErrorPayload = {
  code: "REMOTE_UNAVAILABLE",
  message: "The server's key is not known yet",
  context: { fixCommand: "ssh box-agent" },
};

/** What `refresh_remote` answers, by remote; a function decides at every call. */
let answers: Record<number, RemoteSnapshot | (() => unknown)>;

beforeEach(() => {
  answers = { 1: makeRemoteSnapshot(), 2: NAS };
  backend.reply("get_snapshot", makeSnapshot({ projects: [makeRunningProject({ id: 7, name: "Alpha" })] }));
  backend.reply("get_settings", makeSettings());
  backend.reply("list_remotes", [box, nas]);
  backend.handle("refresh_remote", (args) => {
    const answer = answers[args?.remoteId as number];
    return typeof answer === "function" ? answer() : answer;
  });
});

afterEach(() => {
  jest.useRealTimers();
  Reflect.deleteProperty(document, "visibilityState");
  toast.dismiss();
});

function LocationProbe() {
  return <output aria-label="location">{useLocation().pathname}</output>;
}

function renderApp(route = "/") {
  const user = userEvent.setup();
  render(
    <MemoryRouter initialEntries={[route]}>
      <Providers>
        <AppRoutes />
        <LocationProbe />
      </Providers>
    </MemoryRouter>,
  );
  return user;
}

const location = () => screen.getByLabelText("location").textContent;
const nav = () => within(screen.getByRole("navigation", { name: "Primary" }));
const rows = () =>
  nav()
    .getAllByRole("link")
    .map((link) => link.textContent?.trim());
const heading = (name: string) => screen.findByRole("heading", { level: 1, name });
const reads = () => backend.callsTo("refresh_remote").map((args) => args?.remoteId);

async function choose(user: ReturnType<typeof userEvent.setup>, item: string) {
  await user.click(nav().getByRole("button", { name: /^(This Mac|This computer|box|nas|Remote)$/ }));
  await user.click(await screen.findByRole(/…$/.test(item) ? "menuitem" : "menuitemradio", { name: item }));
}

describe("switching the device", () => {
  test("shows that remote's projects and places, without anything that acts on this machine", async () => {
    answers[1] = makeRemoteSnapshot({
      projects: [
        makeRemoteProject({ id: "/srv/api", name: "api", status: "partial", ports: [4000], url: null }),
        // Known by the port behind its address, not by its first.
        makeRemoteProject({ ports: [80, 3000] }),
      ],
      addresses: [
        makeRemoteAddress(),
        makeRemoteAddress({ id: "dead", url: "https://box.tail1234.ts.net:8443", listening: false }),
        makeRemoteAddress({ id: "unsure", url: "https://box.tail1234.ts.net:9443", listening: null }),
      ],
    });
    const user = renderApp();
    await heading("Alpha");
    await user.type(nav().getByRole("textbox"), "alp");

    await choose(user, "box");
    await heading("api");
    expect(location()).toBe("/remotes/1/projects/%2Fsrv%2Fapi");
    expect(nav().getByRole("button", { name: "box" })).toBeInTheDocument();
    expect(rows()).toEqual(["api Partial", "web 3000", "Ports", "Tunnels 1 working", "Settings"]);
    expect(nav().getByRole("textbox")).toHaveValue("");

    expect(screen.queryByRole("button", { name: /add project|^start|^stop|^restart|terminal|folder|terminate/i })).toBeNull();
    fireEvent.contextMenu(nav().getByRole("link", { name: /^web/ }));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  test("the chosen one is checked, and equal names come with their targets", async () => {
    backend.reply("list_remotes", [box, { ...nas, name: "box" }]);
    const user = renderApp("/remotes/1");
    await heading("web");
    await user.click(nav().getByRole("button", { name: "box" }));
    expect(await screen.findByRole("menuitemradio", { name: "box box-agent" })).toBeChecked();
    expect(screen.getByRole("menuitemradio", { name: "box root@nas" })).not.toBeChecked();
    expect(screen.getByRole("menuitemradio", { name: "This Mac" })).not.toBeChecked();
  });

  test("this machine has its name on Linux too", async () => {
    backend.reply("get_snapshot", makeSnapshot({ scanner: makeScanner({ platform: "linux" }) }));
    renderApp();
    expect(await screen.findByRole("button", { name: "This computer" })).toBeInTheDocument();
  });

  test("Settings keep the device; a page of this machine returns to it", async () => {
    const user = renderApp();
    await heading("Alpha");
    await choose(user, "box");
    await heading("web");
    await user.click(nav().getByRole("link", { name: "Settings" }));
    await heading("Settings");
    expect(rows()).toContain("web 3000");
    expect(rows()).not.toContain("Activity");

    act(() => backend.emit("ui://open-project", 7));
    await heading("Alpha");
    expect(nav().getByRole("button", { name: "This Mac" })).toBeInTheDocument();
    await user.click(nav().getByRole("link", { name: "Settings" }));
    expect(rows()).toContain("Activity");
  });

  test.each(["/remotes/9", "/remotes/9/ports", "/remotes/x/projects/a"])("%s is unknown and leads back", async (route) => {
    renderApp(route);
    expect(await heading("Alpha")).toBeInTheDocument();
    expect(reads()).toEqual([]);
  });

  test("the list can be loaded again when it failed: opening the menu tries", async () => {
    backend.fail("list_remotes", { code: "DATABASE_ERROR", message: "locked" });
    const user = renderApp();
    await heading("Alpha");
    backend.reply("list_remotes", [box]);
    await user.click(nav().getByRole("button", { name: "This Mac" }));
    expect(await screen.findByRole("menuitemradio", { name: "box" })).toBeInTheDocument();
  });
});

describe("the sidebar of a remote", () => {
  beforeEach(() => {
    answers[1] = makeRemoteSnapshot({
      projects: [
        makeRemoteProject({ id: "/srv/çay evi/a%b", name: "çay", rootPath: "/srv/çay evi", ports: [5000], url: null }),
        makeRemoteProject(),
      ],
    });
  });

  test("arrow keys and ⌘1–9 open the rows, whatever is in a project's id", async () => {
    const user = renderApp("/remotes/1");
    await heading("çay");
    const current = () => nav().getByRole("link", { current: "page" });
    expect(current()).toHaveTextContent("çay");
    act(() => current().focus());
    await user.keyboard("{ArrowDown}");
    await heading("web");
    expect(current()).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    await heading("Ports");
    await user.keyboard("{ArrowUp}{ArrowUp}{ArrowUp}");
    expect(nav().getByRole("textbox")).toHaveFocus();
    fireEvent.keyDown(window, { key: "2", code: "Digit2", metaKey: true });
    await heading("web");
  });

  test("search narrows by name, path and port", async () => {
    const user = renderApp("/remotes/1");
    await heading("çay");
    const field = nav().getByRole("textbox");
    for (const [query, name] of [["WEB", "web"], ["çay evi", "çay"], [":300", "web"], ["5000", "çay"]]) {
      await user.clear(field);
      await user.type(field, query);
      expect(nav().getByRole("region", { name: "Running" }).querySelectorAll("a")).toHaveLength(1);
      expect(nav().getByRole("link", { name: new RegExp(`^${name}`) })).toBeInTheDocument();
    }
    await user.type(field, "9");
    expect(nav().getByText("No matching projects")).toBeInTheDocument();
  });
});

describe("a remote project", () => {
  test("a port stays listed when an address leads to another program on the same number", async () => {
    answers[1] = makeRemoteSnapshot({
      projects: [makeRemoteProject({ url: null })],
      addresses: [makeRemoteAddress({ listening: false, projectId: null })],
    });
    renderApp("/remotes/1");
    await heading("web");
    const address = within(screen.getByRole("region", { name: "Address" }));
    expect(address.getByText(":3000").closest("li")).toHaveTextContent(":3000 Not reachable from here");
  });

  test("its address opens and is copied; a port without one is not reachable, and localhost is never offered", async () => {
    answers[1] = makeRemoteSnapshot({
      projects: [makeRemoteProject({ ports: [3000, 9229] })],
      notes: ["Docker could not be read."],
    });
    backend.reply("open_remote_address", null);
    const user = renderApp("/remotes/1");
    await heading("web");
    expect(screen.getByText("on box")).toBeInTheDocument();
    const address = within(screen.getByRole("region", { name: "Address" }));
    expect(address.getByText("Tailnet only")).toBeInTheDocument();
    expect(address.getByText(":9229").closest("li")).toHaveTextContent(":9229 Not reachable from here");
    expect(address.getByText(":9229").closest("li")?.querySelector("button")).toBeNull();

    await user.click(address.getByRole("button", { name: "Open https://box.tail1234.ts.net" }));
    await user.click(screen.getByRole("button", { name: "Open" }));
    const call = { remoteId: 1, addressId: "serve:443:/" };
    expect(backend.callsTo("open_remote_address")).toEqual([call, call]);
    await user.click(address.getByRole("button", { name: "Copy https://box.tail1234.ts.net" }));
    expect(await navigator.clipboard.readText()).toBe("https://box.tail1234.ts.net");

    expect(within(screen.getByRole("region", { name: "Processes" })).getByRole("row", { name: /812/ })).toHaveTextContent(
      "nodeweb.service120 MB812",
    );
    expect(screen.getByText("Docker could not be read.")).toBeInTheDocument();
    expect(screen.getByRole("main").innerHTML).not.toMatch(/localhost|127\.0\.0\.1/);
  });

  test("of containers only: no memory is claimed, and a failed one is listed with its words", async () => {
    answers[1] = makeRemoteSnapshot({
      projects: [
        makeRemoteProject({
          rootPath: null,
          status: "partial",
          processes: [],
          memoryBytes: 0,
          containers: [
            makeRemoteContainer({ ports: [5432] }),
            makeRemoteContainer({ id: "b", name: "job", state: "failed", status: "Exited (1) 3 hours ago" }),
          ],
        }),
      ],
    });
    renderApp("/remotes/1");
    await heading("web");
    expect(screen.queryByText("Memory")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Copy path" })).not.toBeInTheDocument();
    const containers = within(screen.getByRole("region", { name: "Containers" })).getAllByRole("listitem");
    expect(containers.map((row) => row.textContent)).toEqual([
      "db postgres:18 :5432 Up 9 days (healthy)",
      "job postgres:18  Exited (1) 3 hours ago",
    ]);
  });

  test("one that ended says so, and a server without projects says what was found", async () => {
    const user = renderApp("/remotes/1/projects/gone");
    expect(await screen.findByRole("heading", { name: "Project not found" })).toBeInTheDocument();
    answers[2] = { ...NAS, projects: [] };
    await choose(user, "nas");
    await heading("nas");
    expect(screen.getByRole("link", { name: "1 port" })).toHaveAttribute("href", "/remotes/2/ports");
    expect(screen.getByRole("link", { name: "0 published addresses" })).toBeInTheDocument();
  });
});

describe("the remote's ports and tunnels", () => {
  test("a hidden owner is said, and ⌘F searches the ports", async () => {
    answers[1] = makeRemoteSnapshot({
      ports: [makeRemotePort(), makeRemotePort({ port: 5432, owner: null, projectId: null, addresses: ["0.0.0.0"] })],
    });
    const user = renderApp("/remotes/1/ports");
    await heading("Ports");
    expect(screen.getByText("2 ports on box")).toBeInTheDocument();
    expect(screen.getByRole("row", { name: /5432/ })).toHaveTextContent("5432—Owner not visible0.0.0.0");
    expect(within(screen.getByRole("main")).getByRole("link", { name: "web" })).toHaveAttribute(
      "href",
      "/remotes/1/projects/%2Fsrv%2Fweb",
    );

    fireEvent.keyDown(window, { key: "f", metaKey: true });
    expect(screen.getByRole("searchbox", { name: "Search ports" })).toHaveFocus();
    await user.keyboard("web");
    expect(screen.getByText("1 of 2 ports on box")).toBeInTheDocument();
    expect(screen.queryByRole("row", { name: /5432/ })).not.toBeInTheDocument();
  });

  test("a dead address can be copied but not opened; an unsure one doesn't count as active", async () => {
    const url = "https://box.tail1234.ts.net:8443";
    answers[1] = makeRemoteSnapshot({
      addresses: [
        makeRemoteAddress({ id: "dead", url, reach: "public", localPort: 11470, listening: false, projectId: null }),
        makeRemoteAddress({ id: "unsure", url: "https://box.tail1234.ts.net:9443", listening: null }),
      ],
    });
    renderApp("/remotes/1/tunnels");
    await heading("Tunnels");
    const dead = within(screen.getByRole("listitem", { name: "box.tail1234.ts.net:8443" }));
    expect(dead.getByText("Nothing is listening on :11470")).toBeInTheDocument();
    expect(dead.getByText("Public")).toBeInTheDocument();
    expect(dead.getAllByRole("button").map((button) => button.getAttribute("aria-label"))).toEqual([`Copy ${url}`]);

    const unsure = within(screen.getByRole("listitem", { name: "box.tail1234.ts.net:9443" }));
    expect(unsure.queryByText("Active")).not.toBeInTheDocument();
    expect(unsure.getByRole("button", { name: "Open https://box.tail1234.ts.net:9443" })).toBeInTheDocument();
    expect(unsure.getByRole("link", { name: "web" })).toBeInTheDocument();
    expect(nav().getByRole("link", { name: "Tunnels" })).toBeInTheDocument();
  });
});

describe("reading a remote", () => {
  const fail = (error: ErrorPayload) => () => {
    throw error;
  };

  test("a first failure shows the reason, the command that helps and Retry", async () => {
    answers[1] = fail(OFFLINE);
    const user = renderApp("/remotes/1");
    expect(await screen.findByRole("alert")).toHaveTextContent("The server's key is not known yet");
    expect(nav().getByText("Couldn't read the server")).toBeInTheDocument();
    expect(screen.queryByText("fixCommand")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Copy command" }));
    expect(await navigator.clipboard.readText()).toBe("ssh box-agent");

    answers[1] = makeRemoteSnapshot();
    await user.click(screen.getByRole("button", { name: "Retry" }));
    await heading("web");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  test("a failed refresh keeps the facts, with their age and the reason, until one works", async () => {
    answers[1] = makeRemoteSnapshot({ checkedAt: Date.now() - 5 * 60_000 });
    const user = renderApp("/remotes/1");
    await heading("web");
    answers[1] = fail(OFFLINE);
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Couldn't refresh, so this may be out of date: The server's key is not known yet",
    );
    expect(screen.getByText("Last read 5m ago.")).toBeInTheDocument();
    expect(screen.getByText("ssh box-agent")).toBeInTheDocument();
    expect(rows()).toContain("web 3000");

    answers[1] = makeRemoteSnapshot();
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
  });

  test("another remote is read at once, and a late answer of the first stays its own", async () => {
    let answerFirst = (_: RemoteSnapshot) => {};
    answers[1] = () => new Promise<RemoteSnapshot>((resolve) => (answerFirst = resolve));
    const user = renderApp("/remotes/1");
    expect(await screen.findByText("Connecting to box…")).toBeInTheDocument();
    await waitFor(() => expect(reads()).toEqual([1]));
    await choose(user, "nas");
    await heading("photos");

    await act(async () => answerFirst(makeRemoteSnapshot()));
    expect(rows()).toEqual(["photos 2283", "Ports", "Tunnels", "Settings"]);
    expect(screen.getByRole("heading", { level: 1, name: "photos" })).toBeInTheDocument();

    // Known by now: shown at once, while the server is read again.
    answers[1] = () => new Promise(() => {});
    await choose(user, "box");
    expect(screen.getByRole("heading", { level: 1, name: "web" })).toBeInTheDocument();
  });

  test("a remote that is gone in the backend leads back to this machine", async () => {
    answers[1] = fail({ code: "REMOTE_NOT_FOUND", message: "This remote is no longer there" });
    renderApp("/remotes/1");
    await heading("Alpha");
  });

  test("unchanged parts keep their identity", async () => {
    renderApp("/remotes/1");
    await heading("web");
    const before = useRemoteStore.getState().views[1].snapshot;
    answers[1] = makeRemoteSnapshot({ checkedAt: FIXTURE_NOW + 30_000 });
    await act(() => useRemoteStore.getState().refresh(1));
    const after = useRemoteStore.getState().views[1].snapshot;
    expect(after?.checkedAt).toBe(FIXTURE_NOW + 30_000);
    expect(after?.projects).toBe(before?.projects as RemoteSnapshot["projects"]);
  });

  /** Let promises settle, and the timers due within `ms` run. */
  async function pass(ms = 0) {
    await act(async () => {
      jest.advanceTimersByTime(ms);
      for (let i = 0; i < 20; i++) await Promise.resolve();
    });
  }

  test("every 30 s, only the chosen remote, and only while the window can be seen", async () => {
    jest.useFakeTimers();
    const show = (state: DocumentVisibilityState) => {
      Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
      document.dispatchEvent(new Event("visibilitychange"));
    };
    renderApp("/remotes/1/ports");
    await pass();
    await pass();
    expect(reads()).toEqual([1]);
    await pass(29_000);
    expect(reads()).toEqual([1]);
    await pass(1_000);
    expect(reads()).toEqual([1, 1]);

    show("hidden");
    await pass(120_000);
    expect(reads()).toEqual([1, 1]);
    show("visible");
    await pass();
    expect(reads()).toEqual([1, 1, 1]);

    // A look the user asked for starts the 30 s anew.
    await pass(20_000);
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    await pass();
    expect(reads()).toHaveLength(4);
    await pass(29_000);
    expect(reads()).toHaveLength(4);

    act(() => backend.emit("ui://open-project", 7));
    await pass(120_000);
    expect(reads()).toHaveLength(4);
  });
});

describe("adding a remote", () => {
  const dialog = () => screen.findByRole("dialog", { name: "Add remote" });
  const field = () => screen.getByRole("textbox", { name: "Server" });

  async function open() {
    backend.reply("list_remotes", [nas]);
    const user = renderApp();
    await heading("Alpha");
    await choose(user, "Add remote…");
    await dialog();
    return user;
  }

  test("a host from the SSH config: online ones first, added ones can't be chosen again", async () => {
    backend.reply("list_remote_candidates", [
      makeRemoteCandidate({ target: "old", online: false }),
      makeRemoteCandidate({ target: "github.com", hostName: "github.com", online: null }),
      makeRemoteCandidate({ target: "nas", hostName: "nas.lan", user: "root", added: true }),
      makeRemoteCandidate(),
    ]);
    backend.reply("add_remote", box);
    const user = await open();
    const hosts = within(await screen.findByRole("list", { name: "Hosts in your SSH config" }));
    expect(hosts.getAllByRole("button").map((row) => row.textContent)).toEqual([
      "nas root@nas.lan Added",
      "box-agent agent@100.64.0.7 Online",
      "github.com  ",
      "old agent@100.64.0.7 Offline",
    ]);
    expect(hosts.getByRole("button", { name: /^nas/ })).toBeDisabled();
    expect(screen.queryByRole("searchbox", { name: "Filter hosts" })).not.toBeInTheDocument();

    await user.click(hosts.getByRole("button", { name: /^box-agent/ }));
    await heading("web");
    expect(backend.callsTo("add_remote")).toEqual([{ target: "box-agent" }]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(nav().getByRole("button", { name: "box" })).toBeInTheDocument();
  });

  test("a long list can be filtered", async () => {
    backend.reply(
      "list_remote_candidates",
      Array.from({ length: 9 }, (_, index) => makeRemoteCandidate({ target: `host-${index}` })),
    );
    const user = await open();
    await user.type(await screen.findByRole("searchbox", { name: "Filter hosts" }), "host-4");
    expect(screen.getAllByRole("button", { name: /^host-/ })).toHaveLength(1);
  });

  test("a typed server; a failure stays in the dialog with the command that helps", async () => {
    backend.reply("list_remote_candidates", []);
    backend.fail("add_remote", OFFLINE);
    const user = await open();
    expect(await screen.findByText(/There are no hosts in your SSH config/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Connect" })).toBeDisabled();
    await user.type(field(), " ada@box {Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("The server's key is not known yet");
    expect(screen.getByText("ssh box-agent")).toBeInTheDocument();
    expect(field()).toHaveFocus();
    expect(location()).toBe("/projects/7");

    backend.reply("add_remote", box);
    await user.keyboard("{Enter}");
    await heading("web");
    expect(backend.callsTo("add_remote")).toEqual([{ target: "ada@box" }, { target: "ada@box" }]);
  });

  test("the field still works when the hosts can't be read", async () => {
    backend.fail("list_remote_candidates", { code: "INTERNAL", message: "Permission denied" });
    backend.reply("add_remote", box);
    const user = await open();
    expect(await screen.findByText(/Couldn't read the hosts of your SSH config: Permission denied/)).toBeInTheDocument();
    await user.type(field(), "ada@box");
    await user.click(screen.getByRole("button", { name: "Connect" }));
    await heading("web");
  });

  test("cancelled while connecting: nobody is taken away, but the remote is in the switcher", async () => {
    backend.reply("list_remote_candidates", []);
    let connect = (_: Remote) => {};
    backend.handle("add_remote", () => new Promise<Remote>((resolve) => (connect = resolve)));
    const user = await open();
    await user.type(field(), "ada@box{Enter}");
    expect(await screen.findByRole("button", { name: "Connecting…" })).toBeInTheDocument();
    await user.keyboard("{Enter}");
    expect(backend.callsTo("add_remote")).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(nav().getByRole("button", { name: "This Mac" })).toHaveFocus());

    await act(async () => connect(box));
    expect(location()).toBe("/projects/7");
    await user.click(nav().getByRole("button", { name: "This Mac" }));
    const devices = await screen.findAllByRole("menuitemradio");
    expect(devices.map((item) => item.textContent)).toEqual(["This Mac", "box", "nas"]);
  });
});

describe("removing a remote", () => {
  test("asks first, then leads back to this machine", async () => {
    backend.reply("remove_remote", null);
    const user = renderApp("/remotes/1");
    await heading("web");
    await choose(user, "Remove box…");
    const question = within(await screen.findByRole("alertdialog", { name: "Remove box?" }));
    expect(question.getByText(/Nothing changes on the server/)).toBeInTheDocument();
    expect(backend.callsTo("remove_remote")).toEqual([]);
    await user.click(question.getByRole("button", { name: "Remove" }));
    await heading("Alpha");
    expect(backend.callsTo("remove_remote")).toEqual([{ remoteId: 1 }]);
    await user.click(nav().getByRole("button", { name: "This Mac" }));
    expect(screen.queryByRole("menuitemradio", { name: "box" })).not.toBeInTheDocument();
  });

  test("one that can't be removed stays", async () => {
    backend.fail("remove_remote", { code: "DATABASE_ERROR", message: "locked" });
    const user = renderApp("/remotes/1");
    await heading("web");
    await choose(user, "Remove box…");
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Remove" }));
    expect(await screen.findByText(/locked/)).toBeInTheDocument();
    expect(rows()).toContain("web 3000");
  });
});

describe("the command palette", () => {
  const options = () => screen.getAllByRole("option").map((option) => option.textContent);
  const openPalette = async () => {
    act(() => useUiStore.getState().setPaletteOpen(true));
    await screen.findByRole("dialog");
  };

  test("on a remote: its pages, projects and addresses, and the other devices", async () => {
    answers[1] = makeRemoteSnapshot({
      addresses: [makeRemoteAddress(), makeRemoteAddress({ id: "dead", url: "https://dead.ts.net", listening: false })],
    });
    backend.reply("open_remote_address", null);
    const user = renderApp("/remotes/1");
    await heading("web");
    await openPalette();
    expect(options()).toEqual([
      "Go to Ports",
      "Go to Tunnels",
      "Go to Settings",
      "Switch to This Mac",
      "Switch to nas",
      "Add remote…",
      "web :3000",
      "Open box.tail1234.ts.net web",
    ]);
    await user.keyboard("/srv/web{Enter}");
    expect(location()).toBe("/remotes/1/projects/%2Fsrv%2Fweb");

    await openPalette();
    await user.click(screen.getByRole("option", { name: /^Open box/ }));
    expect(backend.callsTo("open_remote_address")).toEqual([{ remoteId: 1, addressId: "serve:443:/" }]);

    await openPalette();
    await user.click(screen.getByRole("option", { name: "Switch to This Mac" }));
    await heading("Alpha");
  });

  test("on this machine: its own entries stay, and the remotes join them", async () => {
    backend.reply("list_remote_candidates", []);
    const user = renderApp();
    await heading("Alpha");
    await openPalette();
    expect(options()).toEqual(expect.arrayContaining(["Stop Alpha", "Add project…", "Switch to box", "Switch to nas"]));
    expect(screen.queryByRole("option", { name: "Switch to This Mac" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "Add remote…" }));
    expect(await screen.findByRole("dialog", { name: "Add remote" })).toBeInTheDocument();
  });
});
