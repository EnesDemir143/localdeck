import { describe, expect, test } from "bun:test";
import { act, screen, waitFor, within } from "@testing-library/react";
import { useRuntimeStore } from "@/stores/runtime-store";
import { backend } from "@/test/backend";
import {
  makeAvailability,
  makeCapabilities,
  makeContainer,
  makeRemote,
  makeRemoteActivity,
  makeRemoteAddress,
  makeRemoteAgentAccess,
  makeRemotePort,
  makeRemoteProject,
  makeRemoteSnapshot,
  makeServiceUnit,
  makeSettings,
  makeSnapshot,
  makeTool,
  makeTunnel,
  makeTunnels,
} from "@/test/fixtures";
import { box, heading, location, nas, nav, renderApp, server, useRemoteApp } from "@/test/remote-app";
import type { RemoteAgentAccess } from "@/types";

useRemoteApp();

describe("services of a remote", () => {
  test("grouped by state with their project, searched, and limits said once", async () => {
    server.answers[1] = makeRemoteSnapshot({
      projects: [makeRemoteProject({ containers: [makeContainer({ state: "failed", status: "Exited (1)" })] })],
      units: [
        makeServiceUnit(),
        makeServiceUnit({ id: "system:nginx.service", scope: "system", name: "nginx.service", projectId: null, state: "stopped" }),
      ],
      capabilities: makeCapabilities({
        journal: makeAvailability({
          available: false,
          reason: "This account may not read the journal.",
          fixCommand: "sudo usermod -aG systemd-journal ada",
        }),
      }),
    });
    const user = renderApp("/remotes/1/services");
    await heading("Services");
    expect(screen.getByText("3 services on box")).toBeInTheDocument();
    const page = within(screen.getByRole("main"));
    const group = (name: string) => within(page.getByRole("region", { name }));
    expect(group("Needs attention").getByRole("listitem", { name: "db" })).toHaveTextContent("Exited (1)");
    expect(group("Running").getByRole("link", { name: "web" })).toHaveAttribute("href", "/remotes/1/projects/%2Fsrv%2Fweb");
    expect(group("Stopped").getByRole("listitem", { name: "nginx.service" })).toBeInTheDocument();
    const limits = within(screen.getByRole("list", { name: "What is limited here" }));
    expect(limits.getByText("sudo usermod -aG systemd-journal ada")).toBeInTheDocument();
    expect(limits.getByText(/Docker isn't installed/)).toBeInTheDocument();

    await user.type(screen.getByRole("searchbox", { name: "Search services" }), "system nginx");
    expect(screen.getByText("1 of 3 services on box")).toBeInTheDocument();
  });
});

describe("ports of a remote", () => {
  test("a port opens in place: where it listens, what leads to it and the next free one", async () => {
    backend.reply("suggest_remote_free_port", 3002);
    server.answers[1] = makeRemoteSnapshot({ ports: [makeRemotePort({ addresses: ["0.0.0.0"] }), makeRemotePort({ port: 5432 })] });
    const user = renderApp("/remotes/1/ports");
    await heading("Ports");
    expect(backend.callsTo("suggest_remote_free_port")).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Port 3000" }));
    const detail = within(screen.getByRole("region", { name: "Port 3000 details" }));
    expect(detail.getByText("*:3000")).toBeInTheDocument();
    expect(detail.getByRole("button", { name: "Open https://box.tail1234.ts.net" })).toBeInTheDocument();
    expect(await detail.findByText("3002")).toBeInTheDocument();
    expect(backend.callsTo("suggest_remote_free_port")).toEqual([{ remoteId: 1, preferred: 3001 }]);

    screen.getByRole("button", { name: "Port 5432" }).focus();
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("region", { name: "Port 3000 details" })).not.toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Port 5432 details" })).toHaveTextContent("Not reachable from here");
  });
});

describe("tunnels of a remote", () => {
  test("only an address LocalDeck published can be stopped, after a question that names it", async () => {
    const url = "https://box.tail1234.ts.net:8443";
    server.answers[1] = makeRemoteSnapshot({
      addresses: [makeRemoteAddress(), makeRemoteAddress({ id: "serve:8443:/", url, managed: true })],
    });
    backend.reply("stop_remote_tunnel", null);
    const user = renderApp("/remotes/1/tunnels");
    await heading("Tunnels");
    const theirs = within(screen.getByRole("listitem", { name: "box.tail1234.ts.net" }));
    expect(theirs.getByText("Set up outside LocalDeck")).toBeInTheDocument();
    expect(theirs.queryByRole("button", { name: /^Stop/ })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: `Stop ${url}` }));
    const question = within(
      await screen.findByRole("alertdialog", { name: "Stop box.tail1234.ts.net:8443 on box?" }),
    );
    expect(backend.callsTo("stop_remote_tunnel")).toEqual([]);
    server.answers[1] = makeRemoteSnapshot();
    await user.click(question.getByRole("button", { name: "Stop" }));
    expect(backend.callsTo("stop_remote_tunnel")).toEqual([{ remoteId: 1, tunnelId: "serve:8443:/" }]);
    await waitFor(() => expect(screen.queryByRole("button", { name: `Stop ${url}` })).not.toBeInTheDocument());
  });

  test("its QR code is made for that address of that server", async () => {
    backend.reply("get_remote_address_qr", "data:image/svg+xml,x");
    const user = renderApp("/remotes/1/tunnels");
    await heading("Tunnels");
    await user.click(screen.getByRole("button", { name: "QR code for box.tail1234.ts.net" }));
    expect(await screen.findByRole("img", { name: "QR code for https://box.tail1234.ts.net" })).toBeInTheDocument();
    expect(backend.callsTo("get_remote_address_qr")).toEqual([{ remoteId: 1, addressId: "serve:443:/" }]);
  });

  test("a named tunnel runs on the server, never on this machine, and is then listed once", async () => {
    const named = makeTunnel({
      id: "named:1",
      remoteId: 1,
      provider: "cloudflareNamed",
      name: "shop",
      status: "stopped",
      canStart: true,
      canStop: false,
      hasLog: false,
      routes: [],
    });
    server.answers[1] = makeRemoteSnapshot({ addresses: [], tunnels: [named] });
    backend.reply("run_remote_tunnel", null);
    const user = renderApp("/remotes/1/tunnels");
    await heading("Tunnels");
    await user.click(screen.getByRole("button", { name: "Run shop" }));
    expect(backend.callsTo("run_remote_tunnel")).toEqual([{ remoteId: 1, tunnelId: "named:1" }]);

    const held = { ...named, status: "failed" as const, error: "It ended.", hasLog: true };
    const tell = (tunnel: typeof held | ReturnType<typeof makeTunnel>) =>
      act(() =>
        useRuntimeStore.getState().setSnapshot(
          makeSnapshot({ updatedAt: Date.now(), tunnels: makeTunnels({ tunnels: [tunnel, makeTunnel()] }) }),
        ),
      );
    // A failed one keeps its reason and can be run again, but there.
    tell(held);
    expect(screen.getByText("It ended.")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Run shop" })).toHaveLength(1);
    tell({ ...named, status: "active", canStart: false, canStop: true });
    expect(screen.queryByRole("button", { name: "Run shop" })).not.toBeInTheDocument();
    expect(screen.getAllByText("shop")).toHaveLength(1);
    // The one of this machine isn't here.
    expect(screen.queryByText(/quick-fox/)).not.toBeInTheDocument();
    expect(backend.callsTo("run_named_tunnel")).toEqual([]);
  });

  test("a missing tool is explained, with what to run on the server, never a sign-in here", async () => {
    server.answers[1] = makeRemoteSnapshot({
      addresses: [],
      tailscale: makeTool({
        state: "notReady",
        message: "Tailscale is signed out.",
        fixCommand: "sudo tailscale login",
        signIn: "possible",
      }),
    });
    renderApp("/remotes/1/tunnels");
    expect(await screen.findByText("Nothing is shared")).toBeInTheDocument();
    expect(screen.getByText("Tailscale is signed out.")).toBeInTheDocument();
    expect(screen.getByText("Run this on box:")).toBeInTheDocument();
    expect(screen.getByText("sudo tailscale login")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Sign in/ })).not.toBeInTheDocument();
  });

  test("running a tunnel that another machine runs asks with the server's name", async () => {
    const shared = makeTunnel({
      id: "named:2",
      remoteId: 1,
      provider: "cloudflareNamed",
      name: "office",
      status: "stopped",
      canStart: true,
      canStop: false,
      runsElsewhere: true,
      routes: [],
    });
    server.answers[1] = makeRemoteSnapshot({ addresses: [], tunnels: [shared] });
    backend.reply("run_remote_tunnel", null);
    const user = renderApp("/remotes/1/tunnels");
    await heading("Tunnels");
    await user.click(screen.getByRole("button", { name: "Run office" }));
    const question = within(await screen.findByRole("alertdialog", { name: "Run office on box too?" }));
    expect(backend.callsTo("run_remote_tunnel")).toEqual([]);
    await user.click(question.getByRole("button", { name: "Run on box too" }));
    expect(backend.callsTo("run_remote_tunnel")).toEqual([{ remoteId: 1, tunnelId: "named:2" }]);
  });
});

describe("activity on a remote", () => {
  test("says who did what and how it went, and never that an unconfirmed action happened", async () => {
    backend.reply("list_remote_activity", [
      makeRemoteActivity({ id: 3, kind: "stopped", result: "unconfirmed", byAgent: true, detail: "The connection was lost." }),
      makeRemoteActivity({ id: 2, kind: "forceStopped", target: "db", projectId: "/srv/gone", result: "failed" }),
      makeRemoteActivity({ id: 1 }),
    ]);
    renderApp("/remotes/1/activity");
    await heading("Activity");
    expect(await screen.findByText("3 events on box")).toBeInTheDocument();
    const events = within(screen.getByRole("main")).getAllByRole("listitem").map((row) => row.textContent);
    expect(events[0]).toMatch(/^Stop webThe connection was lost\. Agent Not confirmed /);
    expect(events[1]).toMatch(/^Force stop db You Failed /);
    expect(events[2]).toMatch(/^Restarted web You Done /);
    expect(within(screen.getByRole("main")).getAllByRole("link")).toHaveLength(2);
  });

  test("is there while the server can't be reached, and is cleared after a question", async () => {
    server.answers[1] = () => {
      throw { code: "REMOTE_UNAVAILABLE", message: "Connection timed out" };
    };
    backend.reply("list_remote_activity", [makeRemoteActivity()]);
    backend.handle("clear_remote_activity", () => {
      backend.reply("list_remote_activity", []);
      return null;
    });
    const user = renderApp("/remotes/1/activity");
    expect(await screen.findByText("1 event on box")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear history" }));
    expect(backend.callsTo("clear_remote_activity")).toEqual([]);
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Clear history" }));
    expect(await screen.findByText("No activity yet")).toBeInTheDocument();
    expect(backend.callsTo("clear_remote_activity")).toEqual([{ remoteId: 1 }]);
  });
});

describe("settings of a remote", () => {
  const permission = (name: string) => screen.findByRole("switch", { name });

  test("every permission is off; a switch sends that one change on top of the others", async () => {
    let kept = makeRemoteAgentAccess();
    backend.handle("set_remote_agent_access", (args) => {
      kept = args?.access as RemoteAgentAccess;
      return makeRemote({ agentAccess: kept });
    });
    const user = renderApp("/remotes/1/settings");
    await heading("Remote settings");
    const switches = screen.getAllByRole("switch");
    expect(switches).toHaveLength(5);
    for (const each of switches) expect(each).not.toBeChecked();

    // Without waiting: the second one builds on the first.
    await user.click(await permission("Read logs"));
    await user.click(await permission("Private tunnels"));
    await waitFor(() => expect(screen.getByRole("switch", { name: "Private tunnels" })).toBeChecked());
    expect(backend.callsTo("set_remote_agent_access")).toEqual([
      { remoteId: 1, access: makeRemoteAgentAccess({ readLogs: true }) },
      { remoteId: 1, access: makeRemoteAgentAccess({ readLogs: true, privateTunnels: true }) },
    ]);
  });

  test("public exposure asks when it is turned on, not when it is turned off", async () => {
    backend.handle("set_remote_agent_access", (args) =>
      makeRemote({ agentAccess: args?.access as RemoteAgentAccess }),
    );
    const user = renderApp("/remotes/1/settings");
    await user.click(await permission("Public exposure"));
    const question = within(await screen.findByRole("alertdialog", { name: "Let agents publish ports of box?" }));
    expect(question.getByText(/without asking you again/)).toBeInTheDocument();
    await user.click(question.getByRole("button", { name: "Cancel" }));
    expect(backend.callsTo("set_remote_agent_access")).toEqual([]);

    await user.click(await permission("Public exposure"));
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Allow" }));
    await waitFor(async () => expect(await permission("Public exposure")).toBeChecked());
    await user.click(await permission("Public exposure"));
    await waitFor(async () => expect(await permission("Public exposure")).not.toBeChecked());
    expect(backend.callsTo("set_remote_agent_access")).toHaveLength(2);
  });

  test("a switch that couldn't be saved stays as it was", async () => {
    backend.fail("set_remote_agent_access", { code: "DATABASE_ERROR", message: "locked" });
    const user = renderApp("/remotes/1/settings");
    await user.click(await permission("Read logs"));
    expect(await screen.findByText(/locked/)).toBeInTheDocument();
    expect(await permission("Read logs")).not.toBeChecked();
  });

  test("says which agent access there is, and leads to it", async () => {
    backend.reply("get_settings", makeSettings({ agentAccess: "read" }));
    const user = renderApp("/remotes/1/settings");
    expect(await screen.findByText(/It is on Read now/)).toBeInTheDocument();
    await user.click(screen.getByRole("link", { name: "Settings › Agent access" }));
    expect(location()).toBe("/settings");
  });

  test("works while the server can't be reached; a new name is used everywhere, a blank one goes back", async () => {
    server.answers[1] = () => {
      throw { code: "REMOTE_UNAVAILABLE", message: "Connection timed out" };
    };
    backend.handle("set_remote_alias", (args) => makeRemote({ alias: args?.alias as string | null }));
    const user = renderApp("/remotes/1/settings");
    const field = await screen.findByRole("textbox", { name: "Name" });
    await user.type(field, " Shop {Enter}");
    expect(await nav().findByRole("button", { name: "Shop" })).toBeInTheDocument();
    expect(screen.getByText("for Shop")).toBeInTheDocument();
    await user.clear(field);
    await user.keyboard("{Enter}");
    expect(await nav().findByRole("button", { name: "box" })).toBeInTheDocument();
    expect(backend.callsTo("set_remote_alias").map((args) => args?.alias)).toEqual(["Shop", null]);
  });
});

describe("the order of devices", () => {
  const names = () => screen.getAllByRole("menuitemradio").map((item) => item.textContent);

  test("is changed from the keyboard in the switcher, which stays open", async () => {
    const attic = makeRemote({ id: 3, name: "attic" });
    server.remotes = [box, nas, attic];
    const all = new Map([box, nas, attic].map((remote) => [remote.id, remote]));
    backend.handle("order_remotes", (args) => (args?.remoteIds as number[]).map((id) => all.get(id)));
    const user = renderApp("/remotes/1");
    await heading("web");
    nav().getByRole("button", { name: "box" }).focus();
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("menuitem", { name: "Move up box" })).toHaveAttribute("aria-disabled", "true");
    screen.getByRole("menuitem", { name: "Move down box" }).focus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(names()).toEqual(["This Mac", "nas", "box", "attic"]));
    await user.keyboard("{Enter}");
    await waitFor(() => expect(names()).toEqual(["This Mac", "nas", "attic", "box"]));
    expect(backend.callsTo("order_remotes")).toEqual([{ remoteIds: [2, 1, 3] }, { remoteIds: [2, 3, 1] }]);
    await user.keyboard("{Escape}");
    expect(nav().getByRole("button", { name: "box" })).toHaveFocus();
  });
});
