import { HashRouter, Navigate, Route, Routes } from "react-router";
import { ActivityPage } from "@/features/activity/ActivityPage";
import { ProjectDetailPage } from "@/features/project-detail/ProjectDetailPage";
import { PortsPage } from "@/features/ports/PortsPage";
import { HomePage } from "@/features/projects/HomePage";
import { RemoteActivityPage } from "@/features/remotes/RemoteActivityPage";
import { RemoteFacts, RemoteHome, RemoteLayout } from "@/features/remotes/RemoteLayout";
import { RemotePortsPage } from "@/features/remotes/RemotePortsPage";
import { RemoteProjectPage } from "@/features/remotes/RemoteProjectPage";
import { RemoteServicesPage } from "@/features/remotes/RemoteServicesPage";
import { RemoteSettingsPage } from "@/features/remotes/RemoteSettingsPage";
import { RemoteTunnelsPage } from "@/features/remotes/RemoteTunnelsPage";
import { LocalServicesPage } from "@/features/services/LocalServicesPage";
import { SettingsPage } from "@/features/settings/SettingsPage";
import { TunnelsPage } from "@/features/tunnels/TunnelsPage";
import { Providers } from "./providers";
import { Shell } from "./shell";

/** Every page inside the shell. Unknown paths fall back to `/`, which opens the first project. */
export function AppRoutes() {
  return (
    <Routes>
      <Route element={<Shell />}>
        <Route index element={<HomePage />} />
        <Route path="projects/:projectId" element={<ProjectDetailPage />} />
        <Route path="services" element={<LocalServicesPage />} />
        <Route path="ports" element={<PortsPage />} />
        <Route path="tunnels" element={<TunnelsPage />} />
        <Route path="activity" element={<ActivityPage />} />
        <Route path="settings" element={<SettingsPage />} />
        <Route path="remotes/:remoteId" element={<RemoteLayout />}>
          <Route element={<RemoteFacts />}>
            <Route index element={<RemoteHome />} />
            <Route path="projects/:projectId" element={<RemoteProjectPage />} />
            <Route path="services" element={<RemoteServicesPage />} />
            <Route path="ports" element={<RemotePortsPage />} />
            <Route path="tunnels" element={<RemoteTunnelsPage />} />
          </Route>
          <Route path="activity" element={<RemoteActivityPage />} />
          <Route path="settings" element={<RemoteSettingsPage />} />
        </Route>
        <Route path="*" element={<Navigate to="/" replace />} />
      </Route>
    </Routes>
  );
}

/** Hash router (no server rewrite needed in the Tauri webview) wrapping providers and routes. */
export function AppRouter() {
  return (
    <HashRouter>
      <Providers>
        <AppRoutes />
      </Providers>
    </HashRouter>
  );
}
