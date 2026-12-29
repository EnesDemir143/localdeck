import { describe, expect, test } from "bun:test";
import { screen, waitFor } from "@testing-library/react";
import { Route, Routes } from "react-router";
import { backend } from "@/test/backend";
import { makeProject, makeSnapshot } from "@/test/fixtures";
import { renderWithProviders } from "@/test/render";
import type { Project } from "@/types";
import { HomePage } from "./HomePage";

function renderHome(projects: Project[] = []) {
  return renderWithProviders(
    <Routes>
      <Route path="/" element={<HomePage />} />
      <Route path="projects/:projectId" element={<p>Detail of project</p>} />
    </Routes>,
    { snapshot: makeSnapshot({ projects }), toaster: true },
  );
}

describe("home without projects", () => {
  test("the folder picker's project opens right away", async () => {
    backend.reply("pick_and_add_project", 42);
    const { user } = renderHome();
    await user.click(screen.getByRole("button", { name: "Add project" }));
    expect(await screen.findByText("Detail of project")).toBeInTheDocument();
    expect(backend.callsTo("pick_and_add_project")).toEqual([undefined]);
  });

  test("cancelling the picker changes nothing and is not an error", async () => {
    backend.reply("pick_and_add_project", null);
    const { user } = renderHome();
    await user.click(screen.getByRole("button", { name: "Add project" }));
    await waitFor(() => expect(backend.callsTo("pick_and_add_project")).toHaveLength(1));
    expect(screen.getByRole("heading", { name: "No projects yet" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Add project" })).toBeEnabled();
    expect(screen.queryByText(/Add project:/)).not.toBeInTheDocument();
  });

  test("a failure is reported", async () => {
    backend.fail("pick_and_add_project", { code: "PATH_NOT_FOUND", message: "The folder no longer exists" });
    const { user } = renderHome();
    await user.click(screen.getByRole("button", { name: "Add project" }));
    expect(await screen.findByText(/The folder no longer exists/)).toBeInTheDocument();
  });

  test("says where ignored projects went", () => {
    renderHome([makeProject({ id: 1, ignored: true })]);
    expect(screen.getByText(/1 ignored project is hidden/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Settings" })).toHaveAttribute("href", "/settings");
  });
});
