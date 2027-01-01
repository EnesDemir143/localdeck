import { afterEach, expect, test } from "bun:test";
import { screen, waitFor } from "@testing-library/react";
import { toast } from "sonner";
import { useRuntimeStore } from "@/stores/runtime-store";
import { backend } from "@/test/backend";
import { makeSettings, makeSnapshot } from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import type { AgentAccess, AgentSetup } from "@/types";
import { SettingsPage } from "./SettingsPage";

// Sonner keeps toasts in module state and replays them to the next <Toaster>.
afterEach(() => {
  toast.dismiss();
});

const SETUP: AgentSetup = {
  program: "/Applications/Local Deck.app/Contents/MacOS/localdeck",
  args: ["mcp"],
  listening: true,
  error: null,
};

async function setup(agentAccess: AgentAccess) {
  backend.reply("list_editors", []);
  backend.reply("list_terminals", []);
  backend.handle("update_settings", (args) => args?.settings);
  const view = renderWithProviders(<SettingsPage />, {
    settings: makeSettings({ agentAccess }),
    snapshot: makeSnapshot(),
    toaster: true,
  });
  await waitFor(() => expect(backend.callsTo("list_terminals")).toHaveLength(1));
  return view;
}

const section = () => screen.getByRole("region", { name: "Agent access" });
const level = (name: string) => screen.getByRole("radio", { name });

test("while off, it says what each level allows and offers nothing to connect with", async () => {
  await setup("off");
  expect(level("Off")).toHaveAttribute("aria-checked", "true");
  expect(section()).toHaveTextContent(/stop projects, including ones you started elsewhere/);
  expect(section()).not.toHaveTextContent("claude mcp add");
  expect(backend.callsTo("get_agent_setup")).toHaveLength(0);
});

test("a level is saved with the other settings, and then shows how to connect", async () => {
  const { user } = await setup("off");
  // The socket is opened by saving, so asking earlier would report it as missing.
  backend.handle("get_agent_setup", () => {
    expect(useRuntimeStore.getState().settings?.agentAccess).toBe("read");
    return SETUP;
  });
  await user.click(level("Read"));

  expect(await screen.findByText(/^claude mcp add/)).toHaveTextContent(
    "claude mcp add localdeck -- '/Applications/Local Deck.app/Contents/MacOS/localdeck' mcp",
  );
  expect(backend.callsTo("update_settings")).toEqual([{ settings: makeSettings({ agentAccess: "read" }) }]);
  const json = screen.getByText(/mcpServers/).textContent ?? "";
  expect(JSON.parse(json)).toEqual({
    mcpServers: { localdeck: { command: SETUP.program, args: ["mcp"] } },
  });
  expect(screen.getByRole("button", { name: "Copy Command for Claude Code" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Copy JSON for other clients" })).toBeInTheDocument();

  await user.click(level("Off"));
  await waitFor(() => expect(section()).not.toHaveTextContent("claude mcp add"));
});

test("a socket that could not be opened is reported, and a later success clears it", async () => {
  backend.reply("get_agent_setup", { ...SETUP, listening: false, error: "The path is too long" });
  const { user } = await setup("read");
  expect(await screen.findByRole("alert")).toHaveTextContent("Agents can't connect: The path is too long");

  backend.reply("get_agent_setup", SETUP);
  await user.click(level("Control"));
  await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
});

test("a level that could not be saved is not shown as chosen", async () => {
  const { user } = await setup("off");
  backend.fail("update_settings", { code: "DATABASE_ERROR", message: "database is locked" });
  await user.click(level("Control"));
  expect(await screen.findByText("Local storage error")).toBeInTheDocument();
  expect(level("Off")).toHaveAttribute("aria-checked", "true");
  expect(backend.callsTo("get_agent_setup")).toHaveLength(0);
});
