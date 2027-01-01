import { afterEach, beforeEach, describe, expect, jest, test } from "bun:test";
import { act, screen, waitFor, within } from "@testing-library/react";
import { backend } from "@/test/backend";
import {
  makeAvailability,
  makeCapabilities,
  makeLocalServices,
  makeScanner,
  makeServiceUnit,
  makeSnapshot,
} from "@/test/fixtures";
import { heading, location, nav, renderApp, rows, useRemoteApp } from "@/test/remote-app";

useRemoteApp();

afterEach(() => {
  jest.useRealTimers();
  Reflect.deleteProperty(document, "visibilityState");
});

const on = (platform: "linux" | "macos") =>
  backend.reply("get_snapshot", makeSnapshot({ scanner: makeScanner({ platform }) }));

describe("services of this machine", () => {
  beforeEach(() => {
    on("linux");
    backend.reply("get_local_services", makeLocalServices());
  });

  test("are a place of their own on Linux", async () => {
    const user = renderApp("/ports");
    await heading("Ports");
    await user.click(nav().getByRole("link", { name: "Services" }));
    await heading("Services");
    expect(await screen.findByText("2 services on this computer")).toBeInTheDocument();
  });

  test("don't exist on macOS, not even by their address", async () => {
    on("macos");
    renderApp("/services");
    await waitFor(() => expect(location()).toBe("/"));
    expect(rows()).not.toContain("Services");
    expect(backend.callsTo("get_local_services")).toEqual([]);
  });

  test("are controlled and read here, not on a remote", async () => {
    let finish = (_: unknown) => {};
    backend.handle("control_local_service", () => new Promise((resolve) => (finish = resolve)));
    backend.reply("cancel_local_service_action", null);
    backend.reply("read_local_service_log", { lines: [], more: false });
    const user = renderApp("/services");
    await user.click(await screen.findByRole("button", { name: "Stop web.service" }));
    const unit = { kind: "unit", id: "user:web.service" };
    expect(backend.callsTo("control_local_service")).toEqual([{ target: unit, action: "stop" }]);
    await user.click(screen.getByRole("button", { name: "Stop waiting for web.service" }));
    expect(backend.callsTo("cancel_local_service_action")).toEqual([{ target: unit }]);

    backend.reply("get_local_services", makeLocalServices({ units: [makeServiceUnit({ state: "stopped" })] }));
    await act(async () => finish({ result: "unconfirmed", message: "It didn't stop in time." }));
    expect(await screen.findByText("Not confirmed: Stop web.service")).toBeInTheDocument();
    expect(
      await within(screen.getByRole("region", { name: "Stopped" })).findByRole("button", { name: "Start web.service" }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Log of db" }));
    expect(await screen.findByText("Nothing logged yet")).toBeInTheDocument();
    expect(backend.callsTo("read_local_service_log")).toEqual([{ target: { kind: "container", id: "podman:3f2a" } }]);
  });

  test("shows an empty state and what is limited without systemd or engines", async () => {
    const none = makeAvailability({ available: false, reason: "This machine doesn't use systemd." });
    backend.reply(
      "get_local_services",
      makeLocalServices({
        capabilities: makeCapabilities({
          userUnits: none,
          systemUnits: none,
          journal: makeAvailability({ available: false, reason: "This machine has no systemd journal." }),
          docker: makeAvailability({ available: false, reason: "Docker isn't installed." }),
          podman: makeAvailability({ available: false, reason: "Podman isn't installed." }),
          startCommands: none,
        }),
        units: [],
        containers: [],
      }),
    );
    renderApp("/services");
    await heading("Services");
    expect(await screen.findByText("No services found")).toBeInTheDocument();
    expect(screen.getAllByText(/This machine doesn't use systemd/).length).toBeGreaterThan(0);
    expect(screen.getByText(/Docker isn't installed/)).toBeInTheDocument();
    expect(screen.getByText(/Podman isn't installed/)).toBeInTheDocument();
  });

  test("reads only while the page can be seen", async () => {
    jest.useFakeTimers();
    const pass = async (ms = 0) => {
      await act(async () => {
        jest.advanceTimersByTime(ms);
        for (let i = 0; i < 20; i++) await Promise.resolve();
      });
    };
    const show = (state: DocumentVisibilityState) => {
      Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
      document.dispatchEvent(new Event("visibilitychange"));
    };
    renderApp("/services");
    await pass();
    await pass();
    expect(backend.callsTo("get_local_services")).toHaveLength(1);
    await pass(10_000);
    expect(backend.callsTo("get_local_services")).toHaveLength(2);

    show("hidden");
    await pass(60_000);
    expect(backend.callsTo("get_local_services")).toHaveLength(2);
    show("visible");
    await pass();
    await pass();
    expect(backend.callsTo("get_local_services")).toHaveLength(3);
    await pass(9_000);
    expect(backend.callsTo("get_local_services")).toHaveLength(3);
    await pass(1_000);
    expect(backend.callsTo("get_local_services")).toHaveLength(4);
  });

  test("a failed refresh keeps the list, and a first failure offers to try again", async () => {
    backend.fail("get_local_services", { code: "INTERNAL", message: "No answer from systemd" });
    const user = renderApp("/services");
    expect(await screen.findByText("No answer from systemd")).toBeInTheDocument();
    backend.reply("get_local_services", makeLocalServices());
    await user.click(screen.getByRole("button", { name: "Retry" }));
    await screen.findByRole("listitem", { name: "db" });
    backend.fail("get_local_services", { code: "INTERNAL", message: "No answer from systemd" });
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't refresh, so this may be out of date");
    expect(screen.getByRole("listitem", { name: "db" })).toBeInTheDocument();
  });
});
