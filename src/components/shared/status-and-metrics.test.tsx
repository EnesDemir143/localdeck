import { describe, expect, test } from "bun:test";
import { screen } from "@testing-library/react";
import { renderWithProviders } from "@/test/render";
import { MetricsInline } from "./metrics-inline";
import { StatusBadge } from "./status-badge";

describe("StatusBadge", () => {
  test("labels each runtime status", () => {
    const { rerender } = renderWithProviders(<StatusBadge status="running" />);
    expect(screen.getByText("Running")).toBeInTheDocument();
    rerender(<StatusBadge status="partial" />);
    expect(screen.getByText("Partial")).toBeInTheDocument();
    rerender(<StatusBadge status="stopped" />);
    expect(screen.getByText("Stopped")).toBeInTheDocument();
  });

  test("a pending graceful stop reads Stopping…", () => {
    renderWithProviders(<StatusBadge status="running" stopPending />);
    expect(screen.getByText("Stopping…")).toBeInTheDocument();
    expect(screen.queryByText("Running")).not.toBeInTheDocument();
  });

  test("attention is an extra marker that also works on a stopped project", () => {
    const { rerender } = renderWithProviders(<StatusBadge status="stopped" />);
    expect(screen.queryByRole("img", { name: "Needs attention" })).not.toBeInTheDocument();
    rerender(<StatusBadge status="stopped" attention />);
    expect(screen.getByText("Stopped")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Needs attention" })).toBeInTheDocument();
  });
});

describe("MetricsInline", () => {
  test("shows cpu, memory and process count", () => {
    renderWithProviders(<MetricsInline metrics={{ cpuPercent: 4.2, memoryBytes: 286 * 1024 * 1024, processCount: 4 }} />);
    expect(screen.getByText("4.2% CPU")).toBeInTheDocument();
    expect(screen.getByText("286 MB")).toBeInTheDocument();
    expect(screen.getByText("4 processes")).toBeInTheDocument();
  });
});
