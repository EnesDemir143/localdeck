import { describe, expect, test } from "bun:test";
import { cleanup, screen } from "@testing-library/react";
import { backend } from "@/test/backend";
import { makeRemoteSnapshot, makeSnapshot, makeTunnel, makeTunnels } from "@/test/fixtures";
import { useRemoteStore } from "@/stores/remote-store";
import { renderWithProviders } from "@/test/render";
import type { Tunnel } from "@/types";
import { PortShares } from "./port-shares";

const show = (tunnel: Partial<Tunnel>) =>
  renderWithProviders(<PortShares port={3000} />, {
    snapshot: makeSnapshot({ tunnels: makeTunnels({ tunnels: [makeTunnel(tunnel)] }) }),
  });

test("a connecting share has no address to open or copy yet, but can be stopped", async () => {
  backend.reply("stop_tunnel", undefined);
  const { user } = show({ status: "connecting", routes: [] });
  expect(screen.getByText("Connecting…")).toBeInTheDocument();
  expect(screen.getByText("Public")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Copy/ })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Stop sharing :3000" }));
  expect(backend.callsTo("stop_tunnel")).toEqual([{ tunnelId: "share:1" }]);
});

test("an address printed before the connection is up isn't a link yet", () => {
  show({ status: "connecting" });
  expect(screen.getByText("quick-fox.trycloudflare.com")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "quick-fox.trycloudflare.com" })).not.toBeInTheDocument();
});

test("an active share opens the route that leads to this port", async () => {
  backend.reply("open_tunnel_url", undefined);
  const { user } = show({
    id: "named:a",
    provider: "cloudflareNamed",
    localPort: null,
    routes: [
      { url: "https://api.example.com", service: "http://localhost:4000", localPort: 4000 },
      { url: "https://web.example.com", service: "http://localhost:3000", localPort: 3000 },
    ],
  });
  expect(screen.queryByText("api.example.com")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "web.example.com" }));
  expect(backend.callsTo("open_tunnel_url")).toEqual([{ tunnelId: "named:a", route: 1 }]);
  expect(screen.getByRole("button", { name: "Copy https://web.example.com" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Stop sharing https://web.example.com" })).toBeEnabled();
});

test("a share the tailnet has to allow first leads to the Tailscale settings", async () => {
  backend.reply("open_tunnel_setup", undefined);
  const { user } = show({ provider: "tailscaleFunnel", status: "connecting", routes: [], needsSetup: true });
  expect(screen.getByText("Your tailnet has to allow Tailscale Funnel first.")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Open Tailscale settings" }));
  expect(backend.callsTo("open_tunnel_setup")).toEqual([{ tunnelId: "share:1" }]);
});

test("one started outside LocalDeck shows its address and reach, and can't be stopped here", () => {
  show({ id: "process:7", managed: false });
  expect(screen.getByRole("button", { name: "quick-fox.trycloudflare.com" })).toBeInTheDocument();
  expect(screen.getByText("Public")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /Stop|Copy/ })).not.toBeInTheDocument();
});

describe("the same port number on a remote", () => {
  const here = makeTunnel();
  const there = makeTunnel({
    id: "share:2",
    remoteId: 1,
    routes: [{ url: "https://box-fox.trycloudflare.com", service: "http://localhost:3000", localPort: 3000 }],
  });
  const snapshot = makeSnapshot({ tunnels: makeTunnels({ tunnels: [here, there] }) });

  test("isn't mixed up with the one of this machine, and stops on the remote", async () => {
    backend.reply("stop_remote_tunnel", undefined);
    renderWithProviders(<PortShares port={3000} />, { snapshot });
    expect(screen.getByText("quick-fox.trycloudflare.com")).toBeInTheDocument();
    expect(screen.queryByText("box-fox.trycloudflare.com")).not.toBeInTheDocument();
    cleanup();

    const { user } = renderWithProviders(<PortShares port={3000} remoteId={1} />, { snapshot });
    expect(screen.queryByText("quick-fox.trycloudflare.com")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Stop sharing https://box-fox.trycloudflare.com" }));
    expect(backend.callsTo("stop_remote_tunnel")).toEqual([{ remoteId: 1, tunnelId: "share:2" }]);
    expect(backend.callsTo("stop_tunnel")).toEqual([]);
  });

  test("one only the server told about can't be opened from here, and is listed once when LocalDeck runs it", () => {
    const found = makeTunnel({ ...there, id: "named:a", name: "web", provider: "cloudflareNamed" });
    useRemoteStore.setState({
      views: { 1: { snapshot: makeRemoteSnapshot({ tunnels: [found, there] }), error: null, asked: false, reading: null } },
    });
    renderWithProviders(<PortShares port={3000} remoteId={1} />, { snapshot });
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    expect(screen.getAllByRole("button", { name: "box-fox.trycloudflare.com" })).toHaveLength(1);
  });
});
