import { describe, expect, test } from "bun:test";
import { screen, waitFor, within } from "@testing-library/react";
import { backend } from "@/test/backend";
import { makeCommand, makeRemoteProject, makeRemoteSnapshot, makeServiceUnit } from "@/test/fixtures";
import { heading, renderApp, server, useRemoteApp } from "@/test/remote-app";
import type { RemoteProject } from "@/types";

useRemoteApp();

const PAGE = "/remotes/1/projects/%2Fsrv%2Fweb";
const PROFILE = { id: "p1", name: "Web + API", commands: [makeCommand()] };

/** The unit LocalDeck started the project's command in. */
const commandUnit = () =>
  makeServiceUnit({
    id: "user:localdeck-dir_srv_web-1.service",
    name: "localdeck-dir_srv_web-1.service",
    managed: true,
    projectId: "/srv/web",
  });

const show = (project: Partial<RemoteProject>) => {
  server.answers[1] = makeRemoteSnapshot({ projects: [makeRemoteProject(project)] });
};

const actions = () => within(screen.getByRole("group", { name: "Project actions" }));

describe("restarting a running remote project", () => {
  test("restarts with a launch profile", async () => {
    backend.reply("start_remote_project", { result: "done", message: "web was restarted." });
    show({ units: [commandUnit()], launchProfiles: [PROFILE] });
    const user = renderApp(PAGE);
    await heading("web");

    await user.click(actions().getByRole("button", { name: "Restart options" }));
    await user.click(await screen.findByRole("menuitem", { name: "Web + API" }));

    await waitFor(() =>
      expect(backend.callsTo("start_remote_project")).toEqual([
        { remoteId: 1, projectId: "/srv/web", profileId: "p1", port: null, restart: true },
      ]),
    );
    expect(backend.callsTo("control_remote")).toEqual([]);
    expect(await screen.findByText("web was restarted.")).toBeInTheDocument();
  });

  test("a refused profile restart names the project and profile", async () => {
    backend.fail("start_remote_project", {
      code: "UNSUPPORTED_OPERATION",
      message: "It can't be restarted.",
    });
    show({ units: [commandUnit()], launchProfiles: [PROFILE] });
    const user = renderApp(PAGE);
    await heading("web");

    await user.click(actions().getByRole("button", { name: "Restart options" }));
    await user.click(await screen.findByRole("menuitem", { name: "Web + API" }));

    expect(await screen.findByText("Restart web (Web + API): It can't be restarted.")).toBeInTheDocument();
  });

  test("restarts a profile on a free port without calling its own port a conflict", async () => {
    backend.reply("suggest_remote_free_port", 3001);
    backend.reply("start_remote_project", { result: "done", message: "web was restarted." });
    show({ units: [commandUnit()], launchProfiles: [PROFILE] });
    const user = renderApp(PAGE);
    await heading("web");

    await user.click(actions().getByRole("button", { name: "Restart options" }));
    await user.click(await screen.findByRole("menuitem", { name: "Web + API…" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Restart on a free port" }));
    const field = dialog.getByRole("textbox", { name: "Port" });
    await waitFor(() => expect(field).toHaveValue("3001"));
    await user.clear(field);
    await user.type(field, "3000");
    expect(screen.queryByText(/already in use/)).not.toBeInTheDocument();
    await user.click(dialog.getByRole("button", { name: "Restart" }));

    await waitFor(() =>
      expect(backend.callsTo("start_remote_project")).toEqual([
        { remoteId: 1, projectId: "/srv/web", profileId: "p1", port: 3000, restart: true },
      ]),
    );
    expect(backend.callsTo("suggest_remote_free_port")).toEqual([{ remoteId: 1, preferred: 3000 }]);
    expect(backend.callsTo("suggest_free_port")).toEqual([]);
  });

  test("restarts the primary command on a free port from the overflow menu", async () => {
    backend.reply("suggest_remote_free_port", 3000);
    backend.reply("start_remote_project", { result: "done", message: "web was restarted." });
    show({ units: [commandUnit()], primaryCommand: makeCommand() });
    const user = renderApp(PAGE);
    await heading("web");

    await user.click(actions().getByRole("button", { name: "More actions" }));
    expect(screen.queryByRole("menuitem", { name: "Start on a free port…" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("menuitem", { name: "Restart on a free port…" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Restart on a free port" }));
    await waitFor(() => expect(dialog.getByRole("textbox", { name: "Port" })).toHaveValue("3000"));
    await user.click(dialog.getByRole("button", { name: "Restart" }));

    await waitFor(() =>
      expect(backend.callsTo("start_remote_project")).toEqual([
        { remoteId: 1, projectId: "/srv/web", profileId: null, port: 3000, restart: true },
      ]),
    );
  });
});
