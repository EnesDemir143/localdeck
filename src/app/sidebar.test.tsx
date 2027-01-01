import { beforeAll, describe, expect, test } from "bun:test";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { backend } from "@/test/backend";
import { makeAttention, makeCommand, makeProject, makeRunningProject, makeSnapshot, makeTunnel, makeTunnels } from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import type { Project } from "@/types";
import { Sidebar } from "./sidebar";

// Radix menus poke at pointer capture, which happy-dom lacks.
beforeAll(() => {
  const proto = Element.prototype as unknown as Record<string, unknown>;
  proto.hasPointerCapture ??= () => false;
  proto.setPointerCapture ??= () => {};
  proto.releasePointerCapture ??= () => {};
});

const setup = (projects: Project[], route = "/") =>
  renderWithProviders(<Sidebar />, { route, snapshot: makeSnapshot({ projects }) });

const group = (name: string) => within(screen.getByRole("region", { name }));
const rows = (name: string) =>
  group(name)
    .getAllByRole("link")
    .map((link) => link.textContent);

describe("the project list", () => {
  test("running and stopped projects apart, pinned first, each with the port its URL uses", () => {
    setup([
      makeRunningProject({
        id: 1,
        name: "Zeta",
        ports: [5173, 8080],
        primaryUrl: { url: "http://localhost:8080", source: "webComponent" },
      }),
      makeRunningProject({ id: 2, name: "alpha", ports: [], primaryUrl: null }),
      makeRunningProject({ id: 3, name: "Pinned", ports: [4000, 4001], primaryUrl: null, favorite: true }),
      makeProject({ id: 4, name: "Omega" }),
      makeProject({ id: 5, name: "Hidden", ignored: true }),
    ]);
    expect(rows("Running")).toEqual(["Pinned4000", "alpha", "Zeta8080"]);
    expect(rows("Stopped")).toEqual(["Omega"]);
  });

  test("a problem or a transition is shown instead of the port", () => {
    setup([
      makeRunningProject({ id: 1, name: "Alpha", attention: [makeAttention()] }),
      makeRunningProject({ id: 2, name: "Bravo", stopPending: true }),
      makeRunningProject({ id: 3, name: "Charlie", runtimeStatus: "partial" }),
    ]);
    expect(rows("Running")).toEqual(["Alpha", "BravoStopping…", "CharliePartial"]);
    expect(group("Running").getByRole("img", { name: "Needs attention" })).toBeInTheDocument();
  });

  test("the project on screen is the current one, scrolled into view", () => {
    const scrolled: (string | null)[] = [];
    const { scrollIntoView } = Element.prototype;
    Element.prototype.scrollIntoView = function () {
      scrolled.push(this.textContent);
    };
    try {
      setup([makeRunningProject({ id: 1, name: "Alpha" }), makeRunningProject({ id: 2, name: "Bravo" })], "/projects/2");
    } finally {
      Element.prototype.scrollIntoView = scrollIntoView;
    }
    expect(screen.getByRole("link", { name: /^Alpha/ })).not.toHaveAttribute("aria-current");
    expect(screen.getByRole("link", { name: /^Bravo/ })).toHaveAttribute("aria-current", "page");
    expect(scrolled).toEqual(["Bravo3000"]);
  });

  test("a stopped project starts from the list when it has a start command", async () => {
    backend.reply("start_project", null);
    const { user } = setup([
      makeProject({ id: 1, name: "Alpha", primaryCommand: makeCommand() }),
      makeProject({ id: 2, name: "Bravo" }),
    ]);
    expect(screen.getByText("Nothing is running")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Start Bravo" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Start Alpha" }));
    expect(backend.callsTo("start_project")).toEqual([{ projectId: 1, profileId: null, port: null }]);
  });
});

test("Tunnels counts the live ones only", () => {
  const tunnels = [
    makeTunnel({ id: "share:1" }),
    makeTunnel({ id: "share:2", status: "connecting" }),
    makeTunnel({ id: "share:3", status: "failed" }),
    makeTunnel({ id: "named:a", status: "stopped" }),
  ];
  renderWithProviders(<Sidebar />, { snapshot: makeSnapshot({ tunnels: makeTunnels({ tunnels }) }) });
  expect(screen.getByRole("link", { name: "Tunnels 2 running" })).toHaveAttribute("href", "/tunnels");
});

describe("search", () => {
  test("narrows both groups by name or port, says when nothing matches, and Escape clears it", async () => {
    const { user } = setup([
      makeRunningProject({ id: 1, name: "Alpha", ports: [3000] }),
      makeRunningProject({ id: 2, name: "Bravo", ports: [5173], primaryUrl: null }),
      makeProject({ id: 3, name: "Alphabet" }),
    ]);
    const search = screen.getByRole("textbox", { name: "Search projects" });
    await user.type(search, "alpha");
    expect(rows("Running")).toEqual(["Alpha3000"]);
    expect(rows("Stopped")).toEqual(["Alphabet"]);

    await user.clear(search);
    await user.type(search, ":5173");
    expect(rows("Running")).toEqual(["Bravo5173"]);
    expect(screen.queryByRole("region", { name: "Stopped" })).not.toBeInTheDocument();

    await user.type(search, "9");
    expect(screen.getByText("No matching projects")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(rows("Running")).toHaveLength(2);
  });

  test("↓ or Enter opens the first match", async () => {
    const { user } = setup([makeRunningProject({ id: 1, name: "Alpha" }), makeRunningProject({ id: 2, name: "Bravo" })]);
    const search = screen.getByRole("textbox", { name: "Search projects" });
    await user.type(search, "{Enter}");
    expect(screen.queryByRole("link", { current: "page" })).not.toBeInTheDocument();
    await user.type(search, "bra{Enter}");
    expect(screen.getByRole("link", { current: "page" })).toHaveTextContent("Bravo");
  });
});

describe("arrow keys", () => {
  test("open the row above or below, over both groups and the places, and stop at the ends", async () => {
    const { user } = setup(
      [makeRunningProject({ id: 1, name: "Alpha" }), makeProject({ id: 2, name: "Bravo", primaryCommand: makeCommand() })],
      "/projects/1",
    );
    const current = () => screen.getByRole("link", { current: "page" });
    act(() => current().focus());
    await user.keyboard("{ArrowDown}");
    expect(current()).toHaveTextContent("Bravo");
    expect(current()).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(current()).toHaveTextContent("Ports");
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(current()).toHaveTextContent("Alpha");
    // Above the first row is the search field; the page stays.
    await user.keyboard("{ArrowUp}");
    expect(screen.getByRole("textbox", { name: "Search projects" })).toHaveFocus();
    expect(current()).toHaveTextContent("Alpha");
  });

  test("go on from a row that was clicked (WebKit doesn't focus a clicked link)", async () => {
    const { user } = setup([makeRunningProject({ id: 1, name: "Alpha" }), makeRunningProject({ id: 2, name: "Bravo" })]);
    fireEvent.click(screen.getByRole("link", { name: /Alpha/ }));
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("link", { current: "page" })).toHaveTextContent("Bravo");
  });
});

describe("right click", () => {
  const openMenu = (name: RegExp) => fireEvent.contextMenu(screen.getByRole("link", { name }), { clientX: 40, clientY: 90 });
  const items = () => screen.getAllByRole("menuitem").map((item) => item.textContent);

  test("offers what can be done with that project right now", () => {
    setup([makeRunningProject({ id: 1, name: "Alpha", primaryCommand: null }), makeProject({ id: 2, name: "Bravo" })]);
    openMenu(/^Alpha/);
    expect(items()).toEqual(["Open URL", "Open Folder", "Open in Editor", "Open Terminal", "Copy path", "Stop", "Pin", "Ignore"]);
  });

  test("runs an action at once, but asks first where it matters", async () => {
    backend.reply("stop_project", { signaled: [1], failed: [] });
    backend.reply("forget_project", null);
    const { user } = setup([makeRunningProject({ id: 1, name: "Alpha" }), makeProject({ id: 2, name: "Bravo" })]);
    openMenu(/^Alpha/);
    await user.click(screen.getByRole("menuitem", { name: "Stop" }));
    expect(backend.callsTo("stop_project")).toEqual([{ projectId: 1 }]);

    openMenu(/^Bravo/);
    await user.click(screen.getByRole("menuitem", { name: "Forget" }));
    expect(backend.callsTo("forget_project")).toHaveLength(0);
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Forget" }));
    expect(backend.callsTo("forget_project")).toEqual([{ projectId: 2 }]);
  });
});
