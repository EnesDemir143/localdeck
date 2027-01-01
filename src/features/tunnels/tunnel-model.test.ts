import { describe, expect, test } from "bun:test";
import { makeTunnel } from "@/test/fixtures";
import { sharesOfPort } from "./tunnel-model";

const route = (host: string, port: number) => ({
  url: `https://${host}`,
  service: `http://localhost:${port}`,
  localPort: port,
});

describe("sharesOfPort", () => {
  test("finds only the routes of a named tunnel that lead to the port", () => {
    const named = makeTunnel({
      id: "named:a",
      localPort: null,
      routes: [route("one.example.com", 3000), route("two.example.com", 4000), route("three.example.com", 3000)],
    });
    expect(sharesOfPort([named], 3000).map((share) => share.routeIndex)).toEqual([0, 2]);
  });

  test("includes a share that has no address yet, and leaves out ended ones", () => {
    const connecting = makeTunnel({ status: "connecting", routes: [] });
    const failed = makeTunnel({ id: "share:2", status: "failed" });
    const stopped = makeTunnel({ id: "named:b", status: "stopped", localPort: null });
    expect(sharesOfPort([connecting, failed, stopped], 3000)).toEqual([
      { tunnel: connecting, route: null, routeIndex: 0 },
    ]);
  });
});
