import { afterEach, beforeEach, describe, expect, test } from "bun:test";
import { act, screen, waitFor } from "@testing-library/react";
import { Route, Routes } from "react-router";
import { toast } from "sonner";
import { useRuntimeStore } from "@/stores/runtime-store";
import { backend } from "@/test/backend";
import { makePort, makeRunningProject, makeSnapshot, makeTunnel, makeTunnels } from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import type { StackTag, TunnelOverview, TunnelTool } from "@/types";
import { ShareDialog } from "./share-dialog";
import { lastShare } from "./share-options";

const READY: TunnelTool = { state: "ready", version: "2026.12.2", message: null, fixCommand: null };
const UNKNOWN: TunnelTool = { state: "unknown", version: null, message: null, fixCommand: null };
const SIGNED_OUT: TunnelTool = {
  state: "notReady",
  version: "1.106.7",
  message: "Tailscale is switched off.",
  fixCommand: "tailscale up",
};

const port = makePort({
  port: 3000,
  ownership: "assigned",
  projectId: 1,
  http: "confirmed",
  isHttp: true,
  url: "http://localhost:3000",
});

const snapshot = (tunnels: Partial<TunnelOverview> = {}, stack: StackTag[] = []) =>
  makeSnapshot({ projects: [makeRunningProject({ stack })], ports: [port], tunnels: makeTunnels(tunnels) });

const update = (tunnels: Partial<TunnelOverview>) =>
  act(() => useRuntimeStore.getState().setSnapshot(snapshot(tunnels)));

async function open(tunnels: Partial<TunnelOverview> = {}, stack: StackTag[] = []) {
  const view = renderWithProviders(
    <Routes>
      <Route path="/" element={<ShareDialog port={port} />} />
      <Route path="/tunnels" element={<p>Tunnels page</p>} />
    </Routes>,
    { snapshot: snapshot(tunnels, stack), toaster: true },
  );
  await view.user.click(screen.getByRole("button", { name: /^Share…/ }));
  expect(screen.getByRole("dialog", { name: "Share :3000" })).toBeInTheDocument();
  return view;
}

const radio = (name: RegExp) => screen.getByRole("radio", { name });
const requests = () => backend.callsTo("share_port").map((args) => args?.request);

beforeEach(() => {
  lastShare.provider = null;
  backend.reply("refresh_tunnels", undefined);
  backend.reply("share_port", "share:1");
});

// Sonner keeps toasts in module state and replays them to the next <Toaster>.
afterEach(() => {
  toast.dismiss();
});

describe("requests", () => {
  test("Serve is preselected and shared on the tailnet; the dialog closes", async () => {
    const { user } = await open();
    expect(backend.callsTo("refresh_tunnels")).toEqual([{ account: false }]);
    expect(radio(/Serve/)).toBeChecked();
    expect(radio(/Serve/)).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Share on tailnet" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(requests()).toEqual([
      { portId: "tcp:3000", provider: "tailscaleServe", allowedEmails: [], localHostHeader: false },
    ]);
    expect(screen.getByRole("button", { name: /^Share…/ })).toHaveFocus();
  });

  test("Funnel says that it is public, and never sends Quick Tunnel options", async () => {
    const { user } = await open({}, [{ id: "vite", label: "Vite" }]);
    await user.click(radio(/Quick/));
    await user.click(screen.getByRole("checkbox", { name: "Only invited emails" }));
    await user.type(screen.getByRole("textbox", { name: "Email addresses" }), "ada@example.com");
    await user.click(radio(/Funnel/));
    expect(screen.getByText(/Anyone with the link can reach this server/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Share publicly" }));
    expect(requests()).toEqual([
      { portId: "tcp:3000", provider: "tailscaleFunnel", allowedEmails: [], localHostHeader: false },
    ]);
  });

  test("a Quick Tunnel for invited emails needs at least one", async () => {
    const { user } = await open();
    await user.click(radio(/Quick/));
    await user.click(screen.getByRole("checkbox", { name: "Only invited emails" }));
    await user.click(screen.getByRole("button", { name: "Share with invited emails" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Enter at least one email address.");
    expect(requests()).toEqual([]);

    const emails = screen.getByRole("textbox", { name: "Email addresses" });
    expect(emails).toHaveFocus();
    await user.type(emails, "ada@example.com, grace@example.com{Enter}alan@example.com");
    await user.click(screen.getByRole("button", { name: "Share with invited emails" }));
    expect(requests()).toEqual([
      {
        portId: "tcp:3000",
        provider: "cloudflareQuick",
        allowedEmails: ["ada@example.com", "grace@example.com", "alan@example.com"],
        localHostHeader: false,
      },
    ]);
  });

  test("the provider used last is preselected the next time", async () => {
    const { user } = await open();
    await user.click(radio(/Quick/));
    await user.click(screen.getByRole("button", { name: "Share publicly" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: /^Share…/ }));
    expect(radio(/Quick/)).toBeChecked();
  });
});

describe("the localhost host name", () => {
  test("is on for a stack whose dev server checks it, and can be switched off", async () => {
    const { user } = await open({}, [{ id: "sveltekit", label: "SvelteKit" }]);
    expect(screen.getByText(".ts.net")).toBeInTheDocument();
    await user.click(radio(/Quick/));
    const box = screen.getByRole("checkbox", { name: /localhost/ });
    expect(box).toBeChecked();
    await user.click(box);
    await user.click(screen.getByRole("button", { name: "Share publicly" }));
    expect(requests()).toEqual([expect.objectContaining({ localHostHeader: false })]);
  });

  test("is off for other stacks", async () => {
    const { user } = await open({}, [{ id: "nextjs", label: "Next.js" }]);
    await user.click(radio(/Quick/));
    expect(screen.getByRole("checkbox", { name: /localhost/ })).not.toBeChecked();
  });
});

describe("tools", () => {
  test("one that isn't ready stays listed, disabled, with its reason and the command to run", async () => {
    await open({ tailscale: SIGNED_OUT });
    for (const name of [/Serve/, /Funnel/]) {
      expect(radio(name)).toBeDisabled();
      expect(radio(name)).toHaveAccessibleDescription(/Tailscale is switched off\./);
    }
    expect(screen.getByText("tailscale up")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy command" })).toBeInTheDocument();
    expect(radio(/Quick/)).toBeChecked();
  });

  test("nothing is preselected until it is known whether the most private way is ready", async () => {
    await open({ tailscale: UNKNOWN });
    expect(screen.getByText("Looking for Tailscale…")).toBeInTheDocument();
    expect(radio(/Quick/)).not.toBeChecked();
    expect(screen.getByRole("button", { name: "Share" })).toBeDisabled();
    update({ tailscale: READY });
    expect(radio(/Serve/)).toBeChecked();
  });

  test("one that goes away never turns a private choice into a public one", async () => {
    await open();
    update({ tailscale: SIGNED_OUT });
    expect(radio(/Serve/)).toBeChecked();
    expect(screen.getByRole("button", { name: "Share on tailnet" })).toBeDisabled();
  });

  test("an old cloudflared can't limit who gets in, and the dialog says why", async () => {
    const { user } = await open({ cloudflared: { ...READY, version: "2026.9.1" } });
    await user.click(radio(/Quick/));
    const box = screen.getByRole("checkbox", { name: "Only invited emails" });
    expect(box).toBeDisabled();
    expect(box).toHaveAccessibleDescription(/2026\.9\.2 or newer/);
  });
});

describe("failures", () => {
  test("a refused request is explained in the dialog, which keeps the input", async () => {
    backend.fail("share_port", { code: "INVALID_INPUT", message: "“ada” is not an email address." });
    const { user } = await open();
    await user.click(radio(/Quick/));
    await user.click(screen.getByRole("checkbox", { name: "Only invited emails" }));
    await user.type(screen.getByRole("textbox", { name: "Email addresses" }), "ada");
    await user.click(screen.getByRole("button", { name: "Share with invited emails" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("“ada” is not an email address.");
    expect(screen.getByRole("textbox", { name: "Email addresses" })).toHaveValue("ada");
    expect(screen.getByRole("button", { name: "Share with invited emails" })).toBeEnabled();
  });

  test("while it starts it can't be sent twice or closed", async () => {
    let finish = (_id: string) => {};
    backend.handle("share_port", () => new Promise<string>((resolve) => (finish = resolve)));
    const { user } = await open();
    await user.click(screen.getByRole("button", { name: "Share on tailnet" }));
    const starting = screen.getByRole("button", { name: "Starting…" });
    expect(starting).toBeDisabled();
    await user.click(starting);
    await user.click(radio(/Serve/));
    await user.keyboard("{Enter}{Escape}");
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(requests()).toHaveLength(1);
    await act(async () => finish("share:1"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  test("a share that fails after the dialog closed is reported, with a way to the Tunnels page", async () => {
    const { user } = await open();
    await user.click(screen.getByRole("button", { name: "Share on tailnet" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    // The scan that was already running doesn't know the share yet.
    update({});
    update({ tunnels: [makeTunnel({ status: "connecting", routes: [] })] });
    update({ tunnels: [makeTunnel({ status: "failed", error: "The port is already in use." })] });
    expect(await screen.findByText("Couldn't share :3000")).toBeInTheDocument();
    expect(screen.getByText("The port is already in use.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show tunnels" }));
    expect(screen.getByText("Tunnels page")).toBeInTheDocument();
  });
});
