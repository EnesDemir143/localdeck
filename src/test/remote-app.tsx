/** The whole app with two remotes, for tests of what happens on them. */
import { beforeAll, beforeEach } from "bun:test";
import { render, screen, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { MemoryRouter, useLocation } from "react-router";
import { Providers } from "@/app/providers";
import { AppRoutes } from "@/app/router";
import type { Remote, RemoteSnapshot } from "@/types";
import { backend } from "./backend";
import {
  makeRemote,
  makeRemotePort,
  makeRemoteProject,
  makeRemoteSnapshot,
  makeRunningProject,
  makeSettings,
  makeSnapshot,
} from "./fixtures";

export const box = makeRemote();
export const nas = makeRemote({ id: 2, target: "root@nas", name: "nas" });
export const NAS = makeRemoteSnapshot({
  remoteId: 2,
  hostName: "nas",
  projects: [makeRemoteProject({ id: "/srv/photos", name: "photos", rootPath: "/srv/photos", ports: [2283], url: null })],
  ports: [makeRemotePort({ port: 2283, projectId: "/srv/photos" })],
  addresses: [],
});

/** What the backend knows. Tests replace parts of it. */
export const server: {
  remotes: Remote[];
  /** What `refresh_remote` answers, by remote; a function decides at every call. */
  answers: Record<number, RemoteSnapshot | (() => unknown)>;
} = { remotes: [], answers: {} };

/** Call once per test file. */
export function useRemoteApp(): void {
  // Radix menus poke at pointer capture, which happy-dom lacks.
  beforeAll(() => {
    const proto = Element.prototype as unknown as Record<string, unknown>;
    proto.hasPointerCapture ??= () => false;
    proto.setPointerCapture ??= () => {};
    proto.releasePointerCapture ??= () => {};
  });
  beforeEach(() => {
    server.remotes = [box, nas];
    server.answers = { 1: makeRemoteSnapshot(), 2: NAS };
    backend.reply("get_snapshot", makeSnapshot({ projects: [makeRunningProject({ id: 7, name: "Alpha" })] }));
    backend.reply("get_settings", makeSettings());
    backend.handle("list_remotes", () => server.remotes);
    backend.handle("refresh_remote", (args) => {
      const answer = server.answers[args?.remoteId as number];
      return typeof answer === "function" ? answer() : answer;
    });
  });
}

function LocationProbe() {
  return <output aria-label="location">{useLocation().pathname}</output>;
}

export function renderApp(route = "/"): UserEvent {
  const user = userEvent.setup();
  render(
    <MemoryRouter initialEntries={[route]}>
      <Providers>
        <AppRoutes />
        <LocationProbe />
      </Providers>
    </MemoryRouter>,
  );
  return user;
}

export const location = () => screen.getByLabelText("location").textContent;
export const nav = () => within(screen.getByRole("navigation", { name: "Primary" }));
export const rows = () =>
  nav()
    .getAllByRole("link")
    .map((link) => link.textContent?.trim());
export const heading = (name: string) => screen.findByRole("heading", { level: 1, name });
export const reads = () => backend.callsTo("refresh_remote").map((args) => args?.remoteId);
