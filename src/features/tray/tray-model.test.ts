import { describe, expect, test } from "bun:test";
import { makeCommand, makePort, makeProject, makeRunningProject, makeTunnel } from "@/test/fixtures";
import { buildTrayList, ownerLabel, portAddress, runningProjects, soleOwner, type TrayView } from "./tray-model";

const owned = (port: number, projectId: number, process = "node") =>
  makePort({
    port,
    projectId,
    ownership: "assigned",
    processes: [{ pid: port, name: process, startedAt: null }],
  });

const shop = makeRunningProject({ id: 1, name: "Shop", rootPath: "/p/shop", ports: [3000, 9229] });
const blog = makeRunningProject({ id: 2, name: "Blog", rootPath: "/p/blog", ports: [4000], primaryUrl: null });
const hidden = makeRunningProject({ id: 3, name: "Hidden", rootPath: "/p/hidden", ports: [7000], ignored: true });
const idle = makeProject({ id: 4, name: "Idle", rootPath: "/p/idle", primaryCommand: makeCommand() });
const data = {
  projects: [shop, blog, hidden, idle],
  ports: [
    owned(9229, 1, "inspector"),
    owned(3000, 1),
    owned(4000, 2, "ruby"),
    owned(7000, 3),
    makePort({ port: 5432, processes: [{ pid: 9, name: "postgres", startedAt: null }] }),
  ],
  tunnels: [
    makeTunnel({ localPort: 3000 }),
    makeTunnel({
      id: "named:1",
      provider: "cloudflareNamed",
      name: "plane",
      status: "stopped",
      canStart: true,
      localPort: null,
      routes: [{ url: "https://plane.example.com", service: "http://localhost:8080", localPort: 8080 }],
    }),
    makeTunnel({ id: "named:2", name: "remote-only", status: "stopped", canStart: false, localPort: null, routes: [] }),
  ],
};

function listed(query: string, view: TrayView = "projects") {
  const { running, ports, tunnels, startable, count } = buildTrayList(data, view, query);
  return {
    running: running.map(({ project, ports: rows }) => [project.name, ...rows.map((row) => row.port.port)]),
    ports: ports.map((row) => row.port.port),
    tunnels: tunnels.map((tunnel) => tunnel.id),
    startable: startable.map((project) => project.name),
    count,
  };
}

describe("grouping", () => {
  test("projects hold their ports; an ignored project's port is not one without a project", () => {
    expect(listed("")).toEqual({
      running: [["Blog", 4000], ["Shop", 3000, 9229]],
      ports: [5432],
      tunnels: ["share:1", "named:1"],
      startable: ["Idle"],
      count: 6,
    });
  });

  test("the ports view lists every listening port in order instead of projects", () => {
    expect(listed("", "ports")).toMatchObject({ running: [], ports: [3000, 4000, 5432, 7000, 9229], count: 8 });
  });

  test("stop all never includes an ignored or stopped project", () => {
    expect(runningProjects(data.projects).map((project) => project.name)).toEqual(["Blog", "Shop"]);
  });
});

describe("search", () => {
  test.each([
    ["shop", { running: [["Shop", 3000, 9229]], ports: [], tunnels: [] }],
    ["INSPECTOR", { running: [["Shop", 9229]], ports: [], tunnels: [] }],
    ["postgres", { running: [], ports: [5432], tunnels: [] }],
    [":3000", { running: [["Shop", 3000, 9229]], ports: [], tunnels: ["share:1"] }],
    ["8080", { running: [], ports: [], tunnels: ["named:1"] }],
    [" plane ", { running: [], ports: [], tunnels: ["named:1"] }],
    ["quick-fox.trycloudflare", { running: [], ports: [], tunnels: ["share:1"] }],
    ["plane postgres", { running: [], ports: [], tunnels: [] }],
  ])("%p", (query, expected) => {
    expect(listed(query)).toMatchObject({ ...expected, startable: [] });
  });

  test("finds a startable project that the short list leaves out", () => {
    const projects = ["A", "B", "C", "D", "Zulu"].map((name, index) => ({ ...idle, id: index, name, rootPath: "/p" }));
    const start = (query: string) =>
      buildTrayList({ projects, ports: [], tunnels: [] }, "projects", query).startable.map(({ name }) => name);
    expect(start("")).toEqual(["A", "B", "C", "D"]);
    expect(start("zulu")).toEqual(["Zulu"]);
  });
});

describe("a port", () => {
  const two = [
    { pid: 1, name: "nginx", startedAt: null },
    { pid: 2, name: "nginx", startedAt: null },
  ];

  test("has a sole owner only when exactly one process is known", () => {
    expect(soleOwner(makePort())?.pid).toBe(4242);
    expect(soleOwner(makePort({ processes: two }))).toBeNull();
    expect(soleOwner(makePort({ processes: [] }))).toBeNull();
    expect(soleOwner(makePort({ ownerVisible: false }))).toBeNull();
    expect(ownerLabel(makePort({ processes: two }))).toBe("nginx");
    expect(ownerLabel(makePort({ ownerVisible: false, processes: [] }))).toBe("Owner not visible");
  });

  test("is copied as an address that can be connected to", () => {
    expect(portAddress(makePort({ url: "http://localhost:3000" }))).toBe("http://localhost:3000");
    expect(portAddress(makePort({ addresses: ["0.0.0.0", "::"] }))).toBe("localhost:3000");
    expect(portAddress(makePort({ addresses: ["::", "::1"] }))).toBe("[::1]:3000");
  });
});
