import { beforeEach, describe, expect, test } from "bun:test";
import { act, screen, waitFor } from "@testing-library/react";
import { Route, Routes } from "react-router";
import { useRemoteStore } from "@/stores/remote-store";
import { useRuntimeStore } from "@/stores/runtime-store";
import { backend } from "@/test/backend";
import {
  makePort,
  makeRemote,
  makeRemotePort,
  makeRemoteSnapshot,
  makeSnapshot,
  makeTool,
  makeTunnel,
  makeTunnels,
} from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import type { PortInfo, RemotePort, RemoteSnapshot } from "@/types";
import { RemoteShareDialog } from "./remote-share-dialog";

const remote = makeRemote();
const radio = (name: RegExp) => screen.getByRole("radio", { name });
const requests = () => backend.callsTo("share_remote_port");

beforeEach(() => backend.reply("share_remote_port", "share:1"));

async function open(
  port: Partial<RemotePort> = {},
  snapshot: Partial<RemoteSnapshot> = {},
  localPorts: PortInfo[] = [],
) {
  useRemoteStore.setState({
    remotes: [remote],
    views: { 1: { snapshot: makeRemoteSnapshot(snapshot), error: null, asked: false, reading: null } },
  });
  const view = renderWithProviders(
    <Routes>
      <Route path="/" element={<RemoteShareDialog remote={remote} port={makeRemotePort({ port: 8080, ...port })} />} />
      <Route path="/tunnels" element={<p>Local tunnels</p>} />
    </Routes>,
    { snapshot: makeSnapshot({ ports: localPorts }), toaster: true },
  );
  await view.user.click(screen.getByRole("button", { name: "Share… :8080" }));
  expect(screen.getByRole("dialog", { name: "Share :8080 on box" })).toBeInTheDocument();
  return view;
}

const request = (provider: string, overrides: object = {}) => ({
  remoteId: 1,
  request: {
    portId: "tcp:8080",
    provider,
    allowedEmails: [],
    localHostHeader: false,
    localPort: null,
    ...overrides,
  },
});

describe("the four ways", () => {
  test("opening it here comes first and publishes nothing; the keyboard can confirm it at once", async () => {
    const { user } = await open();
    expect(radio(/Open on this Mac/)).toBeChecked();
    expect(radio(/Open on this Mac/)).toHaveFocus();
    expect(radio(/Open on this Mac/)).toHaveAccessibleDescription(/This Mac only At localhost:8080, through SSH/);
    await user.keyboard("{Enter}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(requests()).toEqual([request("sshForward")]);
  });

  test("doesn't promise a port that something uses here", async () => {
    await open({}, {}, [makePort({ port: 8080 })]);
    expect(screen.getByText(/At localhost:8080 or the next free port/)).toBeInTheDocument();
  });

  test("a quick tunnel takes invited emails and the host header, and says where it runs", async () => {
    const { user } = await open();
    await user.click(radio(/Quick/));
    expect(screen.getByText("Runs on box until you stop it or quit LocalDeck.")).toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: "Only invited emails" }));
    await user.type(screen.getByRole("textbox", { name: "Email addresses" }), "ada@example.com");
    await user.click(screen.getByRole("checkbox", { name: /localhost/ }));
    await user.click(screen.getByRole("button", { name: "Share with invited emails" }));
    expect(requests()).toEqual([
      request("cloudflareQuick", { allowedEmails: ["ada@example.com"], localHostHeader: true }),
    ]);
  });

  test.each([
    ["Serve", "Share on tailnet", "tailscaleServe"],
    ["Funnel", "Share publicly", "tailscaleFunnel"],
  ])("%s stays on after LocalDeck quits, and the server is read again", async (name, action, provider) => {
    const { user } = await open();
    await user.click(radio(new RegExp(name)));
    expect(screen.getByText("Stays on after LocalDeck quits, until you stop it.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: action }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(requests()).toEqual([request(provider)]);
    expect(useRemoteStore.getState().asks).toBe(1);
  });
});

describe("what can't be used", () => {
  test("a tool of the server says what to run there, and never offers to sign in this machine", async () => {
    await open({}, {
      cloudflared: makeTool({ signIn: "possible" }),
      tailscale: makeTool({
        state: "notReady",
        message: "Tailscale is signed out.",
        fixCommand: "sudo tailscale login",
        signIn: "possible",
      }),
    });
    expect(radio(/Serve/)).toBeDisabled();
    expect(radio(/Serve/)).toHaveAccessibleDescription(/Tailscale is signed out/);
    expect(screen.getByText("Run this on box:")).toBeInTheDocument();
    expect(screen.getByText("sudo tailscale login")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Sign in/ })).not.toBeInTheDocument();
    expect(radio(/Quick/)).toBeEnabled();
  });

  test("a port outside the server's loopback can only be opened here", async () => {
    await open({ onLoopback: false, addresses: ["100.64.0.7"] });
    for (const name of [/Quick/, /Serve/, /Funnel/]) {
      expect(radio(name)).toBeDisabled();
      expect(radio(name)).toHaveAccessibleDescription(/It listens on 100\.64\.0\.7 only/);
    }
    expect(screen.getByRole("button", { name: "Open on this Mac" })).toBeEnabled();
  });
});

describe("failures", () => {
  test("a refusal stays in the dialog with the command for the server", async () => {
    backend.fail("share_remote_port", {
      code: "REMOTE_UNAVAILABLE",
      message: "This account may not change Tailscale on box.",
      context: { fixCommand: "sudo tailscale set --operator=$USER" },
    });
    const { user } = await open();
    await user.click(radio(/Serve/));
    await user.click(screen.getByRole("button", { name: "Share on tailnet" }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("This account may not change Tailscale on box.");
    expect(alert).toHaveTextContent("Run this on box:sudo tailscale set --operator=$USER");
    expect(screen.getByRole("button", { name: "Copy command" })).toBeInTheDocument();
    expect(radio(/Serve/)).toBeChecked();
  });

  test("Cancel stops waiting, says the share may still finish, and reads the server when it settles", async () => {
    let finish = (_id: string) => {};
    backend.handle("share_remote_port", () => new Promise<string>((resolve) => (finish = resolve)));
    const { user } = await open();
    await user.click(radio(/Serve/));
    await user.click(screen.getByRole("button", { name: "Share on tailnet" }));
    expect(screen.getByText(/What was already sent may still finish/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(await screen.findByText("Stopped waiting")).toBeInTheDocument();
    expect(useRemoteStore.getState().asks).toBe(0);

    await act(async () => finish("serve:443:/"));
    expect(useRemoteStore.getState().asks).toBe(1);
  });

  test("Escape stops waiting, and a failure afterwards is reported and refreshes", async () => {
    let refuse = (_failure: unknown) => {};
    backend.handle("share_remote_port", () => new Promise<string>((_, reject) => (refuse = reject)));
    const { user } = await open();
    await user.click(screen.getByRole("button", { name: "Open on this Mac" }));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(await screen.findByText("Stopped waiting")).toBeInTheDocument();

    await act(async () => refuse({ code: "REMOTE_UNAVAILABLE", message: "The server didn't answer." }));
    expect(await screen.findByText(/Share :8080 on box: The server didn't answer\./)).toBeInTheDocument();
    expect(useRemoteStore.getState().asks).toBe(1);
  });

  test("a stopped request settling later doesn't close or reset a reopened dialog", async () => {
    const pending: { resolve: (id: string) => void }[] = [];
    backend.handle("share_remote_port", () => new Promise<string>((resolve) => pending.push({ resolve })));
    const { user } = await open();
    await user.click(screen.getByRole("button", { name: "Open on this Mac" }));
    await user.keyboard("{Escape}");

    await user.click(screen.getByRole("button", { name: "Share… :8080" }));
    await user.click(screen.getByRole("button", { name: "Open on this Mac" }));
    expect(screen.getByRole("dialog", { name: "Share :8080 on box" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Starting…" })).toBeDisabled();

    await act(async () => pending[0].resolve("share:1"));
    expect(screen.getByRole("dialog", { name: "Share :8080 on box" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Starting…" })).toBeDisabled();
    expect(useRemoteStore.getState().asks).toBe(1);
    expect(requests()).toHaveLength(2);

    await act(async () => pending[1].resolve("share:2"));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  test("a forward that ends after the dialog closed is reported, with a way to where it is listed", async () => {
    const { user } = await open();
    await user.click(screen.getByRole("button", { name: "Open on this Mac" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    const failed = makeTunnel({ remoteId: 1, provider: "sshForward", status: "failed", error: "The connection was lost." });
    act(() =>
      useRuntimeStore.getState().setSnapshot(makeSnapshot({ tunnels: makeTunnels({ tunnels: [failed] }) })),
    );
    expect(await screen.findByText("Couldn't open :8080 of box on this Mac")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show tunnels" }));
    expect(screen.getByText("Local tunnels")).toBeInTheDocument();
  });
});
