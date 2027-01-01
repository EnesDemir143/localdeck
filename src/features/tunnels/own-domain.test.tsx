import { afterEach, beforeEach, describe, expect, jest, test } from "bun:test";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { useRuntimeStore } from "@/stores/runtime-store";
import { backend } from "@/test/backend";
import { FIXTURE_NOW, makePort, makeRunningProject, makeSnapshot, makeTool, makeTunnel, makeTunnels } from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import type { DomainCheck, StackTag, TunnelOverview } from "@/types";
import { ShareDialog } from "./share-dialog";
import { lastShare } from "./share-options";

const HOST = "shop.example.com";
const port = makePort({ port: 3000, projectId: 1, isHttp: true, url: "http://localhost:3000" });
const answer = (overrides: Partial<DomainCheck> = {}): DomainCheck => ({
  hostName: HOST,
  protected: false,
  message: "The address isn't known yet. This can take a minute.",
  checkedAt: FIXTURE_NOW,
  ...overrides,
});
const snapshot = (tunnels: Partial<TunnelOverview> = {}, stack: StackTag[] = []) =>
  makeSnapshot({ projects: [makeRunningProject({ stack })], ports: [port], tunnels: makeTunnels(tunnels) });

const button = (name: string) => screen.getByRole("button", { name });
const radio = (name: RegExp) => screen.getByRole("radio", { name });
const shares = () => backend.callsTo("share_on_domain").map((args) => args?.request);
const checks = () => backend.callsTo("check_domain");

let focused = true;
/** Let promises settle, and the timers due within `ms` run. */
async function pass(ms = 0) {
  await act(async () => {
    jest.advanceTimersByTime(ms);
    for (let i = 0; i < 10; i++) await Promise.resolve();
  });
}

beforeEach(() => {
  lastShare.provider = null;
  focused = true;
  Object.defineProperty(document, "hasFocus", { configurable: true, value: () => focused });
  backend.reply("refresh_tunnels", undefined);
  backend.reply("prepare_domain", answer());
  backend.reply("check_domain", answer());
  backend.reply("share_on_domain", "named:1");
});
afterEach(async () => {
  // A dialog gives the focus back in a timer, which must not be lost with the fake clock.
  await pass(1);
  jest.useRealTimers();
  Reflect.deleteProperty(document, "hasFocus");
});

async function openDialog(tunnels: Partial<TunnelOverview> = {}, stack: StackTag[] = []) {
  jest.useFakeTimers();
  renderWithProviders(<ShareDialog port={port} />, { snapshot: snapshot(tunnels, stack), toaster: true });
  fireEvent.click(button("Share… :3000"));
  await pass();
  fireEvent.click(radio(/Your own domain/));
}
const enter = (address: string) =>
  fireEvent.change(screen.getByRole("combobox", { name: "Address" }), { target: { value: address } });

async function openProtection() {
  await openDialog();
  enter(HOST);
  fireEvent.click(button("Continue"));
  await pass();
  expect(screen.getByRole("dialog", { name: `Protect ${HOST}` })).toBeInTheDocument();
}

describe("the address and who can open it", () => {
  test("only allowed people by default, and the row says so", async () => {
    await openDialog();
    expect(radio(/Only people allowed/)).toBeChecked();
    expect(radio(/Your own domain/)).toHaveAccessibleDescription(/Allowed people only/);
    fireEvent.click(radio(/Anyone with the link/));
    expect(radio(/Your own domain/)).toHaveAccessibleDescription(/Public/);
    expect(screen.getByText(/Anyone with the link can reach this server/)).toBeInTheDocument();
    expect(button("Share publicly")).toBeEnabled();
  });

  test("needs an address before anything is asked of Cloudflare", async () => {
    await openDialog();
    enter("  ");
    fireEvent.click(button("Continue"));
    await pass();
    expect(screen.getByRole("alert")).toHaveTextContent("Enter an address");
    expect(screen.getByRole("combobox", { name: "Address" })).toHaveFocus();
    expect(backend.callsTo("prepare_domain")).toEqual([]);
  });

  test("a public one is reserved and shared in one go, under the name Cloudflare reserved", async () => {
    await openDialog({}, [{ id: "vite", label: "Vite" }]);
    enter(" Shop.example.com ");
    fireEvent.click(radio(/Anyone with the link/));
    fireEvent.click(button("Share publicly"));
    await pass();
    expect(backend.callsTo("prepare_domain")).toEqual([{ hostName: "Shop.example.com" }]);
    expect(shares()).toEqual([{ portId: "tcp:3000", hostName: HOST, protected: false, localHostHeader: true }]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  test("one that is protected already is shared without the second step", async () => {
    backend.reply("prepare_domain", answer({ protected: true, message: null }));
    await openDialog();
    enter(HOST);
    fireEvent.click(button("Continue"));
    await pass();
    expect(shares()).toEqual([{ portId: "tcp:3000", hostName: HOST, protected: true, localHostHeader: false }]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  test("a refused address is explained, keeps what was typed and shares nothing", async () => {
    backend.fail("prepare_domain", { code: "INVALID_INPUT", message: "shop.example.com has a record already." });
    await openDialog();
    enter(HOST);
    fireEvent.click(button("Continue"));
    await pass();
    expect(screen.getByRole("alert")).toHaveTextContent("has a record already");
    expect(screen.getByRole("combobox", { name: "Address" })).toHaveValue(HOST);
    expect(shares()).toEqual([]);
  });

  test("only addresses LocalDeck has set up are offered", async () => {
    const named = { provider: "cloudflareNamed", status: "stopped" } as const;
    const routes = (host: string) => [{ url: `https://${host}`, service: "http://localhost:3000", localPort: 3000 }];
    await openDialog({
      tunnels: [
        makeTunnel({ ...named, id: "named:1", name: HOST, routes: routes(HOST) }),
        makeTunnel({ ...named, id: "named:2", name: "plane", routes: routes("plane.example.com") }),
      ],
    });
    const options = [...document.querySelectorAll("datalist option")].map((option) => option.getAttribute("value"));
    expect(options).toEqual([HOST]);
  });
});

describe("the protection step", () => {
  test("nothing can be shared until the address is protected, and the reason is said", async () => {
    await openProtection();
    expect(screen.getByRole("heading", { name: `Protect ${HOST}` })).toHaveFocus();
    const share = button("Share with allowed people");
    expect(share).toBeDisabled();
    expect(share).toHaveAccessibleDescription(/Not protected yet.*This can take a minute/);
    expect(shares()).toEqual([]);

    backend.reply("check_domain", answer({ protected: true, message: null }));
    await pass(5000);
    expect(screen.getByText("Protected by Cloudflare Access")).toBeInTheDocument();
    expect(shares()).toEqual([]);
    fireEvent.click(share);
    await pass();
    expect(shares()).toEqual([{ portId: "tcp:3000", hostName: HOST, protected: true, localHostHeader: false }]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  test("checks 5 s after the last answer, never twice at once, and stops when protected or closed", async () => {
    let finish = (_check: DomainCheck) => {};
    backend.handle("check_domain", () => new Promise((resolve) => (finish = resolve)));
    await openProtection();
    await pass(4900);
    expect(checks()).toHaveLength(0);
    await pass(100);
    expect(checks()).toEqual([{ hostName: HOST }]);
    await pass(30_000);
    // Joins the check that is under way.
    fireEvent.click(button("Check again"));
    await pass();
    expect(checks()).toHaveLength(1);
    expect(button("Checking…")).toBeInTheDocument();

    await act(async () => finish(answer()));
    await pass(5000);
    expect(checks()).toHaveLength(2);
    await act(async () => finish(answer({ protected: true, message: null })));
    await pass(60_000);
    expect(checks()).toHaveLength(2);

    // It can also be lost again.
    fireEvent.click(button("Check again"));
    await act(async () => finish(answer()));
    expect(button("Share with allowed people")).toBeDisabled();
    fireEvent.click(button("Close"));
    await pass(60_000);
    expect(checks()).toHaveLength(3);
    expect(shares()).toEqual([]);
  });

  test("rests while the user is in the browser, and looks at once on the way back", async () => {
    await openProtection();
    focused = false;
    fireEvent(window, new Event("blur"));
    await pass(60_000);
    expect(checks()).toHaveLength(0);
    focused = true;
    fireEvent(window, new Event("focus"));
    await pass(1);
    expect(checks()).toHaveLength(1);
  });

  test("a check that fails counts as not protected", async () => {
    backend.fail("check_domain", { code: "INTERNAL", message: "no network" });
    await openProtection();
    await pass(5000);
    expect(screen.getByRole("status")).toHaveTextContent("Couldn't check: no network");
    expect(button("Share with allowed people")).toBeDisabled();
  });

  test("the repeated checks don't touch what screen readers announce", async () => {
    await openProtection();
    const status = screen.getByRole("status");
    const before = status.innerHTML;
    for (let i = 0; i < 3; i++) await pass(5000);
    expect(checks()).toHaveLength(3);
    expect(status.innerHTML).toBe(before);
    expect(within(status).queryByText(/^Checked/)).not.toBeInTheDocument();
  });

  test("Back keeps the address, puts the keyboard on the choice and shares nothing", async () => {
    await openProtection();
    fireEvent.click(button("Back"));
    await pass();
    expect(screen.getByRole("dialog", { name: "Share :3000" })).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Address" })).toHaveValue(HOST);
    expect(radio(/Your own domain/)).toHaveFocus();
    await pass(60_000);
    expect(checks()).toEqual([]);
    expect(shares()).toEqual([]);
  });
});

describe("stopping the wait", () => {
  test("closing while the address is prepared stops before sharing, and refreshes", async () => {
    let finish = (_check: DomainCheck) => {};
    backend.handle("prepare_domain", () => new Promise<DomainCheck>((resolve) => (finish = resolve)));
    await openDialog();
    enter(HOST);
    fireEvent.click(button("Continue"));
    await pass();
    expect(button("Preparing…")).toBeDisabled();
    expect(screen.getByText(/What was already sent may still finish/)).toBeInTheDocument();
    expect(button("Cancel")).toBeEnabled();

    fireEvent.click(button("Cancel"));
    await pass();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByText("Stopped waiting")).toBeInTheDocument();
    const looks = backend.callsTo("refresh_tunnels").length;
    await act(async () => finish(answer()));
    await pass();
    expect(shares()).toEqual([]);
    expect(backend.callsTo("refresh_tunnels")).toHaveLength(looks + 1);
  });

  test("Back while a protected share starts stops waiting, keeps the form, and refreshes on settlement", async () => {
    const shareWait: { finish?: (id: string) => void } = {};
    backend.handle("share_on_domain", () => new Promise<string>((resolve) => (shareWait.finish = resolve)));
    await openProtection();
    backend.reply("check_domain", answer({ protected: true, message: null }));
    await pass(5000);
    fireEvent.click(button("Share with allowed people"));
    await pass();
    expect(button("Starting…")).toBeDisabled();
    expect(screen.getAllByText(/What was already sent may still finish/).length).toBeGreaterThan(0);

    fireEvent.click(button("Back"));
    await pass();
    expect(screen.getByRole("dialog", { name: "Share :3000" })).toBeInTheDocument();
    expect(screen.getByText("Stopped waiting")).toBeInTheDocument();
    expect(button("Continue")).toBeEnabled();
    const looks = backend.callsTo("refresh_tunnels").length;

    await act(async () => shareWait.finish?.("named:1"));
    await pass();
    expect(screen.getByRole("dialog", { name: "Share :3000" })).toBeInTheDocument();
    expect(backend.callsTo("refresh_tunnels")).toHaveLength(looks + 1);
  });
});

describe("signing in", () => {
  const show = (tunnels: Partial<TunnelOverview>) =>
    act(() => useRuntimeStore.getState().setSnapshot(snapshot(tunnels)));

  test("an own domain waits for the account while quick tunnels stay usable", async () => {
    backend.reply("sign_in_tool", undefined);
    const cloudflared = makeTool({ version: "2026.12.2", signIn: "possible" });
    await openDialog({ cloudflared });
    expect(radio(/Your own domain/)).toBeDisabled();
    expect(radio(/Your own domain/)).toHaveAccessibleDescription(/Needs your Cloudflare account/);
    expect(radio(/Quick/)).toBeEnabled();
    fireEvent.click(button("Sign in to Cloudflare…"));
    await pass();
    expect(backend.callsTo("sign_in_tool")).toEqual([{ tool: "cloudflared" }]);
    show({ cloudflared: { ...cloudflared, signIn: "waiting" } });
    expect(screen.getByText("Waiting for Cloudflare in your browser…")).toBeInTheDocument();
    expect(radio(/Your own domain/)).toBeDisabled();
    show({ cloudflared: { ...cloudflared, signIn: "notNeeded" } });
    expect(radio(/Your own domain/)).toBeEnabled();
  });

  test("a double click doesn't cancel what it started", async () => {
    let finish = () => {};
    backend.handle("sign_in_tool", () => new Promise<void>((resolve) => (finish = resolve)));
    const tailscale = makeTool({ state: "notReady", message: "Tailscale is signed out.", signIn: "possible" });
    await openDialog({ tailscale });
    fireEvent.click(button("Sign in to Tailscale…"));
    show({ tailscale: { ...tailscale, signIn: "waiting" } });
    fireEvent.click(button("Cancel signing in to Tailscale"));
    await act(async () => finish());
    expect(backend.callsTo("cancel_sign_in")).toEqual([]);
  });

  test("closing the dialog leaves a waiting sign-in alone; its own Cancel stops it", async () => {
    backend.reply("cancel_sign_in", undefined);
    const tailscale = makeTool({ state: "notReady", message: "Tailscale is signed out.", signIn: "waiting" });
    await openDialog({ tailscale });
    expect(screen.getByText("Waiting for Tailscale in your browser…")).toBeInTheDocument();
    fireEvent.click(button("Close"));
    await pass();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(backend.callsTo("cancel_sign_in")).toEqual([]);

    fireEvent.click(button("Share… :3000"));
    await pass();
    fireEvent.click(button("Cancel signing in to Tailscale"));
    await pass();
    expect(backend.callsTo("cancel_sign_in")).toEqual([{ tool: "tailscale" }]);
  });
});
