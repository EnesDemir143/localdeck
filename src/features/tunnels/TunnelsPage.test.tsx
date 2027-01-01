import { afterEach, beforeEach, describe, expect, jest, test } from "bun:test";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { backend } from "@/test/backend";
import { makePort, makeProject, makeRemote, makeRemotePort, makeRemoteSnapshot, makeScanner, makeSnapshot, makeTool, makeTunnel, makeTunnels } from "@/test/fixtures";
import { useRemoteStore } from "@/stores/remote-store";
import { renderWithProviders, seedRuntime } from "@/test/render";
import type { AppSnapshot, Tunnel, TunnelLogLine, TunnelOverview, TunnelTool } from "@/types";
import { TunnelsPage } from "./TunnelsPage";

const plane = makeTunnel({
  id: "named:a",
  provider: "cloudflareNamed",
  name: "plane",
  localPort: null,
  routes: [
    { url: "https://plane.example.com", service: "http://localhost:3000", localPort: 3000 },
    { url: "https://api.example.com", service: "http://localhost:4000", localPort: 4000 },
    { url: "https://nas.example.com", service: "http://192.168.1.5:80", localPort: null },
  ],
});
const stopped = (overrides: Partial<Tunnel> = {}) =>
  makeTunnel({ ...plane, status: "stopped", canStart: true, canStop: false, hasLog: false, ...overrides });

const withTunnels = (
  tunnels: Tunnel[],
  overview: Partial<TunnelOverview> = {},
  snapshot: Partial<AppSnapshot> = {},
): AppSnapshot =>
  makeSnapshot({ ports: [makePort({ port: 3000 })], ...snapshot, tunnels: makeTunnels({ tunnels, ...overview }) });

beforeEach(() => backend.reply("refresh_tunnels", null));

afterEach(() => {
  jest.useRealTimers();
  Reflect.deleteProperty(document, "visibilityState");
});

async function setup(snapshot: AppSnapshot) {
  const view = renderWithProviders(<TunnelsPage />, { snapshot, toaster: true });
  await screen.findByRole("button", { name: "Refresh" });
  return view;
}

const row = (name: string) => within(screen.getByRole("listitem", { name }));
const button = (name: string) => screen.getByRole("button", { name });

/** Let promises settle, and the timers due within `ms` run. */
async function pass(ms = 0) {
  await act(async () => {
    jest.advanceTimersByTime(ms);
    for (let i = 0; i < 10; i++) await Promise.resolve();
  });
}

function show(state: DocumentVisibilityState) {
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
  document.dispatchEvent(new Event("visibilitychange"));
}

describe("refreshing", () => {
  const looks = () => backend.callsTo("refresh_tunnels");

  test("looks at once and 30 s after the last look ended, never twice at the same time", async () => {
    jest.useFakeTimers();
    let finish = () => {};
    backend.handle("refresh_tunnels", () => new Promise<void>((resolve) => (finish = resolve)));
    const { unmount } = renderWithProviders(<TunnelsPage />);
    await pass();
    expect(looks()).toEqual([{ account: true }]);
    expect(button("Refreshing…")).toBeDisabled();

    await pass(60_000);
    expect(looks()).toHaveLength(1);
    finish();
    await pass();
    await pass(29_000);
    expect(looks()).toHaveLength(1);
    await pass(1_000);
    expect(looks()).toHaveLength(2);

    // Joins the look that is under way.
    fireEvent.click(button("Refresh"));
    await pass();
    expect(looks()).toHaveLength(2);
    expect(button("Refreshing…")).toBeDisabled();
    finish();
    await pass();
    fireEvent.click(button("Refresh"));
    await pass();
    expect(looks()).toHaveLength(3);

    unmount();
    finish();
    await pass(60_000);
    expect(looks()).toHaveLength(3);
  });

  test("pauses while the page is hidden, and catches up only when a look is due", async () => {
    jest.useFakeTimers();
    renderWithProviders(<TunnelsPage />);
    await pass();
    show("hidden");
    await pass(10_000);
    show("visible");
    await pass();
    expect(looks()).toHaveLength(1);

    show("hidden");
    await pass(120_000);
    expect(looks()).toHaveLength(1);
    show("visible");
    await pass();
    expect(looks()).toHaveLength(2);
  });

  test("a failed refresh keeps the list and says so until one works", async () => {
    backend.fail("refresh_tunnels", { code: "INTERNAL", message: "cloudflared didn't answer" });
    const { user } = await setup(withTunnels([makeTunnel()]));
    expect(screen.getByRole("alert")).toHaveTextContent("cloudflared didn't answer");
    expect(screen.getByRole("listitem", { name: ":3000" })).toBeInTheDocument();

    backend.reply("refresh_tunnels", null);
    await user.click(button("Refresh"));
    await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
  });
});

describe("rows", () => {
  test("a named tunnel lists every address with the projects behind it", async () => {
    backend.reply("open_tunnel_url", null);
    const owned = { port: 3000, ownership: "assigned" } as const;
    const { user } = await setup(
      withTunnels([plane], {}, {
        projects: [makeProject({ id: 1, name: "Alpha" }), makeProject({ id: 2, name: "Beta" })],
        ports: [
          makePort({ ...owned, id: "a", projectId: 1 }),
          makePort({ ...owned, id: "b", projectId: 2 }),
          makePort({ port: 4000 }),
        ],
      }),
    );
    const [first, second, third] = within(screen.getByRole("list", { name: "Addresses of plane" })).getAllByRole("listitem");
    expect(within(first).getByRole("link", { name: "Alpha" })).toHaveAttribute("href", "/projects/1");
    expect(within(first).getByRole("link", { name: "Beta" })).toHaveAttribute("href", "/projects/2");
    expect(first).toHaveTextContent("Public");
    expect(within(second).queryByRole("link")).not.toBeInTheDocument();
    expect(second).toHaveTextContent(":4000");
    expect(third).toHaveTextContent("192.168.1.5:80");

    await user.click(within(second).getByRole("button", { name: "Open https://api.example.com" }));
    expect(backend.callsTo("open_tunnel_url")).toEqual([{ tunnelId: "named:a", route: 1 }]);
  });

  test("says which local port is closed, but only when the ports can be read", async () => {
    await setup(withTunnels([plane]));
    expect(row("plane").getByText("Nothing is listening on :4000")).toBeInTheDocument();

    act(() => seedRuntime(withTunnels([plane], {}, { scanner: makeScanner({ socketsAvailable: false }), ports: [] })));
    expect(row("plane").queryByText(/Nothing is listening/)).not.toBeInTheDocument();
    expect(row("plane").getByText("Active")).toBeInTheDocument();
  });

  test("a stopped tunnel's address can be copied but not opened", async () => {
    await setup(withTunnels([stopped()]));
    expect(button("Copy https://plane.example.com")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open https://plane.example.com" })).not.toBeInTheDocument();
    expect(row("plane").queryByText(/Nothing is listening/)).not.toBeInTheDocument();
  });

  test("the QR code of an address opens in place", async () => {
    backend.reply("get_tunnel_qr", "data:image/svg+xml,<svg/>");
    const { user } = await setup(withTunnels([plane]));
    const toggle = button("QR code for api.example.com");
    await user.click(toggle);
    expect(await screen.findByRole("img", { name: "QR code for https://api.example.com" })).toBeInTheDocument();
    expect(backend.callsTo("get_tunnel_qr")).toEqual([{ tunnelId: "named:a", route: 1 }]);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    await user.click(toggle);
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });
});

describe("tunnels of remotes", () => {
  const forward = makeTunnel({
    id: "share:7",
    remoteId: 1,
    provider: "sshForward",
    reach: "thisDevice",
    routes: [{ url: "http://localhost:8080", service: "http://localhost:8080", localPort: 8080 }],
    localPort: 8080,
  });
  const see = (ports: number[]) =>
    useRemoteStore.setState({
      remotes: [makeRemote()],
      views: {
        1: {
          snapshot: makeRemoteSnapshot({ ports: ports.map((port) => makeRemotePort({ port })) }),
          error: null,
          asked: false,
          reading: null,
        },
      },
    });

  test("a forward is listed under its remote's name and judged by that machine's ports", async () => {
    see([8080]);
    backend.reply("stop_remote_tunnel", null);
    const elsewhere = makeTunnel({ id: "share:8", remoteId: 1, localPort: 9000, routes: [] });
    const { user } = await setup(withTunnels([forward, elsewhere]));
    const list = within(screen.getByRole("list", { name: "From your remotes" }));
    expect(list.getByText("Active")).toBeInTheDocument();
    expect(list.getByText("This Mac only")).toBeInTheDocument();
    expect(list.queryByRole("button", { name: /QR code/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("listitem", { name: /9000/ })).not.toBeInTheDocument();
    expect(screen.getByText("1 tunnel")).toBeInTheDocument();
    await user.click(button("Stop :8080 on box"));
    expect(backend.callsTo("stop_remote_tunnel")).toEqual([{ remoteId: 1, tunnelId: "share:7" }]);

    act(() => see([22]));
    expect(list.getByText("Nothing is listening on :8080")).toBeInTheDocument();
  });
});

describe("stopping and running", () => {
  const stops = () => backend.callsTo("stop_tunnel");
  const runs = () => backend.callsTo("run_named_tunnel");

  test("LocalDeck's own tunnel stops at once", async () => {
    backend.reply("stop_tunnel", null);
    const { user } = await setup(withTunnels([makeTunnel()]));
    expect(screen.queryByText(/Started outside LocalDeck/)).not.toBeInTheDocument();
    await user.click(button("Stop :3000"));
    expect(stops()).toEqual([{ tunnelId: "share:1" }]);
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  test("a tunnel started outside LocalDeck stops only after a confirmation that names the consequence", async () => {
    backend.reply("stop_tunnel", null);
    const { user } = await setup(withTunnels([{ ...plane, managed: false }]));
    expect(screen.getByText(/Started outside LocalDeck/)).toBeInTheDocument();
    await user.click(button("Stop plane"));
    const dialog = screen.getByRole("alertdialog", { name: "Stop plane?" });
    expect(dialog).toHaveTextContent("may start it again");
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(stops()).toHaveLength(0);

    await user.click(button("Stop plane"));
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Stop" }));
    expect(stops()).toEqual([{ tunnelId: "named:a" }]);
  });

  test("a tunnel that can't be stopped from here says why", async () => {
    await setup(withTunnels([{ ...plane, managed: false, canStop: false }]));
    expect(button("Stop")).toBeDisabled();
    expect(button("Stop")).toHaveAccessibleDescription("It can only be stopped where it was started");
  });

  test("a named tunnel runs at once unless another machine runs it", async () => {
    backend.reply("run_named_tunnel", null);
    const { user } = await setup(
      withTunnels([stopped(), stopped({ id: "named:b", name: "shared", runsElsewhere: true })]),
    );
    await user.click(button("Run plane"));
    expect(runs()).toEqual([{ tunnelId: "named:a", evenIfElsewhere: false }]);

    await user.click(button("Run shared"));
    const dialog = screen.getByRole("alertdialog", { name: "Run shared here too?" });
    expect(dialog).toHaveTextContent("split between both machines");
    expect(runs()).toHaveLength(1);
    await user.click(within(dialog).getByRole("button", { name: "Run here too" }));
    expect(runs()[1]).toEqual({ tunnelId: "named:b", evenIfElsewhere: true });
  });

  test("a failed tunnel says why and can be dismissed", async () => {
    backend.reply("stop_tunnel", null);
    const { user } = await setup(
      withTunnels([makeTunnel({ status: "failed", error: "The port is in use.", routes: [], canStop: false })]),
    );
    expect(row(":3000").getByRole("alert")).toHaveTextContent("The port is in use.");
    expect(screen.queryByRole("button", { name: /^Stop/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open Tailscale settings" })).not.toBeInTheDocument();
    await user.click(button("Dismiss :3000"));
    expect(stops()).toEqual([{ tunnelId: "share:1" }]);
  });

  test("a share the tailnet doesn't allow yet leads to its settings", async () => {
    backend.reply("open_tunnel_setup", null);
    const { user } = await setup(
      withTunnels([
        makeTunnel({ provider: "tailscaleFunnel", status: "failed", error: "Funnel is off.", needsSetup: true, routes: [] }),
      ]),
    );
    expect(screen.getByText(/then share the port again/)).toBeInTheDocument();
    await user.click(button("Open Tailscale settings"));
    expect(backend.callsTo("open_tunnel_setup")).toEqual([{ tunnelId: "share:1" }]);
  });
});

describe("log", () => {
  const line = (number: number, text: string): TunnelLogLine => ({ number, at: 1_700_000_000_000 + number, level: "info", text });
  const reads = () => backend.callsTo("get_tunnel_log");

  async function openLog(lines: TunnelLogLine[], tunnel = makeTunnel()) {
    jest.useFakeTimers();
    backend.reply("get_tunnel_log", lines);
    renderWithProviders(<TunnelsPage />, { snapshot: withTunnels([tunnel]) });
    await pass();
    fireEvent.click(button("Log of :3000"));
    await pass();
    return screen.getByRole("log", { name: "Log of :3000" });
  }

  test("adds new lines each second, keeps the old elements, and reads once more when the tunnel ends", async () => {
    const log = await openLog([line(1, "first"), line(2, "second")]);
    const second = within(log).getByText("second");

    // The oldest line has been dropped in the meantime.
    backend.reply("get_tunnel_log", [line(2, "second"), line(3, "third")]);
    await pass(1000);
    expect(within(log).getByText("third")).toBeInTheDocument();
    expect(within(log).getByText("second")).toBe(second);
    expect(within(log).queryByText("first")).not.toBeInTheDocument();
    expect(reads()).toHaveLength(2);

    backend.reply("get_tunnel_log", [line(2, "second"), line(3, "third"), line(4, "last words")]);
    act(() => seedRuntime(withTunnels([makeTunnel({ status: "failed", error: "It ended." })])));
    await pass();
    expect(within(log).getByText("last words")).toBeInTheDocument();
    await pass(10_000);
    expect(reads()).toHaveLength(3);
  });

  test("one request at a time, and none once it is closed", async () => {
    let finish: (lines: TunnelLogLine[]) => void = () => {};
    await openLog([]);
    backend.handle("get_tunnel_log", () => new Promise((resolve) => (finish = resolve)));
    await pass(5000);
    expect(reads()).toHaveLength(2);
    await act(async () => finish([]));
    await pass(1000);
    expect(reads()).toHaveLength(3);

    fireEvent.click(button("Log of :3000"));
    await act(async () => finish([]));
    await pass(5000);
    expect(reads()).toHaveLength(3);
  });

  test("follows the end until the user scrolls up", async () => {
    const log = await openLog([line(1, "first")]);
    let height = 500;
    Object.defineProperties(log, { scrollHeight: { get: () => height }, clientHeight: { value: 100 } });
    const grow = async (number: number) => {
      height += 100;
      backend.reply("get_tunnel_log", [line(number, `line ${number}`)]);
      await pass(1000);
    };
    await grow(2);
    expect(log.scrollTop).toBe(600);

    log.scrollTop = 50;
    fireEvent.scroll(log);
    await grow(3);
    expect(log.scrollTop).toBe(50);

    log.scrollTop = 600;
    fireEvent.scroll(log);
    await grow(4);
    expect(log.scrollTop).toBe(800);
  });

  test("says when there is nothing in it, and keeps the lines when reading fails", async () => {
    const log = await openLog([]);
    expect(log).toHaveTextContent("Nothing logged yet");
    backend.reply("get_tunnel_log", [line(1, "first")]);
    await pass(1000);
    backend.fail("get_tunnel_log", { code: "INTERNAL", message: "no answer" });
    await pass(1000);
    expect(log).toHaveTextContent("first");
    expect(screen.getByRole("alert")).toHaveTextContent("no answer");
  });
});

describe("tools and the empty page", () => {
  const tool = makeTool({ version: "1" });

  test("only tools that need something are mentioned, with the command that helps", async () => {
    await setup(
      withTunnels([], {
        accountChecked: false,
        cloudflared: { ...tool, message: "Sign in to see your named tunnels.", fixCommand: "cloudflared tunnel login" },
        tailscale: { ...tool, state: "unknown", version: null },
      }),
    );
    const notices = within(screen.getByRole("list", { name: "Tunnel tools" })).getAllByRole("listitem");
    expect(notices).toHaveLength(1);
    expect(notices[0]).toHaveTextContent("Sign in to see your named tunnels.");
    expect(notices[0]).toHaveTextContent("cloudflared tunnel login");
    expect(within(notices[0]).getByRole("button", { name: "Copy command for Cloudflare" })).toBeInTheDocument();
  });

  test("a signed-out tool can be signed in to, and the login waited for or cancelled", async () => {
    backend.reply("sign_in_tool", null);
    backend.reply("cancel_sign_in", null);
    const withSignIn = (signIn: TunnelTool["signIn"], signInError: string | null = null) =>
      withTunnels([], { cloudflared: { ...tool, signIn, signInError } });
    const { user } = await setup(withSignIn("possible"));
    expect(screen.getByText("An address on your own domain needs your Cloudflare account.")).toBeInTheDocument();
    await user.click(button("Sign in to Cloudflare…"));
    expect(backend.callsTo("sign_in_tool")).toEqual([{ tool: "cloudflared" }]);

    act(() => seedRuntime(withSignIn("waiting")));
    expect(screen.getByText("Waiting for Cloudflare in your browser…")).toBeInTheDocument();
    expect(button("Cancel signing in to Cloudflare")).toHaveFocus();
    await user.click(button("Cancel signing in to Cloudflare"));
    expect(backend.callsTo("cancel_sign_in")).toEqual([{ tool: "cloudflared" }]);

    act(() => seedRuntime(withSignIn("possible", "The page was closed.")));
    expect(screen.getByText("Signing in didn't work: The page was closed.")).toBeInTheDocument();
    act(() => seedRuntime(withSignIn("notNeeded")));
    expect(screen.queryByRole("list", { name: "Tunnel tools" })).not.toBeInTheDocument();
  });

  test("nothing is said about tools that work, and the empty page waits for the first look", async () => {
    let finish = () => {};
    backend.handle("refresh_tunnels", () => new Promise<void>((resolve) => (finish = resolve)));
    renderWithProviders(<TunnelsPage />);
    await waitFor(() => expect(backend.callsTo("refresh_tunnels")).toHaveLength(1));
    expect(screen.queryByText("Nothing is shared")).not.toBeInTheDocument();
    await act(async () => finish());
    expect(await screen.findByRole("heading", { name: "Nothing is shared" })).toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Tunnel tools" })).not.toBeInTheDocument();
  });
});
