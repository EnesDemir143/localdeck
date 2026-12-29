import React from "react";
import ReactDOM from "react-dom/client";
import { ThemeProvider } from "@/app/theme";
import { TrayPanel } from "@/features/tray/TrayPanel";
import { trackFocusModality } from "@/lib/focus-modality";
import { hideWebviewMenu } from "@/lib/webview-menu";
import "./index.css";

hideWebviewMenu();
trackFocusModality();
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ThemeProvider>
      <TrayPanel />
    </ThemeProvider>
  </React.StrictMode>,
);
