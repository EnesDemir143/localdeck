import { describe, expect, test } from "bun:test";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { backend } from "@/test/backend";
import {
  makeProject,
  makeRunningProject,
  makeScanner,
  makeSettings,
  makeSnapshot,
  makeUpdateStatus,
} from "@/test/fixtures";
import { useRuntimeStore } from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";
import type { AppSnapshot, Settings } from "@/types";
import { Providers } from "./providers";
import { AppRoutes } from "./router";

function backendReturns(snapshot: AppSnapshot = makeSnapshot(), settings: Settings = makeSettings()) {
  backend.reply("get_snapshot", snapshot);
  backend.reply("get_settings", settings);
}

function renderApp(route = "/") {
  const user = userEvent.setup();
  const view = render(
    <MemoryRouter initialEntries={[route]}>
      <Providers>
        <AppRoutes />
      </Providers>
    </MemoryRouter>,
  );
  return { user, ...view };
}

const alpha = makeProject({ id: 1, name: "Alpha", rootPath: "/home/dev/alpha" });
const beta = makeProject({ id: 2, name: "Beta", rootPath: "/home/dev/beta" });
/** What `/` says while there is no project to open. */
const HOME = "No projects yet";

describe("bootstrap states", () => {
  test("shows a loading skeleton, then the routed page once snapshot and settings arrive", async () => {
    backendReturns(makeSnapshot({ projects: [alpha] }));
    renderApp();
    expect(screen.getByRole("status", { name: "Loading projects" })).toBeInTheDocument();
    expect(await screen.findByRole("heading", { level: 1, name: "Alpha" })).toBeInTheDocument();
    expect(screen.queryByRole("status", { name: "Loading projects" })).not.toBeInTheDocument();
    expect(useRuntimeStore.getState().status).toBe("ready");
  });

  test("a failed load is a fatal, specific error with a working Retry", async () => {
    backend.fail("get_snapshot", { code: "DATABASE_ERROR", message: "Database error: database is locked" });
    backend.reply("get_settings", makeSettings());
    const { user } = renderApp();

    expect(await screen.findByRole("heading", { name: "Local storage error" })).toBeInTheDocument();
    expect(screen.getByText("Database error: database is locked")).toBeInTheDocument();
    expect(useRuntimeStore.getState()).toMatchObject({ status: "error", error: { code: "DATABASE_ERROR" } });
    expect(screen.queryByRole("heading", { name: HOME })).not.toBeInTheDocument();

    backendReturns();
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("heading", { name: HOME })).toBeInTheDocument();
    expect(useRuntimeStore.getState()).toMatchObject({ status: "ready", error: null });
  });

  test("runtime://updated events replace the snapshot and unmounting removes every listener", async () => {
    backendReturns(makeSnapshot({ projects: [alpha], updatedAt: 1000 }));
    const { unmount } = renderApp();
    await screen.findByRole("heading", { level: 1, name: "Alpha" });

    act(() => {
      backend.emit("runtime://updated", makeSnapshot({ projects: [alpha, makeProject({ id: 2, name: "Beta" })], updatedAt: 3000 }));
    });
    expect(useRuntimeStore.getState().snapshot?.projects).toHaveLength(2);

    unmount();
    expect(backend.listenerCount("runtime://updated")).toBe(0);
    expect(backend.listenerCount("ui://open-project")).toBe(0);
    expect(backend.listenerCount("ui://open-page")).toBe(0);
    expect(backend.listenerCount("ui://open-palette")).toBe(0);
    expect(backend.listenerCount("ui://action-failed")).toBe(0);
    expect(backend.listenerCount("update://changed")).toBe(0);
  });
});

describe("updates at startup", () => {
  test("what the backend knows already shows, and events follow it", async () => {
    backendReturns();
    backend.reply("get_update_status", makeUpdateStatus());
    renderApp();
    expect(await screen.findByRole("button", { name: "Update available 0.5.0" })).toBeInTheDocument();
    act(() => backend.emit("update://changed", makeUpdateStatus({ phase: "ready" })));
    expect(screen.getByRole("button", { name: "Update ready 0.5.0" })).toBeInTheDocument();
  });

  test("an event that overtakes the first answer wins", async () => {
    backendReturns();
    backend.handle("get_update_status", () => {
      backend.emit("update://changed", makeUpdateStatus({ phase: "verifying" }));
      return makeUpdateStatus({ phase: "downloading" });
    });
    renderApp();
    expect(await screen.findByRole("button", { name: "Verifying…" })).toBeInTheDocument();
  });

  test("not being able to load them is no error of the app", async () => {
    backendReturns();
    backend.fail("get_update_status", { code: "INTERNAL", message: "no updater" });
    renderApp();
    expect(await screen.findByRole("heading", { name: HOME })).toBeInTheDocument();
    expect(useRuntimeStore.getState()).toMatchObject({ status: "ready", error: null });
    expect(screen.queryByText("no updater")).not.toBeInTheDocument();
  });
});

describe("routing", () => {
  test("besides projects the sidebar leads to Ports, Tunnels, Activity and Settings: no Processes page", async () => {
    backendReturns();
    backend.reply("list_activity", []);
    backend.reply("refresh_tunnels", null);
    const { user } = renderApp();
    await screen.findByRole("heading", { name: HOME });

    const nav = within(screen.getByRole("navigation", { name: "Primary" }));
    const places = ["Ports", "Tunnels", "Activity", "Settings"];
    expect(nav.getAllByRole("link").map((link) => link.textContent?.trim())).toEqual(places);
    for (const name of places) {
      await user.click(nav.getByRole("link", { name }));
      expect(await screen.findByRole("heading", { name })).toBeInTheDocument();
      expect(nav.getByRole("link", { name })).toHaveAttribute("aria-current", "page");
    }
  });

  test("/ opens the first running project, /projects/:id that one; unknown ids say so", async () => {
    backendReturns(makeSnapshot({ projects: [alpha, makeRunningProject({ id: 3, name: "Gamma" })] }));
    const home = renderApp();
    expect(await screen.findByRole("heading", { level: 1, name: "Gamma" })).toBeInTheDocument();
    home.unmount();

    const page = renderApp("/projects/1");
    expect(await screen.findByRole("heading", { level: 1, name: "Alpha" })).toBeInTheDocument();
    page.unmount();

    renderApp("/projects/99");
    expect(await screen.findByRole("heading", { name: "Project not found" })).toBeInTheDocument();
  });

  test("unknown paths fall back to /", async () => {
    backendReturns();
    renderApp("/processes");
    expect(await screen.findByRole("heading", { name: HOME })).toBeInTheDocument();
  });

  test("a tray click (ui://open-project) navigates to that project", async () => {
    backendReturns(makeSnapshot({ projects: [alpha, beta] }));
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "Alpha" });

    act(() => backend.emit("ui://open-project", 2));
    expect(await screen.findByRole("heading", { level: 1, name: "Beta" })).toBeInTheDocument();
  });

  test("a page the tray panel asks for (ui://open-page) opens", async () => {
    backendReturns(makeSnapshot({ projects: [alpha] }));
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "Alpha" });

    act(() => backend.emit("ui://open-page", "/settings"));
    expect(await screen.findByRole("heading", { level: 1, name: "Settings" })).toBeInTheDocument();
  });

  test("a page opened from a scrolled one starts at the top", async () => {
    backendReturns(makeSnapshot({ projects: [alpha, beta] }));
    const { user } = renderApp();
    await screen.findByRole("heading", { level: 1, name: "Alpha" });
    const main = screen.getByRole("main");
    main.scrollTop = 300;
    expect(main.scrollTop).toBe(300);

    await user.click(screen.getByRole("link", { name: "Beta" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Beta" })).toBeInTheDocument();
    expect(main.scrollTop).toBe(0);
  });
});

describe("backend events", () => {
  test("ui://open-palette (global shortcut) opens the palette, and again leaves it open", async () => {
    backendReturns();
    renderApp();
    await screen.findByRole("heading", { name: HOME });
    expect(useUiStore.getState().paletteOpen).toBe(false);

    act(() => backend.emit("ui://open-palette", null));
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    expect(screen.getByText("Open Activity")).toBeInTheDocument();

    act(() => backend.emit("ui://open-palette", null));
    expect(useUiStore.getState().paletteOpen).toBe(true);
  });

  test("ui://action-failed (tray quick action) shows an error toast with the backend's reason", async () => {
    backendReturns();
    renderApp();
    await screen.findByRole("heading", { name: HOME });

    act(() =>
      backend.emit("ui://action-failed", { code: "PROCESS_PERMISSION_DENIED", message: "Operation not permitted" }),
    );
    expect(await screen.findByText("Permission denied")).toBeInTheDocument();
    expect(screen.getByText("Operation not permitted")).toBeInTheDocument();
  });

  test("a malformed ui://action-failed payload is ignored rather than crashing the app", async () => {
    backendReturns();
    renderApp();
    await screen.findByRole("heading", { name: HOME });
    act(() => backend.emit("ui://action-failed", "boom"));
    expect(screen.getByRole("heading", { name: HOME })).toBeInTheDocument();
    expect(screen.queryByText("boom")).not.toBeInTheDocument();
  });

  test("listeners are re-registered on Retry without leaking the old ones", async () => {
    backend.fail("get_snapshot", { code: "DATABASE_ERROR", message: "locked" });
    backend.reply("get_settings", makeSettings());
    const { user } = renderApp();
    await screen.findByRole("heading", { name: "Local storage error" });
    backendReturns();
    await user.click(screen.getByRole("button", { name: "Retry" }));
    await screen.findByRole("heading", { name: HOME });
    expect(backend.listenerCount("ui://open-palette")).toBe(1);
    expect(backend.listenerCount("ui://action-failed")).toBe(1);
  });
});

describe("command palette shortcut", () => {
  test("Cmd+K opens the palette on macOS; Ctrl+K does not", async () => {
    backendReturns(makeSnapshot({ scanner: makeScanner({ platform: "macos" }) }));
    renderApp();
    await screen.findByRole("heading", { name: HOME });

    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(useUiStore.getState().paletteOpen).toBe(false);

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    expect(screen.getByText("Go to Ports")).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(useUiStore.getState().paletteOpen).toBe(false);
  });

  test("Ctrl+K opens it elsewhere, and the sidebar's hint matches the platform", async () => {
    backendReturns(makeSnapshot({ scanner: makeScanner({ platform: "linux" }) }));
    renderApp();
    await screen.findByRole("heading", { name: HOME });

    expect(screen.getByRole("button", { name: /search projects, ports and actions/i })).toHaveTextContent("Ctrl+K");
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(useUiStore.getState().paletteOpen).toBe(true);
  });

  test("the sidebar's shortcut hint opens the palette when clicked", async () => {
    backendReturns();
    const { user } = renderApp();
    await screen.findByRole("heading", { name: HOME });
    await user.click(screen.getByRole("button", { name: /search projects, ports and actions/i }));
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
  });
});

describe("window shortcuts", () => {
  const press = (key: string, code = "") => fireEvent.keyDown(window, { key, code, metaKey: true });

  test("⌘, opens the settings and ⌘1–9 the projects as listed, also when the digit needs Shift", async () => {
    backendReturns(makeSnapshot({ projects: [alpha, beta, makeRunningProject({ id: 3, name: "Gamma" })] }));
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "Gamma" });
    press(",");
    expect(await screen.findByRole("heading", { level: 1, name: "Settings" })).toBeInTheDocument();
    press("é", "Digit2");
    expect(await screen.findByRole("heading", { level: 1, name: "Alpha" })).toBeInTheDocument();
    press("9", "Digit9");
    expect(screen.getByRole("heading", { level: 1, name: "Alpha" })).toBeInTheDocument();
  });

  test("⌘F goes to the page's own search field, or else to the sidebar's", async () => {
    backendReturns(makeSnapshot({ projects: [alpha] }));
    const { user } = renderApp();
    await screen.findByRole("heading", { level: 1, name: "Alpha" });
    press("f");
    expect(screen.getByRole("textbox", { name: "Search projects" })).toHaveFocus();
    await user.click(screen.getByRole("link", { name: "Ports" }));
    press("f");
    expect(screen.getByRole("searchbox", { name: "Search ports" })).toHaveFocus();
  });

  test("an open dialog keeps the keyboard, apart from ⌘K, which closes the palette", async () => {
    backendReturns(makeSnapshot({ projects: [alpha] }));
    renderApp();
    await screen.findByRole("heading", { level: 1, name: "Alpha" });
    press("k");
    await screen.findByRole("dialog");
    press(",");
    press("k");
    expect(useUiStore.getState().paletteOpen).toBe(false);
    expect(screen.getByRole("heading", { level: 1, name: "Alpha", hidden: true })).toBeInTheDocument();
  });
});

describe("the window itself", () => {
  test("one the global shortcut had to create opens with the palette, on the page it asks for", async () => {
    backendReturns(makeSnapshot({ projects: [alpha, beta] }));
    renderApp("/projects/2?palette");
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1, name: "Beta", hidden: true })).toBeInTheDocument();
    act(() => useUiStore.getState().setPaletteOpen(false));
    expect(useUiStore.getState().paletteOpen).toBe(false);
  });

  test("the backend is told whether anybody can see the page", async () => {
    backendReturns();
    renderApp();
    await screen.findByRole("heading", { name: HOME });
    const show = (state: DocumentVisibilityState) => {
      Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
      act(() => void document.dispatchEvent(new Event("visibilitychange")));
    };
    try {
      show("hidden");
      show("visible");
    } finally {
      // Back to the DOM's own getter.
      Reflect.deleteProperty(document, "visibilityState");
    }
    expect(backend.callsTo("page_visibility_changed")).toEqual([{ visible: false }, { visible: true }]);
  });
});

describe("platform and limited access", () => {
  test("the scanner's platform is mirrored onto <html data-platform>", async () => {
    backendReturns(makeSnapshot({ scanner: makeScanner({ platform: "linux" }) }));
    renderApp();
    await screen.findByRole("heading", { name: HOME });
    expect(document.documentElement.dataset.platform).toBe("linux");
  });

  test("a healthy scanner shows neither a banner nor a marker in the sidebar", async () => {
    backendReturns();
    renderApp();
    await screen.findByRole("heading", { name: HOME });
    expect(document.querySelector("[data-slot=limited-access-banner]")).toBeNull();
    expect(screen.queryByRole("link", { name: "Limited access" })).not.toBeInTheDocument();
  });

  test("unreadable sockets surface a calm banner and an indicator, without breaking the page", async () => {
    backendReturns(
      makeSnapshot({
        scanner: makeScanner({
          socketsAvailable: false,
          socketError: { code: "PORT_SCAN_FAILED", message: "Socket discovery failed: permission denied" },
        }),
      }),
    );
    renderApp();
    expect(await screen.findByRole("heading", { name: HOME })).toBeInTheDocument();
    const banner = document.querySelector("[data-slot=limited-access-banner]");
    expect(banner).toHaveTextContent("Listening ports unavailable");
    expect(banner).toHaveTextContent("Socket discovery failed: permission denied");
    expect(screen.getByRole("link", { name: "Limited access" })).toHaveAttribute("href", "/settings");
  });
});
